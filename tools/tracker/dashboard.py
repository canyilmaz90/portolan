"""The tracker's main dashboard: what the project's AI agents spend and have done, in a few small endpoints.

Python standard library only. Nothing here may block a request for long: the usage pools are read from the state files
the dispatcher (scripts/agent) keeps, the pull requests come from `gh` in a background thread with a few minutes' cache,
and git is asked with a short timeout. Failures show up as empty data, never as an error page.
"""
import calendar
import json
import os
import subprocess
import sys
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
RESOLVED = ("done", "closed")
WINDOW = {"5h": 5 * 3600, "7d": 7 * 86400, "30d": 30 * 86400}
# The pools scripts/agent spends, in the order the page shows them.
POOLS = [
    ("claude", "Claude (this plan)"),
    ("agy-gemini", "Antigravity: Gemini"),
    ("agy-claude", "Antigravity: Claude and GPT"),
    ("go", "opencode Go"),
    ("free", "opencode free models"),
]
QUOTA_MAX_AGE = 600  # seconds before the page asks scripts/agent for a fresh reading, in the background
PR_TTL, REPO_TTL = 240, 20
BENCH_KEEP = 60


def state_dir():
    env = os.environ.get("PORTOLAN_STATE")
    if env:
        return Path(env)
    return Path(os.environ.get("XDG_STATE_HOME") or Path.home() / ".local/state") / "portolan"


def load_json(p, default=None):
    try:
        return json.loads(Path(p).read_text())
    except (OSError, ValueError):
        return default


def run(cmd, timeout=10):
    """Run a command, returning its stdout, or None if it is missing, slow or fails. Replaced in tests."""
    try:
        r = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, timeout=timeout)
    except (OSError, subprocess.SubprocessError):
        return None
    return r.stdout if r.returncode == 0 else None


# ---------- usage pools ----------
def _windows(raw, now):
    out = []
    for w in raw or []:
        name = w.get("name")
        if name not in WINDOW:
            continue
        span = WINDOW[name]
        resets, used = float(w.get("resets") or 0), min(max(float(w.get("used") or 0), 0.0), 1.0)
        live = resets > now
        elapsed = min(max(1 - (resets - now) / span, 0.0), 1.0) if live else 0.0
        if not live:
            state = "idle"  # not started, or reset since the reading: nothing is at stake
        elif w.get("limited") or used >= 0.97:
            state = "out"
        elif used < elapsed - 0.10:
            state = "under"  # below an even spend: allowance that will be lost at the reset
        elif used > elapsed + 0.10:
            state = "over"
        else:
            state = "even"
        out.append({"name": name, "seconds": span, "used": round(used if live else 0.0, 4), "resets": resets if live else 0,
                    "elapsed": round(elapsed, 4), "state": state})
    out.sort(key=lambda w: w["seconds"])
    return out


