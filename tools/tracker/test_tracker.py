import base64
import http.client
import json
import os
import re
import subprocess
import sqlite3
import sys
import tempfile
import threading
import time
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import dashboard  # noqa: E402
import server  # noqa: E402

CLI = HERE.parent.parent / "scripts" / "task"
PNG = base64.b64decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==")


class Base(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        cls.srv = server.make_server(cls.tmp.name, 0, "127.0.0.1")
        cls.port = cls.srv.server_address[1]
        cls.key = cls.srv.token
        cls.thread = threading.Thread(target=cls.srv.serve_forever, daemon=True)
        cls.thread.start()

    @classmethod
    def tearDownClass(cls):
        cls.srv.shutdown()
        cls.srv.server_close()
        cls.tmp.cleanup()

    def req(self, method, path, body=None, actor=None, raw=None, headers=None, key=True):
        h = dict(headers or {})
        if key:
            h["X-Key"] = self.key
        if actor:
            h["X-Actor"] = actor
        data = raw
        if body is not None:
            data = json.dumps(body).encode()
            h["Content-Type"] = "application/json"
        c = http.client.HTTPConnection("127.0.0.1", self.port, timeout=10)
        try:
            c.request(method, path, data, h)
            r = c.getresponse()
            payload = r.read()
        finally:
            c.close()
        try:
            return r.status, json.loads(payload), r
        except ValueError:
            return r.status, payload, r

    def ok(self, *a, **k):
        s, d, _ = self.req(*a, **k)
        self.assertLess(s, 300, d)
        return d

    def bad(self, *a, status=400, **k):
        s, d, _ = self.req(*a, **k)
        self.assertEqual(s, status, d)
        return d

    def run_cli(self, *args, check=True, timeout=30):
        env = dict(os.environ, TRACKER_URL=f"http://127.0.0.1:{self.port}", TRACKER_DATA=self.tmp.name)
        r = subprocess.run([sys.executable, str(CLI), *args], capture_output=True, text=True, env=env, timeout=timeout)
        if check:
            self.assertEqual(r.returncode, 0, r.stderr + r.stdout)
        return r


class AuthTests(Base):
    def test_401_without_key(self):
        for path in ("/", "/api/board", "/app.js"):
            s, d, _ = self.req("GET", path, key=False)
            self.assertEqual(s, 401)
        self.assertIn(b"key", d)
        self.assertEqual(self.req("GET", "/api/board", headers={"X-Key": "wrong"}, key=False)[0], 401)

    def test_cookie_flow(self):
        s, _, r = self.req("GET", f"/?k={self.key}", key=False)
        self.assertEqual(s, 302)
        self.assertEqual(r.getheader("Location"), "/")
        cookie = r.getheader("Set-Cookie")
        self.assertIn("HttpOnly", cookie)
        self.assertIn("SameSite=Lax", cookie)
        s, page, _ = self.req("GET", "/", headers={"Cookie": f"k={self.key}"}, key=False)
        self.assertEqual(s, 200)
        self.assertIn(b"Portolan", page)
        self.assertEqual(self.req("GET", f"/api/board?k={self.key}", key=False)[0], 200)

    def test_token_file_mode(self):
        p = Path(self.tmp.name) / "token"
        self.assertEqual(p.stat().st_mode & 0o777, 0o600)
        self.assertRegex(p.read_text().strip(), r"^[0-9a-f]{32}$")


class ApiTests(Base):
    def test_groups(self):
        g = self.ok("POST", "/api/groups", {"name": "Terrain", "description": "d"})
        sub = self.ok("POST", "/api/groups", {"name": "Roads", "parent_id": g["id"]})
        deep = self.ok("POST", "/api/groups", {"path": "Terrain/Roads/Bridges"})
        self.assertEqual(deep["parent_id"], sub["id"])
        again = self.ok("POST", "/api/groups", {"path": "terrain/roads"})
        self.assertEqual(again["id"], sub["id"])
        tree = self.ok("GET", "/api/board")["groups"]
        terrain = next(x for x in tree if x["name"] == "Terrain")
        self.assertEqual(terrain["children"][0]["children"][0]["path"], "Terrain/Roads/Bridges")
        self.bad("POST", "/api/groups", {"name": "Terrain"})
        self.bad("POST", "/api/groups", {"name": "x", "parent_id": 9999})
        self.bad("PATCH", f"/api/groups/{g['id']}", {"parent_id": deep["id"]})
        up = self.ok("PATCH", f"/api/groups/{sub['id']}", {"archived": True, "description": "old"})
        self.assertEqual(up["archived"], 1)

    def test_tasks_and_subtasks(self):
        gid = self.ok("POST", "/api/groups", {"path": "T1/G"})["id"]
        t = self.ok("POST", "/api/tasks", {"title": "Roads", "group_id": gid, "priority": "high", "model": "opus-5.5"}, actor="claude")
        self.assertRegex(t["key"], r"^P-\d+$")
        self.assertEqual((t["status"], t["created_by"], t["priority"]), ("todo", "claude", "high"))
        sub = self.ok("POST", "/api/tasks", {"title": "Sub", "parent": t["key"]})
        self.assertEqual(sub["group_id"], gid)
        self.assertEqual(sub["parent_key"], t["key"])
        t2 = self.ok("PATCH", f"/api/tasks/{t['key']}", {"status": "review", "assignee": "roads-agent"}, actor="roads-agent")
        self.assertEqual((t2["status"], t2["updated_by"]), ("review", "roads-agent"))
        self.assertEqual(len(t2["subtasks_list"]), 1)
        self.assertEqual(self.ok("GET", f"/api/tasks/{sub['key']}")["ancestors"][0]["key"], t["key"])
        self.bad("PATCH", f"/api/tasks/{t['key']}", {"parent_id": sub["id"]})
        self.bad("PATCH", "/api/tasks/P-99999", {"status": "done"}, status=404)
        ev = [e for e in self.ok("GET", "/api/events")["events"] if e["task"] == t["key"] and e["kind"] == "task_updated"]
        self.assertIn("status todo→review", ev[-1]["summary"])
        self.assertEqual(ev[-1]["data"]["fields"], ["status", "assignee"])
        # no change, no event
        n = len(self.ok("GET", "/api/events")["events"])
        self.ok("PATCH", f"/api/tasks/{t['key']}", {"status": "review"})
        self.assertEqual(len(self.ok("GET", "/api/events")["events"]), n)

    def test_bad_input(self):
        for body in ({}, {"title": ""}, {"title": "  "}, {"title": 5}, {"title": "x", "status": "nope"},
                     {"title": "x", "priority": "p"}, {"title": "x", "kind": "k"}, {"title": "x", "model": "gpt"},
                     {"title": "x" * 201}, {"title": "x", "group_id": 12345}, {"title": "x", "group_id": "a"},
                     {"title": "x", "parent": "P-99999"}, {"title": "x", "parent": "zzz"}):
            self.bad("POST", "/api/tasks", body)
        c = http.client.HTTPConnection("127.0.0.1", self.port)
        c.request("POST", "/api/tasks", b"{not json", {"X-Key": self.key})
        self.assertEqual(c.getresponse().status, 400)
        self.bad("POST", "/api/tasks", [1, 2])
        self.bad("GET", "/api/tasks/banana")
        self.bad("GET", "/api/events?since=abc")
        self.bad("GET", "/api/nothing", status=404)
        t = self.ok("POST", "/api/tasks", {"title": "ok"})
        self.bad("POST", f"/api/tasks/{t['key']}/comments", {"body": ""})
        self.bad("POST", "/api/tasks/P-99999/comments", {"body": "x"}, status=404)

    def test_xss_titles_verbatim(self):
        evil = "<script>alert(1)</script><img src=x onerror=alert(2)>"
        t = self.ok("POST", "/api/tasks", {"title": evil, "description": evil})
        got = self.ok("GET", f"/api/tasks/{t['key']}")
        self.assertEqual((got["title"], got["description"]), (evil, evil))
        c = self.ok("POST", f"/api/tasks/{t['key']}/comments", {"body": evil})
        self.assertEqual(c["body"], evil)
        self.ok("POST", "/api/tasks", {"title": "Robert'); DROP TABLE tasks;--"})
        self.assertGreater(len(self.ok("GET", "/api/board")["tasks"]), 0)

    def test_comments_attachments(self):
        t = self.ok("POST", "/api/tasks", {"title": "pics"})
        c = self.ok("POST", f"/api/tasks/{t['key']}/comments", {"body": "see **this**"}, actor="agent-x")
        self.assertEqual(c["author"], "agent-x")
        s, a, _ = self.req("POST", f"/api/tasks/{t['key']}/attachments", raw=PNG,
                           headers={"X-Filename": "a%20b.png", "X-Comment": str(c["id"])})
        self.assertEqual(s, 201, a)
        self.assertEqual((a["mime"], a["size"], a["comment_id"], a["filename"]), ("image/png", len(PNG), c["id"], "a b.png"))
        self.assertEqual(Path(a["path"]).read_bytes(), PNG)
        s, blob, r = self.req("GET", a["url"])
        self.assertEqual((s, blob, r.getheader("Content-Type")), (200, PNG, "image/png"))
        got = self.ok("GET", f"/api/tasks/{t['key']}")
        self.assertEqual(len(got["attachments_list"]), 1)
        self.assertEqual(got["comments"], 1)
        # path tricks in the filename are flattened
        s, a2, _ = self.req("POST", f"/api/tasks/{t['key']}/attachments", raw=PNG, headers={"X-Filename": "..%2F..%2Fetc%2Fx.png"})
        self.assertEqual(s, 201)
        self.assertEqual(a2["filename"], "x.png")
        self.assertTrue(Path(a2["path"]).resolve().parent == (Path(self.tmp.name) / "files").resolve())
        # only images, with a size limit, and a comment of that task
        self.bad("POST", f"/api/tasks/{t['key']}/attachments", raw=b"<svg onload=alert(1)>", headers={"X-Filename": "x.svg"})
        self.bad("POST", f"/api/tasks/{t['key']}/attachments", raw=b"", headers={"X-Filename": "x.png"})
        self.bad("POST", f"/api/tasks/{t['key']}/attachments", raw=PNG, headers={"X-Filename": "x.png", "X-Comment": "9999"})
        self.bad("POST", f"/api/tasks/{t['key']}/attachments", raw=PNG, headers={"X-Filename": "x.png", "X-Comment": "zz"})
        big = b"\x89PNG\r\n\x1a\n" + b"0" * (server.MAX_FILE + 1)
        try:
            s, _, _ = self.req("POST", f"/api/tasks/{t['key']}/attachments", raw=big, headers={"X-Filename": "big.png"})
            self.assertEqual(s, 413)
        except (ConnectionError, OSError):
            pass  # the server closed on us before we finished sending: also a refusal

    def test_events_and_actor_filter(self):
        last = self.ok("GET", "/api/events")["last"]
        t = self.ok("POST", "/api/tasks", {"title": "ev"}, actor="claude")
        self.ok("POST", f"/api/tasks/{t['key']}/comments", {"body": "hello from user"})
        self.ok("PATCH", f"/api/tasks/{t['key']}", {"priority": "low"}, actor="bot")
        allev = self.ok("GET", f"/api/events?since={last}")["events"]
        self.assertEqual([e["kind"] for e in allev], ["task_created", "comment_added", "task_updated"])
        mine = self.ok("GET", f"/api/events?since={last}&actor=user")["events"]
        self.assertEqual([e["kind"] for e in mine], ["comment_added"])
        self.assertEqual(mine[0]["body"], "hello from user")
        self.assertEqual(mine[0]["task_title"], "ev")
        self.assertEqual(self.ok("GET", f"/api/events?since={allev[-1]['id']}")["events"], [])

    def test_static_ui(self):
        for p, mime in (("/", "text/html"), ("/app.js", "text/javascript"), ("/style.css", "text/css")):
            s, _, r = self.req("GET", p)
            self.assertEqual(s, 200)
            self.assertTrue(r.getheader("Content-Type").startswith(mime))
        self.assertEqual(self.req("GET", "/..%2fserver.py")[0], 404)
        self.assertEqual(self.req("GET", "/static/../server.py")[0], 404)


class UiSourceTests(unittest.TestCase):
    def test_app_never_uses_unescaped_html(self):
        for js in ("app.js", "dashboard.js"):
            code = re.sub(r"//.*", "", (HERE / "static" / js).read_text())
            for bad in ("innerHTML", "outerHTML", "insertAdjacentHTML", "document.write", "eval(", "new Function", "srcdoc"):
                self.assertNotIn(bad, code, f"{js} must not use {bad}")
        for f in ("index.html", "app.js", "dashboard.js", "style.css", "dashboard.css"):
            self.assertNotRegex((HERE / "static" / f).read_text(), r"""(src|href)=["']?https?://|url\(["']?https?://""", f)


class CliTests(Base):
    def test_cli_flow(self):
        self.run_cli("group", "add", "Terrain/Roads", "--desc", "all roads")
        r = self.run_cli("add", "Roads as a net", "--group", "Terrain/Roads", "--priority", "high", "--model", "opus-5.5",
                         "--assignee", "roads-agent", "--status", "in_progress", "--desc", "line one\nline two")
        key = re.search(r"P-\d+", r.stdout).group(0)
        sub = self.run_cli("add", "Bridges", "--parent", key).stdout
        self.assertIn("^" + key, sub)
        out = self.run_cli("board", "--group", "Terrain").stdout
        self.assertIn(f"{key} [in_progress] high opus-5.5 @roads-agent  Roads as a net  (Terrain › Roads)", out)
        self.run_cli("set", key, "status=review", "title=Roads as a net v2")
        self.run_cli("comment", key, "done with **this**", "--as", "roads-agent")
        img = Path(self.tmp.name) / "p.png"
        img.write_bytes(PNG)
        self.run_cli("attach", key, str(img), "--comment", "a caption", "--as", "roads-agent")
        shown = self.run_cli("show", key).stdout
        self.assertIn("Roads as a net v2", shown)
        self.assertIn("-- roads-agent", shown)
        self.assertIn("a caption", shown)
        self.assertIn("[image] " + str(Path(self.tmp.name) / "files"), shown)
        js = json.loads(self.run_cli("board", "--json", "--status", "review").stdout)
        self.assertEqual([t["key"] for t in js], [key])
        self.assertIn("(no tasks)", self.run_cli("board", "--group", "Nope").stdout)
        self.assertEqual(self.run_cli("set", key, "status=bogus", check=False).returncode, 1)
        ev = self.run_cli("events", "--actor", "roads-agent").stdout
        self.assertIn("comment_added", ev)
        urls = self.run_cli("url").stdout
        self.assertRegex(urls, r"http://[^/]+:8770/\?k=[0-9a-f]{32}")

    def test_watch_returns_on_user_comment(self):
        t = self.ok("POST", "/api/tasks", {"title": "watched"})
        cur = Path(self.tmp.name) / "w.cursor"
        env = dict(os.environ, TRACKER_URL=f"http://127.0.0.1:{self.port}", TRACKER_DATA=self.tmp.name)
        p = subprocess.Popen([sys.executable, str(CLI), "watch", "--interval", "0.2", "--cursor-file", str(cur)],
                             stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, env=env)
        try:
            for _ in range(50):  # the first run sets the cursor to the latest event
                if cur.exists():
                    break
                threading.Event().wait(0.1)
            self.assertTrue(cur.exists())
            self.ok("POST", f"/api/tasks/{t['key']}/comments", {"body": "by the agent"}, actor="claude")
            threading.Event().wait(0.7)
            self.assertIsNone(p.poll(), "an agent's own event must not wake the watcher")
            self.ok("POST", f"/api/tasks/{t['key']}/comments", {"body": "please make the roads wind"})
            out, err = p.communicate(timeout=10)
        finally:
            if p.poll() is None:
                p.kill()
        self.assertEqual(p.returncode, 0, err)
        self.assertIn("comment_added", out)
        self.assertIn(t["key"], out)
        self.assertIn("please make the roads wind", out)
        self.assertNotIn("by the agent", out)
        self.assertEqual(int(cur.read_text()), self.ok("GET", "/api/events")["last"])


OLD_SCHEMA_TASKS = """
CREATE TABLE groups(id INTEGER PRIMARY KEY AUTOINCREMENT, parent_id INTEGER REFERENCES groups(id),
  name TEXT NOT NULL, description TEXT NOT NULL DEFAULT '', position INTEGER NOT NULL DEFAULT 0, archived INTEGER NOT NULL DEFAULT 0);
CREATE TABLE tasks(id INTEGER PRIMARY KEY AUTOINCREMENT, group_id INTEGER REFERENCES groups(id), parent_id INTEGER REFERENCES tasks(id),
  title TEXT NOT NULL, description TEXT NOT NULL DEFAULT '', status TEXT NOT NULL DEFAULT 'todo',
  priority TEXT NOT NULL DEFAULT 'normal', kind TEXT NOT NULL DEFAULT 'feature', assignee TEXT NOT NULL DEFAULT '',
  model TEXT NOT NULL DEFAULT '', created_at TEXT NOT NULL, updated_at TEXT NOT NULL, created_by TEXT NOT NULL, updated_by TEXT NOT NULL);
CREATE TABLE comments(id INTEGER PRIMARY KEY AUTOINCREMENT, task_id INTEGER NOT NULL REFERENCES tasks(id),
  author TEXT NOT NULL, body TEXT NOT NULL, created_at TEXT NOT NULL);
CREATE TABLE attachments(id INTEGER PRIMARY KEY AUTOINCREMENT, task_id INTEGER NOT NULL REFERENCES tasks(id),
  comment_id INTEGER REFERENCES comments(id), filename TEXT NOT NULL, mime TEXT NOT NULL, size INTEGER NOT NULL,
  created_by TEXT NOT NULL, created_at TEXT NOT NULL);
CREATE TABLE events(id INTEGER PRIMARY KEY AUTOINCREMENT, at TEXT NOT NULL, actor TEXT NOT NULL, kind TEXT NOT NULL,
  task_id INTEGER, summary TEXT NOT NULL DEFAULT '', data TEXT NOT NULL DEFAULT '{}');
"""


class DashboardTests(Base):
    @classmethod
    def setUpClass(cls):
        cls.state = tempfile.TemporaryDirectory()
        cls.env = {k: os.environ.get(k) for k in ("PORTOLAN_STATE", "TRACKER_NO_REFRESH")}
        os.environ["PORTOLAN_STATE"], os.environ["TRACKER_NO_REFRESH"] = cls.state.name, "1"
        cls.real_run = dashboard.run
        super().setUpClass()

    @classmethod
    def tearDownClass(cls):
        super().tearDownClass()
        dashboard.run = cls.real_run
        for k, v in cls.env.items():
            os.environ.pop(k, None) if v is None else os.environ.__setitem__(k, v)
        cls.state.cleanup()

    def state_file(self, name, data):
        p = Path(self.state.name) / name
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(data if isinstance(data, str) else json.dumps(data))

    def test_needs_key_and_known_part(self):
        for part in ("quota", "agents", "tasks", "prs", "repo"):
            self.assertEqual(self.req("GET", f"/api/dash/{part}", key=False)[0], 401)
        self.bad("GET", "/api/dash/nope", status=404)

    def test_quota_pools_and_pace(self):
        now = time.time()
        self.state_file("quota.json", {"at": now, "pools": {
            "go": [{"name": "5h", "used": 0.05, "resets": now + 2.5 * 3600}, {"name": "7d", "used": 0.9, "resets": now + 6 * 86400},
                   {"name": "30d", "used": 0.0, "resets": 0.0}]}, "errors": {"agy": "boom"}})
        self.state_file("claude-usage.json", {"at": now, "rate_limits": {"five_hour": {"used_percentage": 15, "resets_at": now + 3600}}})
        q = self.ok("GET", "/api/dash/quota")
        self.assertEqual([p["id"] for p in q["pools"]], ["claude", "agy-gemini", "agy-claude", "go", "free"])
        by = {p["id"]: p for p in q["pools"]}
        self.assertEqual(by["claude"]["windows"][0]["used"], 0.15)
        go = {w["name"]: w for w in by["go"]["windows"]}
        self.assertEqual(go["5h"]["state"], "under")  # 5% used with half the window gone
        self.assertAlmostEqual(go["5h"]["elapsed"], 0.5, places=2)
        self.assertEqual(go["7d"]["state"], "over")  # 90% used with a seventh gone
        self.assertEqual(go["30d"]["state"], "idle")
        self.assertEqual(by["agy-gemini"]["note"], "no reading yet")
        self.assertTrue(by["free"]["note"])
        self.assertEqual(q["errors"], {"agy": "boom"})

    def test_quota_without_state_files(self):
        old = os.environ["PORTOLAN_STATE"]
        os.environ["PORTOLAN_STATE"] = str(Path(self.state.name) / "empty")
        try:
            q = self.ok("GET", "/api/dash/quota")
        finally:
            os.environ["PORTOLAN_STATE"] = old
        self.assertTrue(all(p["windows"] == [] for p in q["pools"]))

    def test_agents_running_first(self):
        now = time.time()
        base = {"key": "P-1", "title": "T", "pool": "go", "model": "m"}
        self.state_file("agents/a-1/meta.json", {**base, "id": "a-1", "started": now - 5000, "state": "cleaned", "took": 600,
                                                  "usage": {"input": 10, "output": 20, "cached": 0}, "changed": 3,
                                                  "pr": "https://example.invalid/pull/7", "warnings": ["w"]})
        self.state_file("agents/a-2/meta.json", {**base, "id": "a-2", "started": now - 60, "state": "running", "pid": os.getpid()})
        self.state_file("agents/a-3/meta.json", {**base, "id": "a-3", "started": now - 90, "state": "running", "pid": 2 ** 22 + 12345})
        self.state_file("agents/a-4/meta.json", "not json")
        a = self.ok("GET", "/api/dash/agents")
        self.assertEqual([r["id"] for r in a["running"]], ["a-2", "a-3"])
        self.assertEqual(a["running"][1]["state"], "lost")  # its process is gone
        self.assertGreaterEqual(a["running"][0]["seconds"], 60)
        fin = a["finished"][0]
        self.assertEqual((fin["id"], fin["seconds"], fin["changed"], fin["warnings"], fin["tokens"]["output"]), ("a-1", 600, 3, ["w"], 20))
        self.assertEqual(a["week_by_pool"]["go"], {"runs": 1, "output": 20})

    def test_task_statistics(self):
        a = self.ok("POST", "/api/tasks", {"title": "Alpha", "status": "review", "assignee": "claude"}, actor="claude")
        b = self.ok("POST", "/api/tasks", {"title": "Beta", "assignee": "gemini", "model": "opus-5.5"}, actor="gemini")
        c = self.ok("POST", "/api/tasks", {"title": "Gamma"})
        self.ok("POST", f"/api/tasks/{c['key']}/dependencies", {"depends_on": b["key"]})
        self.ok("PATCH", f"/api/tasks/{b['key']}", {"status": "done"}, actor="gemini")
        d = self.ok("POST", "/api/tasks", {"title": "Delta", "assignee": "gemini"})
        self.ok("PATCH", f"/api/tasks/{d['key']}", {"status": "in_progress"})
        s = self.ok("GET", "/api/dash/tasks")
        self.assertEqual(s["counts"]["review"], 1)
        self.assertEqual(s["counts"]["done"], 1)
        self.assertEqual(s["total"], 4)
        self.assertEqual([r["key"] for r in s["review"]], [a["key"]])
        self.assertGreaterEqual(s["review"][0]["waited"], 0)
        self.assertEqual(s["blocked"], [])  # its dependency is done
        self.assertEqual(len(s["done_per_day"]), 14)
        self.assertEqual(s["done_per_day"][-1]["n"], 1)
        self.assertEqual(s["done_last_7"], 1)
        self.assertEqual(s["done_by_assignee"], [{"name": "gemini", "n": 1}])
        self.assertEqual(s["done_by_model"], [{"name": "opus-5.5", "n": 1}])
        self.assertEqual(s["stalled"], [])
        self.assertTrue(s["activity"])
        e = self.ok("POST", "/api/tasks", {"title": "Epsilon"})
        self.ok("POST", f"/api/tasks/{e['key']}/dependencies", {"depends_on": d["key"]})
        self.assertEqual([r["key"] for r in self.ok("GET", "/api/dash/tasks")["blocked"]], [e["key"]])

    def test_prs_and_repo_fail_quietly(self):
        dashboard.run = lambda cmd, timeout=10: None
        dashboard._prs.at = dashboard._repo.at = 0
        p = self.ok("GET", "/api/dash/prs")
        self.assertEqual((p["prs"], p["unavailable"]), ([], True))
        self.assertEqual(self.ok("GET", "/api/dash/repo")["commits"], [])

    def test_prs_repo_and_bench(self):
        def fake(cmd, timeout=10):
            if cmd[0] == "gh":
                return json.dumps([{"number": 3, "title": "T", "state": "MERGED", "url": "https://x.invalid/3", "updatedAt": "2026-01-01T00:00:00Z", "extra": 1}])
            return "abc1234\t1795000000\tAda\tfeat: a\ttab\n"
        dashboard.run = fake
        dashboard._prs.at = dashboard._repo.at = 0
        p = self.ok("GET", "/api/dash/prs")
        self.assertEqual(p["prs"][0]["number"], 3)
        self.assertNotIn("extra", p["prs"][0])
        self.state_file("bench.jsonl", json.dumps({"at": "2026-11-29T00:00:00Z", "commit": "abc", "modes": {"europe/terrain": 3.5}}) + "\nbroken\n")
        r = self.ok("GET", "/api/dash/repo")
        self.assertEqual(r["commits"][0], {"hash": "abc1234", "at": 1795000000, "author": "Ada", "subject": "feat: a\ttab"})
        self.assertEqual(r["bench"], [{"at": "2026-11-29T00:00:00Z", "commit": "abc", "modes": {"europe/terrain": 3.5}}])

    def test_bench_record(self):
        log = "BENCH europe, terrain mode: GPU median 3.21 ms\nBENCH alps, political mode: GPU median 1.00 ms\nBENCH other line\n"
        with tempfile.TemporaryDirectory() as d:
            r = subprocess.run([sys.executable, str(HERE / "bench_record.py"), "abc1234"], input=log, text=True,
                               env=dict(os.environ, PORTOLAN_STATE=d), capture_output=True)
            self.assertEqual((r.returncode, r.stdout), (0, ""))
            row = json.loads((Path(d) / "bench.jsonl").read_text())
        self.assertEqual((row["commit"], row["modes"]), ("abc1234", {"europe/terrain": 3.21, "alps/political": 1.0}))


class MigrationTests(unittest.TestCase):
    def test_old_db_is_migrated_in_place(self):
        with tempfile.TemporaryDirectory() as d:
            c = sqlite3.connect(Path(d) / "tracker.db")
            c.executescript(OLD_SCHEMA_TASKS)
            c.execute("INSERT INTO tasks(title,status,created_at,updated_at,created_by,updated_by) VALUES('old','review','t','t','user','user')")
            c.execute("INSERT INTO tasks(title,parent_id,created_at,updated_at,created_by,updated_by) VALUES('old child',1,'t','t','user','user')")
            c.execute("INSERT INTO comments(task_id,author,body,created_at) VALUES(1,'user','kept','t')")
            c.commit()
            c.close()
            store = server.Store(d)
            for _ in range(2):  # starting again changes nothing
                server.Store(d)
            conn = store.conn()
            self.assertEqual(conn.execute("PRAGMA user_version").fetchone()[0], len(server.MIGRATIONS))
            self.assertEqual(conn.execute("SELECT COUNT(*) FROM dependencies").fetchone()[0], 0)
            self.assertEqual([r["title"] for r in conn.execute("SELECT title FROM tasks ORDER BY id")], ["old", "old child"])
            self.assertEqual(conn.execute("SELECT body FROM comments").fetchone()[0], "kept")
            conn.close()
            t = store.get_task(1)
            self.assertEqual((t["subtasks"], t["depends_on"], t["blocks"], t["blocked"]), (1, [], [], False))
            # the copy made just before the change is the old schema, untouched
            before = sqlite3.connect(Path(d) / "tracker.db.before-v1")
            self.assertEqual(before.execute("SELECT COUNT(*) FROM tasks").fetchone()[0], 2)
            self.assertEqual(before.execute("SELECT COUNT(*) FROM sqlite_master WHERE name='dependencies'").fetchone()[0], 0)
            before.close()
            store.add_dependency("user", 1, {"depends_on": "P-2"})
            self.assertEqual(store.get_task(1)["blocked_by"], ["P-2"])
            self.assertEqual(store.get_task(2)["blocks"][0]["key"], "P-1")

    def test_fresh_db_makes_no_backup(self):
        with tempfile.TemporaryDirectory() as d:
            server.Store(d)
            self.assertFalse((Path(d) / "tracker.db.before-v1").exists())


class LinkTests(Base):
    def mk(self, title, **kw):
        return self.ok("POST", "/api/tasks", {"title": title, **kw})["key"]

    def get(self, k):
        return self.ok("GET", f"/api/tasks/{k}")

    def set_status(self, k, st, **kw):
        return self.req("PATCH", f"/api/tasks/{k}", {"status": st}, **kw)

    def test_closed_status(self):
        t = self.mk("set aside")
        self.assertEqual(self.ok("PATCH", f"/api/tasks/{t}", {"status": "closed"})["status"], "closed")
        self.assertIn(t, [x["key"] for x in self.ok("GET", "/api/board")["tasks"] if x["status"] == "closed"])

    def test_dependencies_link_unlink_and_show(self):
        a, b = self.mk("A"), self.mk("B")
        last = self.ok("GET", "/api/events")["last"]
        got = self.ok("POST", f"/api/tasks/{b}/dependencies", {"depends_on": a}, actor="claude")
        self.assertEqual([x["key"] for x in got["depends_on"]], [a])
        self.assertEqual((got["blocked"], got["blocked_by"]), (True, [a]))
        ga = self.get(a)
        self.assertEqual([(x["key"], x["status"]) for x in ga["blocks"]], [(b, "todo")])
        self.assertFalse(ga["blocked"])
        brd = {x["key"]: x for x in self.ok("GET", "/api/board")["tasks"]}
        self.assertTrue(brd[b]["blocked"])
        self.assertEqual((brd[a]["blocks"], brd[b]["deps"], brd[b]["open_deps"]), (1, 1, 1))
        self.assertIn([int(b[2:]), int(a[2:])], self.ok("GET", "/api/board")["dependencies"])
        # linking twice is harmless and silent
        self.ok("POST", f"/api/tasks/{b}/dependencies", {"depends_on": a})
        ev = self.ok("GET", f"/api/events?since={last}")["events"]
        self.assertEqual([(e["kind"], e["actor"], e["task"]) for e in ev], [("dependency_added", "claude", b)])
        self.assertIn(a, ev[0]["summary"])
        # once A is done, B is no longer blocked
        self.ok("PATCH", f"/api/tasks/{a}", {"status": "done"})
        self.assertFalse(self.get(b)["blocked"])
        self.ok("PATCH", f"/api/tasks/{a}", {"status": "todo"})
        self.assertTrue(self.get(b)["blocked"])
        got = self.ok("DELETE", f"/api/tasks/{b}/dependencies/{a}")
        self.assertEqual((got["depends_on"], got["blocked"]), ([], False))
        self.assertEqual(self.get(a)["blocks"], [])
        self.bad("DELETE", f"/api/tasks/{b}/dependencies/{a}", status=404)
        ev = self.ok("GET", f"/api/events?since={last}&actor=user")["events"]
        self.assertEqual([e["kind"] for e in ev if e["kind"].startswith("dependency")], ["dependency_removed"])

    def test_dependency_bad_input(self):
        a = self.mk("A")
        self.bad("POST", f"/api/tasks/{a}/dependencies", {})
        self.bad("POST", f"/api/tasks/{a}/dependencies", {"depends_on": "P-99999"})
        self.bad("POST", f"/api/tasks/{a}/dependencies", {"depends_on": "zzz"})
        self.bad("POST", f"/api/tasks/{a}/dependencies", {"depends_on": a})
        self.bad("POST", "/api/tasks/P-99999/dependencies", {"depends_on": a}, status=404)

    def test_dependency_cycles(self):
        a, b, c = self.mk("A"), self.mk("B"), self.mk("C")
        self.ok("POST", f"/api/tasks/{b}/dependencies", {"depends_on": a})
        self.ok("POST", f"/api/tasks/{c}/dependencies", {"depends_on": b})
        for x, y in ((a, c), (a, b)):  # A on C closes A>B>C>A; A on B closes A>B>A
            d = self.bad("POST", f"/api/tasks/{x}/dependencies", {"depends_on": y})
            self.assertIn("cycle", d["error"])
        # a cycle through parents: a child that must wait for its own parent can never finish it
        p, ch = self.mk("parent"), self.mk("child")
        self.ok("PUT", f"/api/tasks/{ch}/parent", {"parent": p})
        self.assertIn("cycle", self.bad("POST", f"/api/tasks/{ch}/dependencies", {"depends_on": p})["error"])
        # and the other way: a parent that depends on a task which sits under it
        self.ok("POST", f"/api/tasks/{p}/dependencies", {"depends_on": a})
        self.assertIn("cycle", self.bad("POST", f"/api/tasks/{a}/dependencies", {"depends_on": p})["error"])

    def test_parent_set_clear_and_cycles(self):
        p, ch, g = self.mk("P"), self.mk("C"), self.mk("G")
        last = self.ok("GET", "/api/events")["last"]
        got = self.ok("PUT", f"/api/tasks/{ch}/parent", {"parent": p}, actor="claude")
        self.assertEqual((got["parent_key"], got["parent"]["key"]), (p, p))
        self.assertEqual([x["key"] for x in self.get(p)["subtasks_list"]], [ch])
        self.ok("PUT", f"/api/tasks/{g}/parent", {"parent": ch})
        for x, y in ((p, g), (p, ch), (ch, ch)):  # under its own descendant, under its own child, under itself
            self.assertIn("cycle" if x != y else "itself", self.bad("PUT", f"/api/tasks/{x}/parent", {"parent": y})["error"])
        self.bad("PUT", f"/api/tasks/{g}/parent", {"parent": "P-99999"})
        self.bad("PUT", f"/api/tasks/{g}/parent", {})
        # a dependency path counts too: P waits for X, so P cannot also sit under X (X would wait for its own subtask)
        x = self.mk("X")
        self.ok("POST", f"/api/tasks/{p}/dependencies", {"depends_on": x})
        self.assertIn("cycle", self.bad("PUT", f"/api/tasks/{p}/parent", {"parent": x})["error"])
        got = self.ok("DELETE", f"/api/tasks/{ch}/parent", actor="claude")
        self.assertEqual((got["parent_key"], got["parent"]), (None, None))
        ev = [e for e in self.ok("GET", f"/api/events?since={last}")["events"] if e["kind"] == "task_updated"]
        self.assertEqual([e["actor"] for e in ev], ["claude", "user", "claude"])
        self.assertEqual(ev[0]["data"]["fields"], ["parent_id"])
        self.assertTrue(ev[0]["summary"].startswith("parent "))
        # moving to another parent
        self.ok("PUT", f"/api/tasks/{ch}/parent", {"parent": p})
        self.ok("PUT", f"/api/tasks/{ch}/parent", {"parent": x})
        self.assertEqual(self.get(p)["subtasks_list"], [])

    def test_done_refused_while_subtasks_open(self):
        p, s1, s2 = self.mk("parent"), self.mk("s1"), self.mk("s2")
        for s in (s1, s2):
            self.ok("PUT", f"/api/tasks/{s}/parent", {"parent": p})
        self.assertEqual(self.get(p)["subtasks"], 2)
        r = self.set_status(p, "done")
        self.assertEqual(r[0], 409, r[1])
        self.assertIn(s1, r[1]["error"])
        self.assertIn(s2, r[1]["error"])
        self.assertEqual(self.get(p)["status"], "todo")
        self.ok("PATCH", f"/api/tasks/{s1}", {"status": "done"})
        self.assertEqual(self.set_status(p, "done")[0], 409)
        self.ok("PATCH", f"/api/tasks/{s2}", {"status": "closed"})  # closed counts as settled
        t = self.get(p)
        self.assertEqual((t["subtasks"], t["subtasks_done"]), (2, 2))
        self.assertEqual(self.set_status(p, "done")[0], 200)
        # other statuses are never held back, and neither is closed
        q, qs = self.mk("q"), self.mk("qs")
        self.ok("PUT", f"/api/tasks/{qs}/parent", {"parent": q})
        for st in ("review", "in_progress", "backlog", "closed"):
            self.assertEqual(self.set_status(q, st)[0], 200, st)

    def test_done_refused_while_dependency_open(self):
        a, b = self.mk("A"), self.mk("B")
        self.ok("POST", f"/api/tasks/{b}/dependencies", {"depends_on": a})
        r = self.set_status(b, "done", actor="claude")
        self.assertEqual(r[0], 409)
        self.assertIn(a, r[1]["error"])
        self.assertIn("depends", r[1]["error"])
        self.assertEqual(self.set_status(b, "review")[0], 200)
        self.ok("PATCH", f"/api/tasks/{a}", {"status": "closed"})
        self.assertEqual(self.set_status(b, "done")[0], 200)
        # reopening the dependency later does not undo B, and B can be closed at any time
        self.ok("PATCH", f"/api/tasks/{a}", {"status": "todo"})
        self.assertEqual(self.get(b)["status"], "done")
        c = self.mk("C")
        self.ok("POST", f"/api/tasks/{c}/dependencies", {"depends_on": a})
        self.assertEqual(self.set_status(c, "closed")[0], 200)

    def test_both_reasons_in_one_message(self):
        p, s, d = self.mk("p"), self.mk("s"), self.mk("d")
        self.ok("PUT", f"/api/tasks/{s}/parent", {"parent": p})
        self.ok("POST", f"/api/tasks/{p}/dependencies", {"depends_on": d})
        err = self.set_status(p, "done")[1]["error"]
        self.assertIn("subtasks", err)
        self.assertIn("depends", err)

    def test_create_with_parent_and_old_status_rules_stay(self):
        p = self.mk("p")
        s = self.ok("POST", "/api/tasks", {"title": "s", "parent": p})["key"]
        self.assertEqual(self.get(s)["parent_key"], p)
        self.bad("POST", "/api/tasks", {"title": "x", "status": "nope"})


class LinkCliTests(Base):
    def test_cli_links(self):
        add = lambda t, *a: re.search(r"P-\d+", self.run_cli("add", t, *a).stdout).group(0)  # noqa: E731
        p, c, a, b = add("parent"), add("child"), add("dep A"), add("needs A")
        self.assertIn(f"{c} is now a subtask of {p}", self.run_cli("link", c, "--parent", p).stdout)
        out = self.run_cli("link", b, "--depends-on", a, "--as", "agent").stdout
        self.assertIn(f"{b} depends on {a}", out)
        self.assertIn(f"blocked by {a}", out)
        shown = self.run_cli("show", b).stdout
        self.assertIn(f"depends on:", shown)
        self.assertIn(f"{a} [todo] dep A", shown)
        self.assertIn(f"BLOCKED by {a}", shown)
        self.assertIn(f"blocks:\n  {b} [todo] needs A", self.run_cli("show", a).stdout)
        shown = self.run_cli("show", p).stdout
        self.assertIn("subtasks (0/1 done or closed):", shown)
        self.assertIn(f"{c} [todo]", shown)
        self.assertIn(f"parent: {p} [todo] parent", self.run_cli("show", c).stdout)
        board = self.run_cli("board").stdout
        self.assertRegex(board, rf"{b} .*BLOCKED")
        self.assertRegex(board, rf"{p} .*0/1 subtasks")
        # the rules are reported plainly
        r = self.run_cli("set", p, "status=done", check=False)
        self.assertEqual(r.returncode, 1)
        self.assertIn(f"409 {p} can't be done yet; subtasks still open: {c} (todo)", r.stderr)
        r = self.run_cli("set", b, "status=done", check=False)
        self.assertIn(f"depends on tasks that are not done or closed: {a} (todo)", r.stderr)
        r = self.run_cli("link", a, "--depends-on", b, check=False)
        self.assertEqual(r.returncode, 1)
        self.assertIn("cycle", r.stderr)
        self.assertEqual(self.run_cli("link", a, check=False).returncode, 1)
        # closed: allowed, and hidden from the board like done
        self.run_cli("set", b, "status=closed")
        self.assertNotIn(b, self.run_cli("board").stdout)
        self.assertIn(b, self.run_cli("board", "--all").stdout)
        self.assertIn(b, self.run_cli("board", "--status", "closed").stdout)
        self.run_cli("set", c, "status=done")
        self.run_cli("set", p, "status=done")
        # unlink
        self.assertIn("no longer depends", self.run_cli("unlink", b, "--depends-on", a).stdout)
        self.assertEqual(self.run_cli("unlink", b, "--depends-on", a, check=False).returncode, 1)
        self.assertEqual(self.run_cli("unlink", c, "--parent", "P-99999", check=False).returncode, 1)
        self.assertIn("no parent now", self.run_cli("unlink", c, "--parent", p).stdout)
        self.assertEqual(json.loads(self.run_cli("show", c, "--json").stdout)["parent"], None)
        self.run_cli("link", c, "--parent", p)
        self.run_cli("unlink", c, "--parent")
        kinds = [e["kind"] for e in self.ok("GET", "/api/events")["events"] if e["task"] in (b, c)]
        self.assertIn("dependency_removed", kinds)
        self.assertIn("task_updated", kinds)


if __name__ == "__main__":
    unittest.main()
