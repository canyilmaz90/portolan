#!/usr/bin/env bash
# Screenshots of the map's views on the server's GPU (main.gd's --views), for looking at the art:
#   scripts/views.sh <dir> [width height]   (ONLY=a,b for just those views)
set -euo pipefail
cd "$(dirname "$0")/.."
dir=$(realpath -m "${1:?a directory for the screenshots}")
w=${2:-1920}
h=${3:-1080}
log=$(flock /tmp/portolan-gpu.lock timeout 300 xvfb-run -a -s "-screen 0 ${w}x${h}x24" godot --path godot --resolution "${w}x${h}" -- --views "$dir" ${ONLY:+--only "$ONLY"} </dev/null 2>&1)
if grep -E "SCRIPT ERROR|^ERROR" <<<"$log"; then exit 1; fi
ls "$dir"
