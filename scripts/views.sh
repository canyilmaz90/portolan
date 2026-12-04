#!/usr/bin/env bash
# Screenshots of the map's views on the server's GPU (main.gd's --views), for looking at the art:
#   scripts/views.sh <dir> [width height]   (ONLY=a,b for just those views; MEASURE=1 for --measure; GPU=1 for --gpu)
set -euo pipefail
cd "$(dirname "$0")/.."
dir=$(realpath -m "${1:?a directory for the screenshots}")
w=${2:-1920}
h=${3:-1080}
if [ "${GPU:-}" = "1" ]; then
  log=$(flock /tmp/portolan-gpu.lock timeout 300 xvfb-run -a -s "-screen 0 ${w}x${h}x24" godot --path godot --resolution "${w}x${h}" -- --gpu </dev/null 2>&1)
  if grep -E "SCRIPT ERROR|^ERROR" <<<"$log"; then exit 1; fi
  grep -E "^BENCH" <<<"$log" || true
  exit 0
fi
log=$(flock /tmp/portolan-gpu.lock timeout "${TIMEOUT:-300}" xvfb-run -a -s "-screen 0 ${w}x${h}x24" godot --path godot --resolution "${w}x${h}" -- --views "$dir" ${ONLY:+--only "$ONLY"} ${MEASURE:+--measure} </dev/null 2>&1) || {
  rc=$?
  echo "$log"
  exit $rc
}
if [ -n "${VERBOSE:-}" ]; then
  echo "$log"
fi
if grep -E "SCRIPT ERROR|^ERROR" <<<"$log"; then exit 1; fi
if [ -n "${MEASURE:-}" ]; then
  grep -E "^(MEASURE|BENCH|TOWN|MEMORY|STANDING)" <<<"$log" || true
else
  ls "$dir"
fi
