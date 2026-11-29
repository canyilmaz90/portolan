#!/usr/bin/env python3
"""Append one line to ~/.local/state/portolan/bench.jsonl from the GPU bench's output on stdin (scripts/check.sh calls it).

Usage: bench_record.py <commit> < bench-log
Each "BENCH <view>, <mode> mode: GPU median <ms> ms" line becomes modes["<view>/<mode>"] = ms. The tracker's dashboard
draws the terrain-mode trend from the file. Prints nothing and never fails the check.
"""
import json
import os
import re
import sys
import time
from pathlib import Path


def main():
    modes = {f"{m[1]}/{m[2]}": float(m[3]) for m in re.finditer(r"^BENCH (\w+), (\w+) mode: GPU median ([\d.]+) ms", sys.stdin.read(), re.M)}
    if not modes:
        return
    d = Path(os.environ.get("PORTOLAN_STATE") or Path(os.environ.get("XDG_STATE_HOME") or Path.home() / ".local/state") / "portolan")
    d.mkdir(parents=True, exist_ok=True)
    with open(d / "bench.jsonl", "a") as f:
        f.write(json.dumps({"at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()), "commit": sys.argv[1] if len(sys.argv) > 1 else "", "modes": modes}) + "\n")


if __name__ == "__main__":
    try:
        main()
    except Exception:  # noqa: BLE001
        pass
