#!/usr/bin/env python3
"""Read-only, physical Android 30-fps release gate. Run while driving a scenario.
No installation, no settings changes, no synthetic GPU claim.
Requires adb and a visible VEYRA SurfaceView. Export separate reports per route.
"""
import argparse, hashlib, json, math, pathlib, re, shlex, statistics, subprocess, time

PENDING = 2**63-1
MIN_DURATION = 120
def adb(serial,*args):
    cmd=["adb"] + (["-s",serial] if serial else []) + list(args)
    return subprocess.check_output(cmd,text=True,timeout=15,stderr=subprocess.STDOUT).strip()
def parse_latency(raw):
    lines=raw.splitlines()
    if not lines or not lines[0].strip().isdigit():
        raise ValueError("SurfaceFlinger did not return a refresh period")
    period=int(lines[0])
    if not 1_000_000<=period<=100_000_000:
        raise ValueError("Invalid refresh period")
    timestamps=set()
    for line in lines[1:]:
        fields=line.split()
        if len(fields)!=3: continue
        try: desired,actual,ready=map(int,fields)
        except ValueError: continue
        if 0<actual<PENDING and 0<ready<PENDING:
            timestamps.add(actual)
    return period,timestamps
def percentile(values,p):
    return sorted(values)[max(0,math.ceil(len(values)*p)-1)]
def summarize(timestamps, duration, expected_fps=30):
    ts=sorted(set(timestamps))
    if len(ts)<2:return {"pass":False,"reason":"no actual-present timestamps"}
    delta=[(b-a)/1e6 for a,b in zip(ts,ts[1:])]
    span=(ts[-1]-ts[0])/1e9
    fps=len(delta)/span
    # 40ms allows 30Hz cadence on 60/90/120/144Hz panels; one missed
    # 60Hz vblank generally becomes 50ms, and is reported as jank.
    missed=sum(d>40. for d in delta)
    return {"frames":len(ts),"span_s":span,"fps":fps,
            "p50_ms":percentile(delta,.50),"p95_ms":percentile(delta,.95),
            "p99_ms":percentile(delta,.99),"max_ms":max(delta),
            "over40ms":missed,"missed_fraction":missed/len(delta),
            "pass":span>=duration*.96 and fps>=expected_fps*.99 and
                   fps<=expected_fps*1.02 and missed/len(delta)<=.01 and
                   percentile(delta,.99)<=40.}
def pick_layer(serial, package):
    layers=adb(serial,"shell","dumpsys","SurfaceFlinger","--list").splitlines()
    candidates=[x for x in layers if package in x and "SurfaceView" in x and "Background" not in x]
    if len(candidates)!=1:raise RuntimeError(f"Select actual game surface with --layer; candidates {candidates!r}")
    return candidates[0]
def main():
    ap=argparse.ArgumentParser()
    ap.add_argument("--serial");ap.add_argument("--package",default="kz.veyra.drive")
    ap.add_argument("--layer");ap.add_argument("--seconds",type=int,default=300)
    ap.add_argument("--scenario",required=True,choices=["spawn","city-rain","city-night","city-clear","quarry","forest","winter","bridge","garage","heat-soak"])
    ap.add_argument("--out",required=True,type=pathlib.Path)
    ap.add_argument("--quality",type=int,default=2,choices=[0,1,2])
    args=ap.parse_args()
    if args.seconds<MIN_DURATION:ap.error("minimum two minutes per stress route")
    if args.scenario=="heat-soak" and args.seconds<1200:ap.error("heat soak requires at least 20 minutes")
    model=adb(args.serial,"shell","getprop","ro.product.model")
    platform=adb(args.serial,"shell","getprop","ro.board.platform")
    if adb(args.serial,"shell","getprop","ro.kernel.qemu")=="1":
        raise RuntimeError("emulators do not qualify as target hardware")
    layer=args.layer or pick_layer(args.serial,args.package)
    pkg=adb(args.serial,"shell","dumpsys","package",args.package)
    version=re.search(r"versionName=(\S+)",pkg)
    path=adb(args.serial,"shell","pm","path",args.package).splitlines()[0].removeprefix("package:")
    sha=adb(args.serial,"shell","sha256sum",shlex.quote(path)).split()[0]
    if not re.fullmatch(r"[a-f0-9]{64}",sha):raise RuntimeError("APK hash unavailable")
    _, before=parse_latency(adb(args.serial,"shell","dumpsys","SurfaceFlinger","--latency",shlex.quote(layer)))
    cutoff=max(before,default=0)
    device_start=int(adb(args.serial,"shell","date","+%s"))
    start=time.monotonic(); all_ts=set(); periods=set(); samples=0
    # The latency ring has 128 slots. Poll every 1.5s (45 frames at 30Hz).
    # Deduplicate actual present timestamps and fail if there is a gap.
    while time.monotonic()-start<args.seconds:
        period,ts=parse_latency(adb(args.serial,"shell","dumpsys","SurfaceFlinger","--latency",shlex.quote(layer)))
        periods.add(period);all_ts.update(t for t in ts if t>cutoff);samples+=1
        time.sleep(1.5)
    elapsed=time.monotonic()-start
    result=summarize(all_ts,elapsed)
    # Last five minutes of a thermal test are a separate mandatory gate.
    thermal=None
    if args.scenario=="heat-soak" and all_ts:
        last=max(all_ts);thermal=summarize([t for t in all_ts if t>=last-300_000_000_000],300)
    # App-side diagnostics confirm fixed resolution/quality, not display FPS.
    log=adb(args.serial,"logcat","-d","-v","epoch","-s","VeyraFrame:I","*:S")
    log="\n".join(line for line in log.splitlines() if re.match(r"^\d+\.\d+",line) and float(line.split()[0])>=device_start)
    matches=re.findall(r"quality=(\d+) scale=([\d.]+) render=(\d+x\d+) surface=(\d+x\d+)",log)
    # Audit only at least the expected number of recent reports. Missing
    # diagnostics cannot silently qualify a build.
    expected=max(1,int(args.seconds*29/150*.90))
    recent=matches
    def exact_resolution(render,surface):
        rw,rh=map(int,render.split("x"));sw,sh=map(int,surface.split("x"))
        h=min(sh,(540,810,1080)[args.quality])
        # Native renderer rounds the aspect-preserving width to nearest.
        return rh==h and abs(rw-h*sw/sh)<=0.5+1e-5
    pure=(len(recent)>=expected
          and all(int(q)==args.quality and float(s)==1. and exact_resolution(r,z) for q,s,r,z in recent)
          and len(set((r,z) for _,_,r,z in recent))==1)
    report={"model":model,"platform":platform,"package":args.package,"version":version.group(1) if version else None,
        "apk_sha256":sha,"scenario":args.scenario,"layer":layer,"refresh_periods_ns":sorted(periods),"polls":samples,
        "quality":args.quality,"fixed_quality_confirmed":pure,"present":result,"last_five_minutes":thermal,
        "device_start_epoch":device_start,"elapsed_s":elapsed,"actual_present_ns":sorted(all_ts),"quality_samples":recent}
    report["pass"]=bool(pure and result["pass"] and (thermal is None or thermal["pass"]))
    args.out.write_text(json.dumps(report,indent=2)+"\n")
    print(json.dumps({k:v for k,v in report.items() if k not in ("actual_present_ns","quality_samples")},indent=2));raise SystemExit(0 if report["pass"] else 1)
if __name__=="__main__":main()
