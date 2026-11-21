import base64
import http.client
import json
import os
import re
import subprocess
import sys
import tempfile
import threading
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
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
        src = (HERE / "static" / "app.js").read_text()
        code = re.sub(r"//.*", "", src)
        for bad in ("innerHTML", "outerHTML", "insertAdjacentHTML", "document.write", "eval(", "new Function", "srcdoc"):
            self.assertNotIn(bad, code, f"app.js must not use {bad}")
        for f in ("index.html", "app.js", "style.css"):
            self.assertNotRegex((HERE / "static" / f).read_text(), r"""(src|href)=["']?https?://|url\(["']?https?://""", f)


class CliTests(Base):
    def run_cli(self, *args, check=True, timeout=30):
        env = dict(os.environ, TRACKER_URL=f"http://127.0.0.1:{self.port}", TRACKER_DATA=self.tmp.name)
        r = subprocess.run([sys.executable, str(CLI), *args], capture_output=True, text=True, env=env, timeout=timeout)
        if check:
            self.assertEqual(r.returncode, 0, r.stderr + r.stdout)
        return r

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
        self.assertIn("http://192.168.68.53:8770/?k=", urls)
        self.assertIn("http://100.114.14.112:8770/?k=", urls)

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


if __name__ == "__main__":
    unittest.main()
