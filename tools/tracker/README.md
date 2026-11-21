# Portolan task tracker

A small Jira-like tracker: Python 3 standard library only, SQLite, plain HTML/JS. The user works in the browser, agents with `scripts/task`.

- Run: `python3 tools/tracker/server.py` (port `TRACKER_PORT`, default 8770, on 0.0.0.0).
- Service: `ln -s $PWD/tools/tracker/portolan-tracker.service ~/.config/systemd/user/ && systemctl --user daemon-reload && systemctl --user enable --now portolan-tracker`.
- Data: `${XDG_DATA_HOME:-~/.local/share}/portolan-tracker/` (`tracker.db`, `files/`, `token`, `watch.cursor`); `TRACKER_DATA` overrides it.
- The user opens `scripts/task url`'s links once (they set a cookie). Every request needs the key (cookie `k`, header `X-Key` or `?k=`).
- CLI: `scripts/task --help`. Watch for the user's activity: `scripts/task watch` (exits when the user adds, edits or comments).
- Tests: `python3 -m unittest discover -s tools/tracker -q` (part of `scripts/check.sh --quick`).
- The UI builds DOM nodes only (no innerHTML); a test enforces it.
