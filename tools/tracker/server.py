#!/usr/bin/env python3
"""Portolan task tracker: a small Jira-like server. Python standard library only.

Data lives in $TRACKER_DATA or ${XDG_DATA_HOME:-~/.local/share}/portolan-tracker/ (tracker.db, files/, token).
Port: $TRACKER_PORT (default 8770), bound to 0.0.0.0.
"""
import hmac
import json
import os
import re
import secrets
import sqlite3
import sys
import time
from http.cookies import SimpleCookie
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qs, quote, unquote, urlsplit

import dashboard

STATIC = Path(__file__).resolve().parent / "static"
STATUSES = ("backlog", "todo", "in_progress", "review", "done", "closed")
RESOLVED = ("done", "closed")  # a subtask or dependency in one of these no longer holds its parent or dependent back
PRIORITIES = ("low", "normal", "high", "urgent")
KINDS = ("feature", "bug", "research", "chore")
MODELS = ("", "opus-5.5", "sonnet-5.5", "haiku-5.5")
MAX_FILE = 15 * 1024 * 1024
MAX_JSON = 2 * 1024 * 1024

SCHEMA = """
CREATE TABLE IF NOT EXISTS groups(
  id INTEGER PRIMARY KEY AUTOINCREMENT, parent_id INTEGER REFERENCES groups(id),
  name TEXT NOT NULL, description TEXT NOT NULL DEFAULT '', position INTEGER NOT NULL DEFAULT 0,
  archived INTEGER NOT NULL DEFAULT 0);
CREATE TABLE IF NOT EXISTS tasks(
  id INTEGER PRIMARY KEY AUTOINCREMENT, group_id INTEGER REFERENCES groups(id), parent_id INTEGER REFERENCES tasks(id),
  title TEXT NOT NULL, description TEXT NOT NULL DEFAULT '', status TEXT NOT NULL DEFAULT 'todo',
  priority TEXT NOT NULL DEFAULT 'normal', kind TEXT NOT NULL DEFAULT 'feature',
  assignee TEXT NOT NULL DEFAULT '', model TEXT NOT NULL DEFAULT '',
  created_at TEXT NOT NULL, updated_at TEXT NOT NULL, created_by TEXT NOT NULL, updated_by TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS comments(
  id INTEGER PRIMARY KEY AUTOINCREMENT, task_id INTEGER NOT NULL REFERENCES tasks(id),
  author TEXT NOT NULL, body TEXT NOT NULL, created_at TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS attachments(
  id INTEGER PRIMARY KEY AUTOINCREMENT, task_id INTEGER NOT NULL REFERENCES tasks(id),
  comment_id INTEGER REFERENCES comments(id), filename TEXT NOT NULL, mime TEXT NOT NULL, size INTEGER NOT NULL,
  created_by TEXT NOT NULL, created_at TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS events(
  id INTEGER PRIMARY KEY AUTOINCREMENT, at TEXT NOT NULL, actor TEXT NOT NULL, kind TEXT NOT NULL,
  task_id INTEGER, summary TEXT NOT NULL DEFAULT '', data TEXT NOT NULL DEFAULT '{}');
CREATE INDEX IF NOT EXISTS events_actor ON events(actor, id);
CREATE INDEX IF NOT EXISTS comments_task ON comments(task_id);
CREATE INDEX IF NOT EXISTS tasks_group ON tasks(group_id);
"""

# Schema changes after the first version, applied in order to an existing db (PRAGMA user_version counts them).
MIGRATIONS = [
    # 1: dependencies between tasks (task_id cannot be completed before depends_on_id is done or closed)
    """
    CREATE TABLE IF NOT EXISTS dependencies(
      task_id INTEGER NOT NULL REFERENCES tasks(id), depends_on_id INTEGER NOT NULL REFERENCES tasks(id),
      created_at TEXT NOT NULL, created_by TEXT NOT NULL,
      PRIMARY KEY(task_id, depends_on_id), CHECK(task_id <> depends_on_id));
    CREATE INDEX IF NOT EXISTS dependencies_on ON dependencies(depends_on_id);
    """,
]


class ApiError(Exception):
    def __init__(self, status, message):
        super().__init__(message)
        self.status, self.message = status, message


def now():
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())


def data_dir():
    env = os.environ.get("TRACKER_DATA")
    if env:
        return Path(env)
    base = os.environ.get("XDG_DATA_HOME") or os.path.expanduser("~/.local/share")
    return Path(base) / "portolan-tracker"