def maybe_refresh(now, quota_at):
    """Ask scripts/agent for a fresh reading of the other pools, in the background and one at a time."""
    if os.environ.get("TRACKER_NO_REFRESH") or now - quota_at < QUOTA_MAX_AGE:
        return
    script = ROOT / "scripts" / "agent"
    sd = state_dir()
    lock = sd / "quota.refreshing"
    try:
        if not script.exists() or (lock.exists() and now - lock.stat().st_mtime < 300):
            return
        sd.mkdir(parents=True, exist_ok=True)
        lock.touch()
        subprocess.Popen(f"{sys.executable} {script} quota --fresh >/dev/null 2>&1; rm -f {lock}", shell=True,
                         start_new_session=True, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    except OSError:
        pass


def quota():
    now, sd = time.time(), state_dir()
    q = load_json(sd / "quota.json", {}) or {}
    cu = load_json(sd / "claude-usage.json", {}) or {}
    maybe_refresh(now, float(q.get("at") or 0))
    raw = dict(q.get("pools") or {})
    rl = cu.get("rate_limits") or {}
    raw["claude"] = [{"name": n, "used": float(rl[k].get("used_percentage") or 0) / 100, "resets": float(rl[k].get("resets_at") or 0)}
                     for k, n in (("five_hour", "5h"), ("seven_day", "7d")) if rl.get(k)]
    pools = []
    for pid, label in POOLS:
        ws = _windows(raw.get(pid), now)
        note = ""
        if pid == "free":
            note = "no allowance to meter"
        elif not ws:
            note = "no reading yet" if pid != "claude" else "no reading yet (the status line records it)"
        pools.append({"id": pid, "label": label, "windows": ws, "note": note})
    return {"now": now, "pools": pools, "others_at": float(q.get("at") or 0), "claude_at": float(cu.get("at") or 0),
            "errors": q.get("errors") or {}}


# ---------- the dispatcher's runs ----------
def agents(limit_done=12):
    now = time.time()
    runs = []
    for p in (state_dir() / "agents").glob("*/meta.json"):
        m = load_json(p)
        if not isinstance(m, dict) or not m.get("id"):
            continue
        u = m.get("usage") or {}
        state = m.get("state", "")
        started = float(m.get("started") or 0)
        alive = state != "running" or not m.get("pid") or Path(f"/proc/{m['pid']}").exists()
        runs.append({
            "id": m["id"], "key": m.get("key", ""), "title": m.get("title", ""), "pool": m.get("pool", ""), "model": m.get("model", ""),
            "state": state if alive else "lost", "started": started,
            "seconds": (now - started) if state == "running" else float(m.get("took") or 0),
            "tokens": {"input": u.get("input", 0), "output": u.get("output", 0), "cached": u.get("cached", 0)},
            "changed": m.get("changed"), "pr": m.get("pr") or "", "exit": m.get("exit"),
            "warnings": [str(w)[:200] for w in (m.get("warnings") or [])][:5],
        })
    running = sorted((r for r in runs if r["state"] in ("running", "lost")), key=lambda r: -r["started"])
    done = sorted((r for r in runs if r["state"] not in ("running", "lost")), key=lambda r: -r["started"])
    week = [r for r in done if now - r["started"] < 7 * 86400]
    spend = {}
    for r in week:
        s = spend.setdefault(r["pool"], {"runs": 0, "output": 0})
        s["runs"] += 1
        s["output"] += int(r["tokens"]["output"] or 0)
    return {"running": running, "finished": done[:limit_done], "total": len(runs), "week_by_pool": spend}


# ---------- the tracker's own statistics ----------
def _status_changes(c):
    """Per task, the times it moved to each status (from the event log), newest last."""
    moves = {}
    for r in c.execute("SELECT task_id, at, data FROM events WHERE kind='task_updated' AND data LIKE '%\"status\"%' ORDER BY id"):
        try:
            ch = json.loads(r["data"]).get("changes", {}).get("status")
        except ValueError:
            continue
        if ch:
            moves.setdefault(r["task_id"], []).append((r["at"], ch[1]))
    return moves


def key(n):
    return f"P-{n}"


def _parse(iso):
    return calendar.timegm(time.strptime(iso, "%Y-%m-%dT%H:%M:%SZ")) if iso else 0


def tasks_stats(store, days=14):
    now = time.time()
    c = store.conn()
    try:
        rows = {r["id"]: dict(r) for r in c.execute(
            "SELECT t.id, t.title, t.status, t.priority, t.assignee, t.model, t.created_at, t.updated_at, "
            "(SELECT COUNT(*) FROM dependencies d JOIN tasks x ON x.id=d.depends_on_id "
            " WHERE d.task_id=t.id AND x.status NOT IN ('done','closed')) AS open_deps FROM tasks t")}
        moves = _status_changes(c)
        events = [dict(r) for r in c.execute(
            "SELECT e.at, e.actor, e.kind, e.task_id, e.summary FROM events e ORDER BY e.id DESC LIMIT 14")]
        titles = {i: t["title"] for i, t in rows.items()}
    finally:
        c.close()

    def since(t, status):
        for at, to in reversed(moves.get(t["id"], [])):
            if to == status:
                return at
        return t["updated_at"]

    counts = {}
    for t in rows.values():
        counts[t["status"]] = counts.get(t["status"], 0) + 1
    review = sorted(({"key": key(t["id"]), "title": t["title"], "priority": t["priority"], "assignee": t["assignee"],
                      "model": t["model"], "since": since(t, "review")} for t in rows.values() if t["status"] == "review"),
                    key=lambda r: r["since"])
    for r in review:
        r["waited"] = max(0, now - _parse(r["since"]))
    blocked = [{"key": key(t["id"]), "title": t["title"], "open_deps": t["open_deps"], "status": t["status"]}
               for t in rows.values() if t["open_deps"] and t["status"] not in RESOLVED]
    stalled = sorted(({"key": key(t["id"]), "title": t["title"], "assignee": t["assignee"], "idle": now - _parse(t["updated_at"])}
                      for t in rows.values() if t["status"] == "in_progress" and now - _parse(t["updated_at"]) > 12 * 3600),
                     key=lambda r: -r["idle"])
    # done per day (UTC) over the last `days` days, per assignee and per model, and the time a done task took
    today = int(now // 86400)
    per_day = {today - i: 0 for i in range(days - 1, -1, -1)}
    by_assignee, by_model, cycle = {}, {}, []
    for t in rows.values():
        if t["status"] != "done":
            continue
        at = _parse(since(t, "done"))
        d = int(at // 86400)
        if d in per_day:
            per_day[d] += 1
        a = t["assignee"] or "unassigned"
        by_assignee[a] = by_assignee.get(a, 0) + 1
        if t["model"]:
            by_model[t["model"]] = by_model.get(t["model"], 0) + 1
        cycle.append(at - _parse(t["created_at"]))
    cycle.sort()
    day_fmt = lambda d: time.strftime("%Y-%m-%d", time.gmtime(d * 86400))  # noqa: E731
    return {
        "counts": {s: counts.get(s, 0) for s in ("backlog", "todo", "in_progress", "review", "done", "closed")},
        "total": len(rows),
        "review": review, "blocked": blocked, "stalled": stalled,
        "done_per_day": [{"day": day_fmt(d), "n": n} for d, n in per_day.items()],
        "done_last_7": sum(list(per_day.values())[-7:]),
        "done_by_assignee": sorted(({"name": k, "n": v} for k, v in by_assignee.items()), key=lambda x: -x["n"]),
        "done_by_model": sorted(({"name": k, "n": v} for k, v in by_model.items()), key=lambda x: -x["n"]),
        "median_cycle": cycle[len(cycle) // 2] if cycle else None,
        "activity": [{"at": e["at"], "actor": e["actor"], "kind": e["kind"], "task": key(e["task_id"]) if e["task_id"] else "",
                      "title": titles.get(e["task_id"], ""), "summary": e["summary"]} for e in events],
    }


# ---------- slow things, cached and fetched off the request thread ----------
class Cached:
    """A value that is refreshed in a thread at most every `ttl` seconds; a request gets what there is at once."""

    def __init__(self, fetch, ttl):
        self.fetch, self.ttl, self.lock = fetch, ttl, threading.Lock()
        self.value, self.at, self.busy = None, 0.0, False

    def _go(self):
        try:
            v = self.fetch()
        except Exception:  # noqa: BLE001 - a failing source is just empty
            v = None
        with self.lock:
            self.value, self.at, self.busy = v, time.time(), False

    def get(self, wait=0.0):
        with self.lock:
            stale = time.time() - self.at > self.ttl
            start = stale and not self.busy
            if start:
                self.busy = True
        if start:
            t = threading.Thread(target=self._go, daemon=True)
            t.start()
            t.join(wait)
        with self.lock:
            return self.value, self.at, self.busy


def _fetch_prs():
    out = run(["gh", "pr", "list", "--state", "all", "--limit", "20", "--json", "number,title,state,url,updatedAt"], timeout=25)
    if out is None:
        return None
    prs = json.loads(out)
    return [{k: p.get(k) for k in ("number", "title", "state", "url", "updatedAt")} for p in prs]


def _fetch_repo():
    out = run(["git", "log", "main", "-n", "12", "--format=%h%x09%at%x09%an%x09%s"], timeout=5)
    if out is None:
        out = run(["git", "log", "-n", "12", "--format=%h%x09%at%x09%an%x09%s"], timeout=5)
    commits = []
    for line in (out or "").splitlines():
        p = line.split("\t", 3)
        if len(p) == 4:
            commits.append({"hash": p[0], "at": int(p[1]), "author": p[2], "subject": p[3]})
    return commits


_prs, _repo = Cached(_fetch_prs, PR_TTL), Cached(_fetch_repo, REPO_TTL)


def prs():
    v, at, busy = _prs.get(wait=1.5)
    if v is None:
        return {"prs": [], "at": at, "loading": busy, "unavailable": not busy and at > 0}
    return {"prs": v, "at": at, "loading": False, "unavailable": False}


def bench():
    """The GPU bench's times per view and mode, from the lines scripts/check.sh appends: {at, commit, modes{name: ms}}."""
    runs = []
    try:
        lines = (state_dir() / "bench.jsonl").read_text().splitlines()[-BENCH_KEEP:]
    except OSError:
        lines = []
    for ln in lines:
        try:
            r = json.loads(ln)
            if isinstance(r.get("modes"), dict):
                runs.append({"at": r.get("at"), "commit": str(r.get("commit", ""))[:10],
                             "modes": {str(k): float(v) for k, v in r["modes"].items()}})
        except (ValueError, TypeError, AttributeError):
            continue
    return runs


def repo():
    v, _, _ = _repo.get(wait=2.0)
    return {"commits": v or [], "bench": bench()}


def part(name, store):
    if name == "quota":
        return quota()
    if name == "agents":
        return agents()
    if name == "tasks":
        return tasks_stats(store)
    if name == "prs":
        return prs()
    if name == "repo":
        return repo()
    return None
