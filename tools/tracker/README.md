# Portolan task tracker

A small Jira-like tracker: Python 3 standard library only, SQLite, plain HTML/JS. The user works in the browser, agents with `scripts/task`.

- Run: `python3 tools/tracker/server.py` (port `TRACKER_PORT`, default 8770, on 0.0.0.0).
- Service: `ln -s $PWD/tools/tracker/portolan-tracker.service ~/.config/systemd/user/ && systemctl --user daemon-reload && systemctl --user enable --now portolan-tracker`.
- Data: `${XDG_DATA_HOME:-~/.local/share}/portolan-tracker/` (`tracker.db`, `files/`, `token`, `watch.cursor`); `TRACKER_DATA` overrides it.
- The user opens `scripts/task url`'s links once (they set a cookie). Every request needs the key (cookie `k`, header `X-Key` or `?k=`).
- CLI: `scripts/task --help`. Watch for the user's activity: `scripts/task watch` (exits when the user adds, edits or comments).
- Tests: `python3 -m unittest discover -s tools/tracker -q` (part of `scripts/check.sh --quick`).
- The UI builds DOM nodes only (no innerHTML); a test enforces it.

## Statuses and links

- Statuses: backlog, todo, in_progress, review, done, and `closed` (set aside, won't be done). `done` and `closed` both count as settled; the board shows Closed as its own last column and `task board` hides done and closed unless `--all` or `--status`.
- Links between existing tasks, from the task sheet ("Set parent...", "Add subtask...", "Add dependency..." with a searchable picker over open tasks) or `scripts/task link P-5 --parent P-3`, `link P-5 --depends-on P-4`, `unlink P-5 --parent`, `unlink P-5 --depends-on P-4`. A parent is `parent_id`; a dependency is a row of `dependencies(task_id, depends_on_id)`: the task can't be completed before the other is done or closed.
- Rules (server, HTTP 409 with the reason): a task can't be set to `done` while a subtask or a dependency is neither done nor closed; `closed` is always allowed; other statuses are never held back. Cycles are refused with 400, counting both kinds of link together: a subtask must be done before its parent and a dependency before its dependent, so a child that waits for its own parent is a cycle too. Only the move to `done` is checked against status; linking a task that is already done is allowed.
- A task is "blocked" while any dependency is open (badge on cards and lists); a parent shows its settled subtasks, e.g. 2/5.
- API: `POST /api/tasks/P-n/dependencies {"depends_on": "P-4"}`, `DELETE /api/tasks/P-n/dependencies/P-4`, `PUT /api/tasks/P-n/parent {"parent": "P-3"}`, `DELETE /api/tasks/P-n/parent` (`PATCH` with `parent` still works); `GET /api/tasks/P-n` carries `parent`, `subtasks_list`, `depends_on`, `blocks`, `blocked_by` with statuses; `GET /api/board` also lists `dependencies` as `[task, depends_on]` id pairs. Events: `dependency_added`, `dependency_removed` (on the dependent task), and `task_updated` for parent changes; from the UI the actor is `user`, which wakes `task watch`.
- Schema changes are numbered `MIGRATIONS` in `server.py` (`PRAGMA user_version`). On start an older db is first copied to `tracker.db.before-v<N>` (when it holds tasks), then migrated in one transaction.

## Dashboard

The page opens on the Dashboard tab (`#board` and `#groups` open the others). Each part has its own endpoint, `GET /api/dash/<part>` (same key as every endpoint), and paints as it arrives; the page refreshes every 30 s.

- `quota`: every pool of usage (claude, agy-gemini, agy-claude, go, free) with each window's used share, reset time and even-pace mark (`elapsed`, the share of the window's time gone); `state` is under (below an even spend: allowance lost at the reset), even, over, out or idle. Read from `quota.json` and `claude-usage.json` in `$PORTOLAN_STATE` (default `${XDG_STATE_HOME:-~/.local/state}/portolan/`), the files `scripts/agent` keeps. When `quota.json` is over 10 minutes old the server starts `scripts/agent quota --fresh` in the background (one at a time; `TRACKER_NO_REFRESH=1` turns that off).
- `agents`: the dispatcher's runs from `agents/*/meta.json` (running first, a run whose process is gone shows as lost; then the last 12 finished) and the last 7 days' spend per pool.
- `tasks`: counts by status, the review queue (oldest first, with the wait), blocked and stalled (in progress, idle 12 h) tasks, done per day for 14 days, done per assignee and model, median time to done, latest activity. Times come from the event log.
- `prs`: `gh pr list` run in a background thread, cached 4 minutes; empty and `unavailable` if gh is missing.
- `repo`: the last commits on main (`git log`) and the GPU bench's history. `scripts/check.sh` appends each full run's `BENCH ... mode: GPU median` lines, with commit and date, to `bench.jsonl` in the state directory through `bench_record.py`; the dashboard draws the terrain-mode trend per view.

The code is in `dashboard.py`, `static/dashboard.js` and `static/dashboard.css`.
