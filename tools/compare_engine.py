#!/usr/bin/env python3
"""Compare two compiled EGL capture examples, without changing game settings.
Usage: python3 tools/compare_engine.py /path/to/old/capture /path/to/new/capture
Run on an otherwise idle machine. Software EGL timing is not Android GPU FPS.
"""
import argparse
import hashlib
import os
from pathlib import Path
import re
import subprocess

SCENES = (
    "meridian-day", "meridian-street-detail", "meridian-architecture-night",
    "meridian-architecture-rain", "meridian-facade-close",
    "meridian-residential-balcony", "winter-reference",
)
def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("baseline", type=Path)
    ap.add_argument("candidate", type=Path)
    ap.add_argument("--output", type=Path, default=Path("engine-comparison"))
    ap.add_argument("--scenes", nargs="+", default=SCENES)
    ap.add_argument("--frames", type=int, default=24)
    ap.add_argument("--width", type=int, default=1040)
    ap.add_argument("--height", type=int, default=520)
    args = ap.parse_args()
    root = args.output.resolve()
    root.mkdir(parents=True, exist_ok=True)
    env = dict(os.environ, LIBGL_ALWAYS_SOFTWARE="1", LP_NUM_THREADS="4",
               MESA_SHADER_CACHE_DIR=str(root / "cache"), VEYRA_BENCH_FRAMES=str(args.frames))
    binaries = [args.baseline.resolve(strict=True), args.candidate.resolve(strict=True)]
    for scene in args.scenes:
        results = []
        for label, binary in zip(("old", "new"), binaries):
            out = root / label
            out.mkdir(exist_ok=True)
            proc = subprocess.run([str(binary), str(args.width), str(args.height), scene],
                                  cwd=out, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                  check=True, text=True)
            (out / (scene + ".log")).write_text(proc.stdout)
            frame = re.search(r"Steady software EGL (\d+) frames: ([0-9.]+) ms/frame, p50 ([0-9.]+) ms, p95 ([0-9.]+) ms, (\d+) tris/frame, (\d+) draws/frame", proc.stdout)
            city = re.search(r"Urban sector VBO bytes (\d+)", proc.stdout)
            world = re.search(r"GPU bytes (\d+), chunks", proc.stdout)
            if not frame or not city or not world:
                raise RuntimeError(f"missing metrics for {label} {scene}")
            digest = hashlib.sha256((out / (scene + ".ppm")).read_bytes()).hexdigest()
            results.append((frame.groups(), int(city[1]), int(world[1]), digest))
        old, new = results
        print(f"{scene}: identical={old[3] == new[3]}, "
              f"ms {old[0][1]} -> {new[0][1]}, p95 {old[0][3]} -> {new[0][3]}, "
              f"tris {old[0][4]} -> {new[0][4]}, draws {old[0][5]} -> {new[0][5]}, "
              f"city bytes {old[1]} -> {new[1]}, world bytes {old[2]} -> {new[2]}", flush=True)
        if old[3] != new[3]:
            raise RuntimeError(f"rendered pixels changed in {scene}")
if __name__ == "__main__":
    main()