def load_token(d):
    """Read the key, creating it (mode 600) on first run."""
    d.mkdir(parents=True, exist_ok=True)
    p = d / "token"
    if not p.exists():
        try:
            fd = os.open(p, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
            with os.fdopen(fd, "w") as f:
                f.write(secrets.token_hex(16) + "\n")
        except FileExistsError:
            pass
    return p.read_text().strip()


def key(n):
    return f"P-{n}"


def parse_task_id(s):
    m = re.fullmatch(r"(?:P-)?(\d{1,9})", str(s), re.I)
    if not m:
        raise ApiError(400, f"bad task id {s!r}: use P-<number>")
    return int(m.group(1))


# ---------- validation ----------
def text_field(body, name, maxlen, required=False, default=None):
    if name not in body:
        if required:
            raise ApiError(400, f"{name} is required")
        return default
    v = body[name]
    if v is None:
        v = ""
    if not isinstance(v, str):
        raise ApiError(400, f"{name} must be text")
    v = v.strip() if name in ("title", "name", "assignee", "author") else v
    if required and not v.strip():
        raise ApiError(400, f"{name} must not be empty")
    if len(v) > maxlen:
        raise ApiError(400, f"{name} is too long (max {maxlen})")
    return v


def enum_field(body, name, allowed):
    if name not in body:
        return None
    v = body[name]
    if v is None and "" in allowed:
        v = ""
    if v not in allowed:
        raise ApiError(400, f"{name} must be one of: " + ", ".join(a or "(empty)" for a in allowed))
    return v


def int_field(body, name):
    v = body[name]
    if v is None:
        return None
    if isinstance(v, bool) or not isinstance(v, int):
        raise ApiError(400, f"{name} must be a number or null")
    return v


class Store:
    def __init__(self, d):
        self.dir = Path(d)
        self.files = self.dir / "files"
        self.files.mkdir(parents=True, exist_ok=True)
        self.db_path = self.dir / "tracker.db"
        c = self.conn()
        c.execute("PRAGMA journal_mode=WAL")
        c.executescript(SCHEMA)
        self.migrate(c)
        c.close()

    def migrate(self, c):
        """Bring an older db up to date in place. Each step runs in one transaction with its version stamp, so a
        failure leaves the db as it was; a db that already holds tasks is first copied to tracker.db.before-v<N>."""
        have = c.execute("PRAGMA user_version").fetchone()[0]
        if have > len(MIGRATIONS):
            raise RuntimeError(f"{self.db_path} is from a newer tracker (schema {have})")
        for n in range(have + 1, len(MIGRATIONS) + 1):
            if c.execute("SELECT COUNT(*) FROM tasks").fetchone()[0]:
                bak = sqlite3.connect(self.dir / f"tracker.db.before-v{n}")
                try:
                    c.backup(bak)
                finally:
                    bak.close()
            c.execute("BEGIN IMMEDIATE")
            try:
                for stmt in MIGRATIONS[n - 1].split(";"):
                    if stmt.strip():
                        c.execute(stmt)
                c.execute(f"PRAGMA user_version={n}")
                c.execute("COMMIT")
            except BaseException:
                if c.in_transaction:
                    c.execute("ROLLBACK")
                raise

    def conn(self):
        c = sqlite3.connect(self.db_path, timeout=10, isolation_level=None)
        c.row_factory = sqlite3.Row
        c.execute("PRAGMA foreign_keys=ON")
        return c

    # ----- events -----
    @staticmethod
    def event(c, actor, kind, task_id, summary, data=None):
        c.execute("INSERT INTO events(at,actor,kind,task_id,summary,data) VALUES(?,?,?,?,?,?)",
                  (now(), actor, kind, task_id, summary[:300], json.dumps(data or {})))

    def events(self, since=0, actor=None, limit=500):
        c = self.conn()
        try:
            last = c.execute("SELECT COALESCE(MAX(id),0) FROM events").fetchone()[0]
            q = ("SELECT e.*, t.title AS task_title FROM events e LEFT JOIN tasks t ON t.id=e.task_id "
                 "WHERE e.id>? AND e.id<=?")
            args = [since, last]
            if actor:
                q += " AND e.actor=?"
                args.append(actor)
            q += " ORDER BY e.id LIMIT ?"
            args.append(limit)
            out = []
            for r in c.execute(q, args):
                d = dict(r)
                d["data"] = json.loads(d["data"] or "{}")
                d["task"] = key(d["task_id"]) if d["task_id"] else None
                if d["kind"] == "comment_added":
                    cm = c.execute("SELECT body FROM comments WHERE id=?", (d["data"].get("comment_id"),)).fetchone()
                    d["body"] = cm["body"] if cm else ""
                elif d["kind"] == "task_created":
                    t = c.execute("SELECT description FROM tasks WHERE id=?", (d["task_id"],)).fetchone()
                    d["body"] = t["description"] if t else ""
                out.append(d)
            return {"last": last, "events": out}
        finally:
            c.close()

    # ----- groups -----
    def group_paths(self, c):
        rows = {r["id"]: dict(r) for r in c.execute("SELECT * FROM groups")}
        cache = {}

        def path(i):
            if i not in cache:
                g = rows[i]
                cache[i] = (path(g["parent_id"]) + [g["name"]]) if g["parent_id"] else [g["name"]]
            return cache[i]

        return rows, {i: "/".join(path(i)) for i in rows}

    def group_tree(self, c):
        rows, paths = self.group_paths(c)
        nodes = {i: dict(g, archived=bool(g["archived"]), path=paths[i], children=[]) for i, g in rows.items()}
        roots = []
        for i in sorted(nodes, key=lambda i: (rows[i]["position"], i)):
            g = nodes[i]
            (nodes[g["parent_id"]]["children"] if g["parent_id"] else roots).append(g)
        return roots

    def create_group(self, actor, body):
        name = text_field(body, "name", 80, required=True) if "path" not in body else None
        desc = text_field(body, "description", 2000, default="")
        c = self.conn()
        try:
            c.execute("BEGIN IMMEDIATE")
            if "path" in body:
                p = text_field(body, "path", 300, required=True)
                parts = [x.strip() for x in p.split("/") if x.strip()]
                if not parts:
                    raise ApiError(400, "path must not be empty")
                parent, g, created = None, None, False
                for i, part in enumerate(parts):
                    g = c.execute("SELECT * FROM groups WHERE parent_id IS ? AND lower(name)=lower(?)",
                                  (parent, part)).fetchone()
                    if not g:
                        d = desc if i == len(parts) - 1 else ""
                        pos = c.execute("SELECT COALESCE(MAX(position),0)+1 FROM groups WHERE parent_id IS ?",
                                        (parent,)).fetchone()[0]
                        cur = c.execute("INSERT INTO groups(parent_id,name,description,position) VALUES(?,?,?,?)",
                                        (parent, part, d, pos))
                        g = c.execute("SELECT * FROM groups WHERE id=?", (cur.lastrowid,)).fetchone()
                        created = True
                        _, paths = self.group_paths(c)
                        self.event(c, actor, "group_created", None, f"group {paths[g['id']]}", {"group_id": g["id"]})
                    parent = g["id"]
                c.execute("COMMIT")
                return dict(g), created
            parent = int_field(body, "parent_id") if "parent_id" in body else None
            if parent is not None and not c.execute("SELECT 1 FROM groups WHERE id=?", (parent,)).fetchone():
                raise ApiError(400, "parent_id: no such group")
            if c.execute("SELECT 1 FROM groups WHERE parent_id IS ? AND lower(name)=lower(?)", (parent, name)).fetchone():
                raise ApiError(400, "a group with this name exists here")
            pos = c.execute("SELECT COALESCE(MAX(position),0)+1 FROM groups WHERE parent_id IS ?", (parent,)).fetchone()[0]
            cur = c.execute("INSERT INTO groups(parent_id,name,description,position) VALUES(?,?,?,?)",
                            (parent, name, desc, pos))
            _, paths = self.group_paths(c)
            self.event(c, actor, "group_created", None, f"group {paths[cur.lastrowid]}", {"group_id": cur.lastrowid})
            g = c.execute("SELECT * FROM groups WHERE id=?", (cur.lastrowid,)).fetchone()
            c.execute("COMMIT")
            return dict(g), True
        except BaseException:
            if c.in_transaction:
                c.execute("ROLLBACK")
            raise
        finally:
            c.close()

    def update_group(self, actor, gid, body):
        c = self.conn()
        try:
            c.execute("BEGIN IMMEDIATE")
            g = c.execute("SELECT * FROM groups WHERE id=?", (gid,)).fetchone()
            if not g:
                raise ApiError(404, "no such group")
            sets, changed = {}, []
            if "name" in body:
                sets["name"] = text_field(body, "name", 80, required=True)
            if "description" in body:
                sets["description"] = text_field(body, "description", 2000, default="")
            if "position" in body:
                sets["position"] = int_field(body, "position") or 0
            if "archived" in body:
                if not isinstance(body["archived"], bool):
                    raise ApiError(400, "archived must be true or false")
                sets["archived"] = int(body["archived"])
            if "parent_id" in body:
                p = int_field(body, "parent_id")
                x = p
                while x is not None:
                    if x == gid:
                        raise ApiError(400, "parent_id would make a cycle")
                    r = c.execute("SELECT parent_id FROM groups WHERE id=?", (x,)).fetchone()
                    if not r:
                        raise ApiError(400, "parent_id: no such group")
                    x = r["parent_id"]
                sets["parent_id"] = p
            sets = {k: v for k, v in sets.items() if g[k] != v}
            if sets:
                c.execute("UPDATE groups SET " + ",".join(f"{k}=?" for k in sets) + " WHERE id=?", [*sets.values(), gid])
                _, paths = self.group_paths(c)
                self.event(c, actor, "group_updated", None, f"group {paths[gid]}: " + ", ".join(sets), {"group_id": gid})
            g = c.execute("SELECT * FROM groups WHERE id=?", (gid,)).fetchone()
            c.execute("COMMIT")
            return dict(g)
        except BaseException:
            if c.in_transaction:
                c.execute("ROLLBACK")
            raise
        finally:
            c.close()

    # ----- tasks -----
    SUMMARY_SQL = """
      SELECT t.*, (SELECT COUNT(*) FROM comments WHERE task_id=t.id) AS comments,
        (SELECT COUNT(*) FROM attachments WHERE task_id=t.id) AS attachments,
        (SELECT COUNT(*) FROM tasks s WHERE s.parent_id=t.id) AS subtasks,
        (SELECT COUNT(*) FROM tasks s WHERE s.parent_id=t.id AND s.status IN ('done','closed')) AS subtasks_done,
        (SELECT COUNT(*) FROM dependencies d WHERE d.task_id=t.id) AS deps,
        (SELECT COUNT(*) FROM dependencies d JOIN tasks x ON x.id=d.depends_on_id
           WHERE d.task_id=t.id AND x.status NOT IN ('done','closed')) AS open_deps,
        (SELECT COUNT(*) FROM dependencies d WHERE d.depends_on_id=t.id) AS blocks,
        (SELECT MAX(at) FROM events e WHERE e.task_id=t.id AND e.actor<>'user') AS last_other_at
      FROM tasks t """

    def shape(self, r, paths, brief=False):
        d = dict(r)
        d["key"] = key(d["id"])
        d["parent_key"] = key(d["parent_id"]) if d["parent_id"] else None
        d["group_path"] = paths.get(d["group_id"], "")
        d["blocked"] = d["open_deps"] > 0 and d["status"] not in RESOLVED
        if brief:
            d.pop("description", None)
        return d

    def board(self, brief=False):
        c = self.conn()
        try:
            _, paths = self.group_paths(c)
            tasks = [self.shape(r, paths, brief) for r in c.execute(self.SUMMARY_SQL + "ORDER BY t.id")]
            last = c.execute("SELECT COALESCE(MAX(id),0) FROM events").fetchone()[0]
            deps = [[r[0], r[1]] for r in c.execute("SELECT task_id, depends_on_id FROM dependencies ORDER BY rowid")]
            return {"groups": self.group_tree(c), "tasks": tasks, "dependencies": deps, "last_event": last}
        finally:
            c.close()

    def get_task(self, tid):
        c = self.conn()
        try:
            r = c.execute(self.SUMMARY_SQL + "WHERE t.id=?", (tid,)).fetchone()
            if not r:
                raise ApiError(404, f"no such task {key(tid)}")
            _, paths = self.group_paths(c)
            t = self.shape(r, paths)
            t["subtasks_list"] = [self.shape(s, paths, True) for s in
                                  c.execute(self.SUMMARY_SQL + "WHERE t.parent_id=? ORDER BY t.id", (tid,))]
            t["comments_list"] = [dict(x) for x in c.execute("SELECT * FROM comments WHERE task_id=? ORDER BY id", (tid,))]
            t["attachments_list"] = [dict(x, url=f"/files/{x['id']}/{quote(x['filename'])}") for x in
                                     c.execute("SELECT * FROM attachments WHERE task_id=? ORDER BY id", (tid,))]
            ev = []
            for x in c.execute("SELECT * FROM events WHERE task_id=? ORDER BY id DESC LIMIT 100", (tid,)):
                ev.append(dict(x, data=json.loads(x["data"] or "{}")))
            t["events_list"] = ev
            chain, x = [], r["parent_id"]
            while x:
                p = c.execute("SELECT id,title,parent_id FROM tasks WHERE id=?", (x,)).fetchone()
                chain.insert(0, {"key": key(p["id"]), "title": p["title"]})
                x = p["parent_id"]
            t["ancestors"] = chain
            t["parent"] = self._brief(c, r["parent_id"]) if r["parent_id"] else None
            t["depends_on"] = self._links(c, "SELECT x.* FROM dependencies d JOIN tasks x ON x.id=d.depends_on_id "
                                             "WHERE d.task_id=? ORDER BY x.id", tid)
            t["blocks"] = self._links(c, "SELECT x.* FROM dependencies d JOIN tasks x ON x.id=d.task_id "
                                         "WHERE d.depends_on_id=? ORDER BY x.id", tid)
            t["blocked_by"] = [x["key"] for x in t["depends_on"] if x["status"] not in RESOLVED] if t["blocked"] else []
            return t
        finally:
            c.close()

    @staticmethod
    def _brief(c, i):
        r = c.execute("SELECT id,title,status FROM tasks WHERE id=?", (i,)).fetchone()
        return {"id": r["id"], "key": key(r["id"]), "title": r["title"], "status": r["status"]}

    def _links(self, c, sql, tid):
        return [{"id": r["id"], "key": key(r["id"]), "title": r["title"], "status": r["status"]} for r in c.execute(sql, (tid,))]

    @staticmethod
    def _must_precede(c, start):
        """Every task that has to be done before `start`: its dependencies and its subtasks, and theirs in turn."""
        seen, stack = set(), [start]
        while stack:
            x = stack.pop()
            for r in c.execute("SELECT depends_on_id FROM dependencies WHERE task_id=? "
                               "UNION SELECT id FROM tasks WHERE parent_id=?", (x, x)):
                if r[0] not in seen:
                    seen.add(r[0])
                    stack.append(r[0])
        return seen

    def _no_cycle(self, c, first, then, what):
        """`first` is to be done before `then` (a subtask before its parent, a dependency before its dependent)."""
        if first == then:
            raise ApiError(400, f"{what}: a task cannot be linked to itself ({key(first)})")
        if then in self._must_precede(c, first):
            raise ApiError(400, f"{what} would make a cycle: {key(then)} already has to be done before {key(first)}")

    def _check_can_finish(self, c, tid):
        def fmt(rows):
            names = [f"{key(r['id'])} ({r['status']})" for r in rows]
            return ", ".join(names[:8]) + (f" and {len(names) - 8} more" if len(names) > 8 else "")
        why = []
        subs = c.execute("SELECT id,status FROM tasks WHERE parent_id=? AND status NOT IN ('done','closed') ORDER BY id", (tid,)).fetchall()
        if subs:
            why.append("subtasks still open: " + fmt(subs))
        deps = c.execute("SELECT x.id,x.status FROM dependencies d JOIN tasks x ON x.id=d.depends_on_id "
                         "WHERE d.task_id=? AND x.status NOT IN ('done','closed') ORDER BY x.id", (tid,)).fetchall()
        if deps:
            why.append("it depends on tasks that are not done or closed: " + fmt(deps))
        if why:
            raise ApiError(409, f"{key(tid)} can't be done yet; " + "; ".join(why) + ". Finish or close them first.")

    def _check_refs(self, c, body, tid=None):
        out = {}
        if "group_id" in body:
            g = int_field(body, "group_id")
            if g is not None and not c.execute("SELECT 1 FROM groups WHERE id=?", (g,)).fetchone():
                raise ApiError(400, "group_id: no such group")
            out["group_id"] = g
        if "parent" in body and "parent_id" not in body:
            body = dict(body, parent_id=None if body["parent"] in (None, "") else parse_task_id(body["parent"]))
        if "parent_id" in body:
            p = int_field(body, "parent_id")
            if p is not None:
                if not c.execute("SELECT 1 FROM tasks WHERE id=?", (p,)).fetchone():
                    raise ApiError(400, f"parent: no such task {key(p)}")
                if tid is not None:
                    self._no_cycle(c, tid, p, "parent")
            out["parent_id"] = p
        return out

    def _fields(self, body, creating):
        out = {}
        if creating or "title" in body:
            out["title"] = text_field(body, "title", 200, required=True)
        if "description" in body:
            out["description"] = text_field(body, "description", 50000, default="")
        for name, allowed in (("status", STATUSES), ("priority", PRIORITIES), ("kind", KINDS), ("model", MODELS)):
            v = enum_field(body, name, allowed)
            if v is not None:
                out[name] = v
        if "assignee" in body:
            out["assignee"] = text_field(body, "assignee", 60, default="")
        return out

    def create_task(self, actor, body):
        f = self._fields(body, True)
        c = self.conn()
        try:
            c.execute("BEGIN IMMEDIATE")
            refs = self._check_refs(c, body)
            if refs.get("parent_id") and "group_id" not in refs:
                refs["group_id"] = c.execute("SELECT group_id FROM tasks WHERE id=?", (refs["parent_id"],)).fetchone()[0]
            f.update(refs)
            f.setdefault("status", "todo")
            f.setdefault("priority", "normal")
            f.setdefault("kind", "feature")
            ts = now()
            cols = list(f) + ["created_at", "updated_at", "created_by", "updated_by"]
            vals = list(f.values()) + [ts, ts, actor, actor]
            cur = c.execute(f"INSERT INTO tasks({','.join(cols)}) VALUES({','.join('?' * len(cols))})", vals)
            self.event(c, actor, "task_created", cur.lastrowid, f"{f['status']}: {f['title']}")
            c.execute("COMMIT")
            return cur.lastrowid
        except BaseException:
            if c.in_transaction:
                c.execute("ROLLBACK")
            raise
        finally:
            c.close()

    def update_task(self, actor, tid, body):
        f = self._fields(body, False)
        c = self.conn()
        try:
            c.execute("BEGIN IMMEDIATE")
            t = c.execute("SELECT * FROM tasks WHERE id=?", (tid,)).fetchone()
            if not t:
                raise ApiError(404, f"no such task {key(tid)}")
            f.update(self._check_refs(c, body, tid))
            f = {k: v for k, v in f.items() if t[k] != v}
            if f.get("status") == "done":
                self._check_can_finish(c, tid)
            if f:
                f["updated_at"], f["updated_by"] = now(), actor
                c.execute("UPDATE tasks SET " + ",".join(f"{k}=?" for k in f) + " WHERE id=?", [*f.values(), tid])
                fields = [k for k in f if k not in ("updated_at", "updated_by")]
                _, paths = self.group_paths(c)
                bits, changes = [], {}
                for k in fields:
                    if k in ("title", "description"):
                        bits.append(k)
                    else:
                        old = t[k]
                        if k == "group_id":
                            old, new = paths.get(old, "-"), paths.get(f[k], "-")
                        elif k == "parent_id":
                            old, new = key(old) if old else "-", key(f[k]) if f[k] else "-"
                        else:
                            new = f[k]
                        bits.append(f"{'parent' if k == 'parent_id' else k} {old or '-'}→{new or '-'}")
                        changes[k] = [old, new]
                self.event(c, actor, "task_updated", tid, "; ".join(bits), {"fields": fields, "changes": changes})
            c.execute("COMMIT")
        except BaseException:
            if c.in_transaction:
                c.execute("ROLLBACK")
            raise
        finally:
            c.close()

    def add_dependency(self, actor, tid, body):
        if "depends_on" not in body:
            raise ApiError(400, "depends_on is required (a task key like P-4)")
        dep = parse_task_id(body["depends_on"])
        c = self.conn()
        try:
            c.execute("BEGIN IMMEDIATE")
            if not c.execute("SELECT 1 FROM tasks WHERE id=?", (tid,)).fetchone():
                raise ApiError(404, f"no such task {key(tid)}")
            d = c.execute("SELECT title FROM tasks WHERE id=?", (dep,)).fetchone()
            if not d:
                raise ApiError(400, f"depends_on: no such task {key(dep)}")
            if not c.execute("SELECT 1 FROM dependencies WHERE task_id=? AND depends_on_id=?", (tid, dep)).fetchone():
                self._no_cycle(c, dep, tid, "dependency")
                ts = now()
                c.execute("INSERT INTO dependencies(task_id,depends_on_id,created_at,created_by) VALUES(?,?,?,?)",
                          (tid, dep, ts, actor))
                c.execute("UPDATE tasks SET updated_at=?, updated_by=? WHERE id=?", (ts, actor, tid))
                self.event(c, actor, "dependency_added", tid, f"depends on {key(dep)} {d['title']}",
                           {"depends_on": key(dep)})
            c.execute("COMMIT")
        except BaseException:
            if c.in_transaction:
                c.execute("ROLLBACK")
            raise
        finally:
            c.close()

    def remove_dependency(self, actor, tid, dep):
        c = self.conn()
        try:
            c.execute("BEGIN IMMEDIATE")
            if not c.execute("SELECT 1 FROM dependencies WHERE task_id=? AND depends_on_id=?", (tid, dep)).fetchone():
                raise ApiError(404, f"{key(tid)} does not depend on {key(dep)}")
            ts = now()
            c.execute("DELETE FROM dependencies WHERE task_id=? AND depends_on_id=?", (tid, dep))
            c.execute("UPDATE tasks SET updated_at=?, updated_by=? WHERE id=?", (ts, actor, tid))
            self.event(c, actor, "dependency_removed", tid, f"no longer depends on {key(dep)}", {"depends_on": key(dep)})
            c.execute("COMMIT")
        except BaseException:
            if c.in_transaction:
                c.execute("ROLLBACK")
            raise
        finally:
            c.close()

    def add_comment(self, actor, tid, body):
        text = text_field(body, "body", 20000, required=True)
        author = text_field(body, "author", 60, default=None) or actor
        c = self.conn()
        try:
            c.execute("BEGIN IMMEDIATE")
            if not c.execute("SELECT 1 FROM tasks WHERE id=?", (tid,)).fetchone():
                raise ApiError(404, f"no such task {key(tid)}")
            ts = now()
            cur = c.execute("INSERT INTO comments(task_id,author,body,created_at) VALUES(?,?,?,?)", (tid, author, text, ts))
            c.execute("UPDATE tasks SET updated_at=?, updated_by=? WHERE id=?", (ts, actor, tid))
            self.event(c, actor, "comment_added", tid, text[:120].replace("\n", " "), {"comment_id": cur.lastrowid})
            r = c.execute("SELECT * FROM comments WHERE id=?", (cur.lastrowid,)).fetchone()
            c.execute("COMMIT")
            return dict(r)
        except BaseException:
            if c.in_transaction:
                c.execute("ROLLBACK")
            raise
        finally:
            c.close()

    def add_attachment(self, actor, tid, filename, comment_id, blob):
        mime = sniff_image(blob)
        if not mime:
            raise ApiError(400, "only images are accepted (png, jpeg, gif, webp, heic, avif)")
        c = self.conn()
        path = None
        try:
            c.execute("BEGIN IMMEDIATE")
            if not c.execute("SELECT 1 FROM tasks WHERE id=?", (tid,)).fetchone():
                raise ApiError(404, f"no such task {key(tid)}")
            if comment_id is not None and not c.execute(
                    "SELECT 1 FROM comments WHERE id=? AND task_id=?", (comment_id, tid)).fetchone():
                raise ApiError(400, "X-Comment: no such comment on this task")
            ts = now()
            cur = c.execute("INSERT INTO attachments(task_id,comment_id,filename,mime,size,created_by,created_at) "
                            "VALUES(?,?,?,?,?,?,?)", (tid, comment_id, filename, mime, len(blob), actor, ts))
            path = self.file_path(cur.lastrowid, filename)
            path.write_bytes(blob)
            c.execute("UPDATE tasks SET updated_at=?, updated_by=? WHERE id=?", (ts, actor, tid))
            self.event(c, actor, "attachment_added", tid, filename, {"attachment_id": cur.lastrowid, "comment_id": comment_id})
            r = c.execute("SELECT * FROM attachments WHERE id=?", (cur.lastrowid,)).fetchone()
            c.execute("COMMIT")
            return dict(r, url=f"/files/{r['id']}/{quote(filename)}", path=str(path))
        except BaseException:
            if c.in_transaction:
                c.execute("ROLLBACK")
            if path and path.exists():
                path.unlink()
            raise
        finally:
            c.close()

    def file_path(self, aid, filename):
        return self.files / f"{aid}_{filename}"


def sniff_image(b):
    if b.startswith(b"\x89PNG\r\n\x1a\n"):
        return "image/png"
    if b.startswith(b"\xff\xd8\xff"):
        return "image/jpeg"
    if b[:6] in (b"GIF87a", b"GIF89a"):
        return "image/gif"
    if b[:4] == b"RIFF" and b[8:12] == b"WEBP":
        return "image/webp"
    if b[4:8] == b"ftyp":
        brand = b[8:12]
        if brand in (b"heic", b"heix", b"hevc", b"heim", b"heis", b"mif1", b"msf1", b"heif"):
            return "image/heic"
        if brand in (b"avif", b"avis"):
            return "image/avif"
    return None


def clean_filename(raw):
    name = os.path.basename(unquote(raw or "").replace("\\", "/"))
    name = re.sub(r"[^\w.\- ()]", "_", name).strip(" .")[:100]
    return name or "image"


PAGE_401 = ("<!doctype html><meta charset=utf-8><meta name=viewport content='width=device-width,initial-scale=1'>"
            "<title>Portolan Tasks</title><body style='font:16px system-ui;padding:2rem;max-width:30rem;margin:auto'>"
            "<h1>Portolan &middot; Tasks</h1><p>Open the link with the key, like <code>/?k=&hellip;</code>. "
            "Ask for it with <code>scripts/task url</code> on the server.</p>")
MIME_STATIC = {".html": "text/html; charset=utf-8", ".js": "text/javascript; charset=utf-8",
               ".css": "text/css; charset=utf-8", ".svg": "image/svg+xml"}


class Handler(BaseHTTPRequestHandler):
    server_version = "PortolanTracker"
    store: Store
    token: str

    def log_message(self, fmt, *args):
        if os.environ.get("TRACKER_LOG"):
            super().log_message(fmt, *args)

    # ----- plumbing -----
    def send(self, status, body=b"", ctype="application/json", headers=()):
        if isinstance(body, (dict, list)):
            body = json.dumps(body).encode()
        elif isinstance(body, str):
            body = body.encode()
        self.send_response(status)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.send_header("X-Content-Type-Options", "nosniff")
        for k, v in headers:
            self.send_header(k, v)
        self.end_headers()
        if self.command != "HEAD":
            self.wfile.write(body)

    def authed(self, query):
        cookie = SimpleCookie(self.headers.get("Cookie", ""))
        for cand in (cookie["k"].value if "k" in cookie else "", self.headers.get("X-Key", ""),
                     (query.get("k") or [""])[0]):
            if cand and hmac.compare_digest(cand.encode(), self.token.encode()):
                return True
        return False

    def actor(self):
        a = (self.headers.get("X-Actor") or "user").strip()[:60]
        return a or "user"

    def read_body(self, limit):
        try:
            n = int(self.headers.get("Content-Length") or 0)
        except ValueError:
            raise ApiError(400, "bad Content-Length")
        if n > limit:
            self.close_connection = True
            raise ApiError(413, f"body too large (max {limit // 1048576} MB)")
        return self.rfile.read(n) if n else b""

    def json_body(self):
        raw = self.read_body(MAX_JSON)
        try:
            body = json.loads(raw or b"{}")
        except (ValueError, UnicodeDecodeError):
            raise ApiError(400, "body is not valid JSON")
        if not isinstance(body, dict):
            raise ApiError(400, "body must be a JSON object")
        return body

    def handle_any(self):
        try:
            u = urlsplit(self.path)
            query = parse_qs(u.query)
            path = u.path
            if not self.authed(query):
                return self.send(401, PAGE_401, "text/html; charset=utf-8")
            if self.command in ("GET", "HEAD") and path == "/" and "k" in query:
                return self.send(302, b"", "text/plain", [
                    ("Location", "/"),
                    ("Set-Cookie", f"k={query['k'][0]}; Max-Age=315360000; Path=/; HttpOnly; SameSite=Lax")])
            if path.startswith("/api/"):
                return self.api(path[5:].strip("/"), query)
            if self.command in ("GET", "HEAD"):
                return self.static(path, query)
            raise ApiError(405, "method not allowed")
        except ApiError as e:
            self.send(e.status, {"error": e.message})
        except (BrokenPipeError, ConnectionResetError):
            pass
        except Exception as e:  # noqa: BLE001
            sys.stderr.write(f"error: {e!r}\n")
            try:
                self.send(500, {"error": "internal error"})
            except OSError:
                pass

    do_GET = do_POST = do_PATCH = do_HEAD = do_PUT = do_DELETE = handle_any

    def static(self, path, query):
        if path.startswith("/files/"):
            m = re.fullmatch(r"/files/(\d+)/.+", path)
            if not m:
                raise ApiError(404, "not found")
            c = self.store.conn()
            try:
                r = c.execute("SELECT * FROM attachments WHERE id=?", (int(m.group(1)),)).fetchone()
            finally:
                c.close()
            if not r:
                raise ApiError(404, "not found")
            blob = self.store.file_path(r["id"], r["filename"]).read_bytes()
            return self.send(200, blob, r["mime"], [("Cache-Control", "private, max-age=31536000, immutable"),
                                                    ("Content-Disposition", "inline")])
        name = {"/": "index.html"}.get(path, path.lstrip("/"))
        f = STATIC / name
        if "/" in name or not f.is_file():
            raise ApiError(404, "not found")
        self.send(200, f.read_bytes(), MIME_STATIC.get(f.suffix, "application/octet-stream"))

    # ----- API -----
    def api(self, route, query):
        m, S, actor = self.command, self.store, self.actor()
        parts = route.split("/")
        if parts == ["board"] and m == "GET":
            return self.send(200, S.board(brief=(query.get("brief") or ["0"])[0] == "1"))
        if len(parts) == 2 and parts[0] == "dash" and m == "GET":
            d = dashboard.part(parts[1], S)
            if d is None:
                raise ApiError(404, "no such dashboard part")
            return self.send(200, d)
        if parts == ["events"] and m == "GET":
            try:
                since = int((query.get("since") or ["0"])[0])
                limit = min(int((query.get("limit") or ["500"])[0]), 2000)
            except ValueError:
                raise ApiError(400, "since and limit must be numbers")
            return self.send(200, S.events(since, (query.get("actor") or [None])[0], limit))
        if parts == ["tasks"] and m == "POST":
            tid = S.create_task(actor, self.json_body())
            return self.send(201, S.get_task(tid))
        if parts == ["groups"] and m == "POST":
            g, created = S.create_group(actor, self.json_body())
            return self.send(201 if created else 200, g)
        if len(parts) == 2 and parts[0] == "groups" and m == "PATCH":
            if not parts[1].isdigit():
                raise ApiError(400, "bad group id")
            return self.send(200, S.update_group(actor, int(parts[1]), self.json_body()))
        if len(parts) >= 2 and parts[0] == "tasks":
            tid = parse_task_id(parts[1])
            if len(parts) == 2 and m == "GET":
                return self.send(200, S.get_task(tid))
            if len(parts) == 2 and m == "PATCH":
                S.update_task(actor, tid, self.json_body())
                return self.send(200, S.get_task(tid))
            if parts[2:] == ["dependencies"] and m == "POST":
                S.add_dependency(actor, tid, self.json_body())
                return self.send(201, S.get_task(tid))
            if len(parts) == 4 and parts[2] == "dependencies" and m == "DELETE":
                S.remove_dependency(actor, tid, parse_task_id(parts[3]))
                return self.send(200, S.get_task(tid))
            if parts[2:] == ["parent"] and m in ("PUT", "DELETE"):
                if m == "DELETE":
                    S.update_task(actor, tid, {"parent_id": None})
                else:
                    b = self.json_body()
                    if b.get("parent") in (None, "") and b.get("parent_id") is None:
                        raise ApiError(400, "parent is required (a task key like P-3); use DELETE to clear it")
                    S.update_task(actor, tid, {"parent": b["parent"]} if b.get("parent") else {"parent_id": b["parent_id"]})
                return self.send(200, S.get_task(tid))
            if parts[2:] == ["comments"] and m == "POST":
                return self.send(201, S.add_comment(actor, tid, self.json_body()))
            if parts[2:] == ["attachments"] and m == "POST":
                cid = self.headers.get("X-Comment")
                if cid:
                    if not cid.isdigit():
                        raise ApiError(400, "X-Comment must be a comment id")
                    cid = int(cid)
                blob = self.read_body(MAX_FILE)
                if not blob:
                    raise ApiError(400, "empty body: send the image as the raw request body")
                return self.send(201, S.add_attachment(actor, tid, clean_filename(self.headers.get("X-Filename")),
                                                       cid or None, blob))
        raise ApiError(404, "no such endpoint")


def make_server(data, port=0, host="0.0.0.0"):
    d = Path(data)
    token = load_token(d)
    handler = type("H", (Handler,), {"store": Store(d), "token": token})
    srv = ThreadingHTTPServer((host, port), handler)
    srv.daemon_threads = True
    srv.token = token
    return srv


def main():
    d = data_dir()
    port = int(os.environ.get("TRACKER_PORT", "8770"))
    srv = make_server(d, port)
    print(f"portolan tracker on 0.0.0.0:{srv.server_address[1]}, data in {d}", flush=True)
    try:
        srv.serve_forever()
    except KeyboardInterrupt:
        pass


if __name__ == "__main__":
    main()
