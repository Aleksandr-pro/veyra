#!/usr/bin/env python3
"""Fixed-quality A/B renderer checks at Galaxy A15 display dimensions.

No physical FPS is inferred from CPU software EGL. No publication. Capture
logs must confirm actual quality and render resolution for each measurement.
"""
import argparse, hashlib, json, os, pathlib, re, subprocess

TIMING = re.compile(r"Steady software EGL (\d+) frames: ([\d.]+) ms/frame, p50 ([\d.]+) ms, p95 ([\d.]+) ms, (\d+) tris/frame, (\d+) draws/frame")
QUALITY = re.compile(r"Capture quality=(\d+) render=(\d+)x(\d+) surface=(\d+)x(\d+)")
SCENES = ("start:1", "start:2", "wetpad:2", "mygarage-glass-north:2",
          "taiga-quarry-ultra:2", "winter-forest-ultra:2", "meridian-street-detail:2",
          "meridian-street-rain:2", "harbor-marina:2")
def run(exe, mode, quality, folder, frames, fallback):
    folder.mkdir(parents=True,exist_ok=True)
    env=dict(os.environ, LIBGL_ALWAYS_SOFTWARE="1", LP_NUM_THREADS="4",
             VEYRA_BENCH_FRAMES=str(frames),VEYRA_CAPTURE_QUALITY=str(quality))
    env.pop("VEYRA_DISABLE_MULTIDRAW",None)
    if fallback: env["VEYRA_DISABLE_MULTIDRAW"]="1"
    log=folder/(mode+".log")
    with log.open("wb") as out:
        subprocess.run([str(exe),"2340","1080",mode],cwd=folder,env=env,stdout=out,stderr=out,check=True)
    raw=log.read_text(errors="replace")
    m=TIMING.search(raw); q=QUALITY.search(raw)
    if not (m and q): raise RuntimeError(f"No verified quality and timing in {log}")
    expected_h=(540,810,1080)[quality]
    expected_w=round(expected_h*2340/1080)
    actual=tuple(map(int,q.groups()))
    if actual != (quality,expected_w,expected_h,2340,1080):
        raise RuntimeError(f"Asked for Q{quality} {expected_w}x{expected_h}, got {actual}")
    image=(folder/(mode+".ppm")).read_bytes()
    header=b"P6\n2340 1080\n255\n"
    if not image.startswith(header) or len(image)!=len(header)+2340*1080*3:
        raise RuntimeError("Capture dimensions invalid")
    info=dict(zip(("frames","mean_ms","p50_ms","p95_ms","triangles","draws"),map(float,m.groups())))
    info.update(quality=quality,render=[actual[1],actual[2]],image_sha256=hashlib.sha256(image).hexdigest())
    return info, memoryview(image)[len(header):]
def compare(a,b):
    # Numpy not required. Report both exact and tolerant metrics; tolerance
    # is not a substitute for the exact visual release gate.
    if len(a)!=len(b): raise ValueError("Image sizes differ")
    changed=above8=total=maximum=0
    for i in range(0,len(a),3):
        d=(abs(a[i]-b[i]),abs(a[i+1]-b[i+1]),abs(a[i+2]-b[i+2]))
        v=max(d); changed+=v!=0; above8+=v>8; total+=sum(d); maximum=max(maximum,v)
    return dict(exact=changed==0,changed_pixels=changed,above8_pixels=above8,max_channel_diff=maximum,mean_channel_diff=total/len(a))
def main():
    p=argparse.ArgumentParser()
    p.add_argument("reference",type=pathlib.Path)
    p.add_argument("candidate",type=pathlib.Path)
    p.add_argument("output",type=pathlib.Path)
    p.add_argument("--frames",type=int,default=12)
    p.add_argument("--scenes",nargs="+",default=SCENES)
    p.add_argument("--fallback",action="store_true")
    args=p.parse_args(); root=args.output.resolve(); root.mkdir(parents=True,exist_ok=True)
    exes={"reference":args.reference.resolve(),"candidate":args.candidate.resolve()}
    rows=[]
    for i,scene in enumerate(args.scenes):
        mode,q=scene.rsplit(":",1); quality=int(q)
        names=("reference","candidate") if i%2==0 else ("candidate","reference")
        results={}
        for name in names:
            results[name]=run(exes[name],mode,quality,root/f"{mode}-q{q}"/name,args.frames,args.fallback)
        old,pix_a=results["reference"]; new,pix_b=results["candidate"]
        row=dict(mode=mode,reference=old,candidate=new,visual=compare(pix_a,pix_b),
                 reduction_percent=(1-new["mean_ms"]/old["mean_ms"])*100)
        rows.append(row)
        (root/"results.json").write_text(json.dumps({"physical_30fps_confirmed":False,
            "publication_allowed":False,"software_only":True,"fallback_no_multidraw":args.fallback,"results":rows},indent=2)+"\n")
        print(f"{mode} Q{q} {old['mean_ms']:.1f} -> {new['mean_ms']:.1f} ms ({row['reduction_percent']:+.1f}% reduction); pixels changed {row['visual']['changed_pixels']}, draws {old['draws']:.0f}->{new['draws']:.0f}",flush=True)
    # Candidate is experimental if any image differs. Never publish based on this.
    return 0 if all(r["visual"]["exact"] for r in rows) else 1
if __name__=="__main__": raise SystemExit(main())
