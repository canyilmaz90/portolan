#!/usr/bin/env bash
# Every check, run before each commit; stops at the first that fails.
#   scripts/check.sh          Rust (format, lints, tests), the pipeline (types, tests), then the bridge, Godot's bench
#                             on the GPU, and the Linux and Android exports
#   scripts/check.sh --quick  Rust, the pipeline and the task tracker only
# The pipeline's content test reads the built map: run npm run map:build first on a fresh clone.
set -euo pipefail
cd "$(dirname "$0")/.."
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
step() { printf '\n== %s\n' "$*"; }

step "rustfmt"
cargo fmt --check
step "clippy"
cargo clippy -q --all-targets -- -D warnings
step "cargo test (the golden hash, saves and replays, content up to date, the map numbered as the sim)"
tests=$(cargo test -q 2>&1) || { echo "$tests"; exit 1; }
grep "^test result" <<<"$tests" | grep -v " 0 passed"
step "pipeline types"
npm run -s typecheck
step "pipeline tests"
npx vitest run --reporter=dot
step "tracker"
python3 -m unittest discover -s tools/tracker -q

[ "${1:-}" = "--quick" ] && { step "quick checks passed"; exit 0; }

step "bridge"
scripts/build-bridge.sh linux
step "Godot bench on the GPU"
out=$(mktemp -d)
# BENCH_TIMEOUT (seconds, 600 by default: the bench shoots every view in each mode first, about six minutes by
# 29 Nov) gives the bench longer where Vulkan falls back to the CPU (llvmpipe), as after a driver
# update before a reboot.
log=$(flock /tmp/portolan-gpu.lock timeout "${BENCH_TIMEOUT:-600}" xvfb-run -a -s "-screen 0 1920x1080x24" godot --path godot --resolution 1920x1080 -- --bench "$out" </dev/null 2>&1)
grep BENCH <<<"$log" || { echo "$log"; echo "the bench didn't finish"; exit 1; }
if grep -E "SCRIPT ERROR|^ERROR" <<<"$log"; then echo "Godot reported errors"; exit 1; fi
# Keep each view and mode's GPU time with the commit and date, for the tracker dashboard's trend.
python3 tools/tracker/bench_record.py "$(git rev-parse --short HEAD)" <<<"$log" || true
step "Linux export"
godot --headless --path godot --export-release "Linux" ../build/linux/portolan.x86_64 >"$out/export.log" 2>&1 || { cat "$out/export.log"; exit 1; }
if grep -E "SCRIPT ERROR|^ERROR" "$out/export.log"; then echo "the export reported errors"; exit 1; fi
step "Android export"
scripts/build-bridge.sh android
godot --headless --path godot --export-debug "Android" ../build/android/portolan.apk >"$out/android.log" 2>&1 || { cat "$out/android.log"; exit 1; }
if grep -E "SCRIPT ERROR|^ERROR" "$out/android.log"; then echo "the Android export reported errors"; exit 1; fi
ls -la build/linux/portolan.x86_64 build/linux/portolan.pck build/android/portolan.apk | awk '{print $5, $9}'
rm -rf "$out"
step "all checks passed"
