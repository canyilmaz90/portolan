#!/usr/bin/env bash
# Claude Code's SessionStart hook for this project (.claude/settings.json). It makes sure the task tracker
# (tools/tracker) is up, starting its systemd user unit if needed, and tells Claude to start the tracker's
# watcher (`scripts/task watch`). The watcher has to run inside the session, as a background Bash task: it
# exits when the user acts in the tracker, and that wakes the session. Its cursor is kept in the tracker's
# data dir, so changes made while no session ran are reported as soon as it starts.
cd "$(dirname "$0")/.." || exit 0
up() { curl -s -o /dev/null -m 3 -w '%{http_code}' "http://127.0.0.1:${TRACKER_PORT:-8770}/" | grep -q '^[0-9]'; }
state="up"
if ! up; then
  if systemctl --user cat portolan-tracker >/dev/null 2>&1; then
    systemctl --user start portolan-tracker >/dev/null 2>&1
    sleep 1
  fi
  if up; then state="started"; else state="down"; fi
fi
if [ "$state" = down ]; then
  context="The task tracker is not running and could not be started; start it with \`python3 tools/tracker/server.py\` (or its systemd user unit, tools/tracker/portolan-tracker.service), then start the watcher."
  shown="Portolan tracker: down"
else
  context="The task tracker is ${state}. Start its watcher now, before anything else: run \`scripts/task watch --interval 20\` as a background Bash task (run_in_background). It reports the user's changes since the last cursor and exits; when it does, read its output, act on what the user asked in the tracker, and start it again. Keep exactly one watcher running."
  shown="Portolan tracker: ${state}; Claude starts the watcher"
fi
jq -n --arg c "$context" --arg s "$shown" \
  '{systemMessage: $s, hookSpecificOutput: {hookEventName: "SessionStart", additionalContext: $c}}'
