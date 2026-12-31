#!/usr/bin/env python3
"""Native, same-resolution A/B renderer regression. No image tolerance.
Usage: python3 tools/engine_regression.py BASELINE_CAPTURE CANDIDATE_CAPTURE OUT_DIR
Executables are the release EGL capture examples built from each version.
Run on one idle host; software EGL times are not physical phone FPS.
"""
import argparse
import hashlib
import json
import os
import pathlib
import re
import subprocess
import sys

SCENES = (
    "start", "start-ultra", "wetpad", "mygarage-glass-north", "drivecabin",
    "taiga-quarry-ultra", "winter-forest-ultra", "winter-storm",
    "meridian-street-detail", "meridian-street-night",
    "meridian-street-rain", "meridian-restaurant-lumen-parking", "harbor-marina",
)
TIMING = re.compile(
    r"Steady software EGL (\d+) frames: ([\d.]+) ms/frame, p50 ([\d.]+) ms, "
    r"p95 ([\d.]+) ms, (\d+) tris/frame, (\d+) draws/frame"
)

def run(exe, mode, directory, frames, fallback=False):
    directory.mkdir(parents=True, exist_ok=True)
    env = dict(os.environ, LIBGL_ALWAYS_SOFTWARE="1", LP_NUM_THREADS="4",
               VEYRA_BENCH_FRAMES=str(frames))
    env.pop("VEYRA_DISABLE_MULTIDRAW", None)
    if fallback:
        env["VEYRA_DISABLE_MULTIDRAW"] = "1"
    log = directory / (mode + ".log")
    with log.open("wb") as out:
        subprocess.run([str(exe), "1440", "720", mode], cwd=directory, env=env,
                       stdout=out, stderr=out, check=True)
    content = log.read_text(errors="replace")
    m = TIMING.search(content)
    if not m:
        raise RuntimeError(f"No timing in {log}")
    img = directory / (mode + ".ppm")
    pixels = img.read_bytes()
    if not pixels.startswith(b"P6\n1440 720\n255\n") or len(pixels) != 1440*720*3+len(b"P6\n1440 720\n255\n"):
        raise RuntimeError(f"Unexpected frame dimensions or encoding: {img}")
    d = dict(zip(("frames","mean_ms","p50_ms","p95_ms","triangles","draw_calls"), map(float,m.groups())))
    d["sha256"] = hashlib.sha256(pixels).hexdigest()
    for pattern, label in [
        (r"Driver per frame: state (\d+)/(\d+) issued, uniforms (\d+)/(\d+) issued","driver"),
        (r"Ordered indexed batches: (\d+)/(\d+) actual/individual draws per frame","batches"),
    ]:
        m = re.search(pattern,content)
        if m:
            d[label] = list(map(int,m.groups()))
    return d

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("baseline", type=pathlib.Path)
    ap.add_argument("candidate", type=pathlib.Path)
    ap.add_argument("out", type=pathlib.Path)
    ap.add_argument("--frames", type=int, default=24)
    ap.add_argument("--scenes", nargs="+", default=SCENES)
    ap.add_argument("--fallback", action="store_true")
    args=ap.parse_args()
    a,b=args.baseline.resolve(),args.candidate.resolve()
    root=args.out.resolve()
    result=[]
    for i,mode in enumerate(args.scenes):
        # Alternate ordering to reduce warm-cache and system-load bias.
        versions=[("baseline",a),("candidate",b)]
        if i%2:versions.reverse()
        info={tag:run(exe,mode,root/tag,args.frames) for tag,exe in versions}
        lhs,rhs=info["baseline"],info["candidate"]
        exact=lhs["sha256"]==rhs["sha256"]
        no_extra_triangles=rhs["triangles"]<=lhs["triangles"]
        if args.fallback:
            info["fallback"]=run(b,mode,root/"fallback",args.frames,True)
            info["fallback_exact"]=info["fallback"]["sha256"]==rhs["sha256"]
        info.update(mode=mode,exact=exact,no_extra_triangles=no_extra_triangles)
        result.append(info)
        root.mkdir(parents=True,exist_ok=True)
        (root/"results.json").write_text(json.dumps(result,ensure_ascii=False,indent=2)+"\n")
        print(f"{mode}: {'EXACT' if exact else 'DIFF'}; "
              f"{lhs['mean_ms']:.1f}->{rhs['mean_ms']:.1f} ms; "
              f"{lhs['draw_calls']:.0f}->{rhs['draw_calls']:.0f} calls; "
              f"{lhs['triangles']:.0f}->{rhs['triangles']:.0f} triangles",flush=True)
    if not all(x["exact"] and x["no_extra_triangles"] and x.get("fallback_exact",True) for x in result):
        sys.exit(1)
if __name__=="__main__":
    main()
