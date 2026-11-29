#!/usr/bin/env bash
# Terrain-mode screenshots, one view per Godot run (one run shooting many views can shoot before far towns arrive),
# each holding /tmp/portolan-gpu.lock so renders from other worktrees wait their turn:
#   scripts/shots.sh <dir> <width> <height> <view>...   (views are the names in main.gd's _bench)
# PORTOLAN_DATE=1-Apr sets the season the land is drawn in (default: the game's, 1 Jan 1490).
set -u
cd "$(dirname "$0")/.."
dir=$(realpath -m "${1:?a directory}"); w=${2:?width}; h=${3:?height}; shift 3
mkdir -p "$dir"
for v in "$@"; do
  flock /tmp/portolan-gpu.lock timeout 300 xvfb-run -a -s "-screen 0 ${w}x${h}x24" godot --path godot --resolution "${w}x${h}" -- --views "$dir" --only "$v" ${PORTOLAN_DATE:+--date "$PORTOLAN_DATE"} </dev/null >/dev/null 2>&1
  rm -f "$dir/political-$v.png" "$dir/resources-$v.png"
done
ls "$dir"
