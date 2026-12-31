#!/usr/bin/env python3
"""Reject a stable release unless the fixed-detail target-device suite passed.
Linux/software-rendering numbers are explicitly not acceptable as device proof."""
import argparse,json,pathlib,collections
from android_frame_gate import summarize
SCENES={"spawn","city-rain","city-night","city-clear","quarry","forest","winter","bridge","garage","heat-soak"}
VISUAL={"start","start-ultra","wetpad","mygarage-glass-north","drivecabin","taiga-quarry-ultra","winter-forest-ultra",
        "winter-storm","meridian-street-detail","meridian-street-night","meridian-street-rain",
        "meridian-restaurant-lumen-parking","harbor-marina","x6-garage","x6-rain"}
def verify(reports,visual,apk_sha,model):
    errors=[]
    by_scene=collections.Counter()
    by_time=set()
    for r in reports:
        scene=r.get("scenario")
        if scene not in SCENES:errors.append(f"Unknown stress route: {scene}");continue
        if r.get("model")!=model or r.get("apk_sha256")!=apk_sha or r.get("quality")!=2:
            errors.append(f"{scene}: wrong target phone, APK, or Ultra setting");continue
        stamp=r.get("device_start_epoch")
        if not isinstance(stamp,int) or stamp in by_time:
            errors.append(f"{scene}: duplicate/missing run time");continue
        by_time.add(stamp)
        ts=r.get("actual_present_ns",[])
        if not isinstance(ts,list) or any(not isinstance(t,int) for t in ts):
            errors.append(f"{scene}: missing actual present samples");continue
        elapsed=r.get("elapsed_s",0)
        if elapsed < (1200 if scene=="heat-soak" else 120):
            errors.append(f"{scene}: insufficient test duration");continue
        result=summarize(ts,elapsed)
        samples=r.get("quality_samples",[])
        def exact_ultra(sample):
            try:
                q,s,render,surface=sample
                rw,rh=map(int,render.split("x"));sw,sh=map(int,surface.split("x"))
                h=min(sh,1080)
                return q=="2" and float(s)==1. and rh==h and abs(rw-h*sw/sh)<=0.5+1e-5
            except (ValueError,TypeError,ZeroDivisionError):return False
        if not result["pass"] or not r.get("fixed_quality_confirmed") or not samples or not all(exact_ultra(s) for s in samples):
            errors.append(f"{scene}: 30fps/detail gate failed");continue
        if scene=="heat-soak":
            last=max(ts)
            if not summarize([t for t in ts if t>=last-300_000_000_000],300)["pass"]:
                errors.append("heat-soak: final five minutes did not sustain 30fps");continue
        by_scene[scene]+=1
    for scene in sorted(SCENES):
        if by_scene[scene]<(1 if scene=="heat-soak" else 2):
            errors.append(f"{scene}: missing repeated target-device runs")
    passed={x["mode"] for x in visual if x.get("exact") and x.get("fallback_exact",True)}
    if VISUAL-passed:errors.append(f"Missing exact baseline frames: {sorted(VISUAL-passed)}")
    return errors
def main():
    ap=argparse.ArgumentParser()
    ap.add_argument("--reports",nargs="+",type=pathlib.Path,required=True)
    ap.add_argument("--visual",type=pathlib.Path,required=True)
    ap.add_argument("--apk-sha256",required=True)
    ap.add_argument("--model",required=True)
    a=ap.parse_args()
    errors=verify([json.loads(p.read_text()) for p in a.reports],json.loads(a.visual.read_text()),a.apk_sha256,a.model)
    print(json.dumps({"pass":not errors,"blockers":errors},indent=2,ensure_ascii=False))
    raise SystemExit(bool(errors))
if __name__=="__main__":main()
