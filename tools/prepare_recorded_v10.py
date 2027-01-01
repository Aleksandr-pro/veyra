#!/usr/bin/env python3
"""Create private game-only PCM bank from Pole Position's exact Huracán GDC 2019 recordings.
No audio is bundled in this source tree. Supply licensed WAVs locally. Requires ffmpeg,
numpy and scipy; deterministic signal processing, no generative audio or ML.
"""
import argparse, hashlib, pathlib, subprocess, struct
import numpy as np
from scipy import signal, ndimage
RATE=24000
NAMES={
 "t10":("lamborghini_huracan_t10_ext_bys_gearshifts_left_turn_point_XY_MKH8040.wav","3cc48a72de6089d39189a24dde7bcf5efb820c707627b9f2bb1ddfe6dd26cde6"),
 "t12":("lamborghini_huracan_t12_ext_start_idle_blips_off_XY_RSM191.wav","ebf1fa3fdb6118b46deeaad7d37b3eb756efa43f70a8cfccfe5b9108a798aed7"),
}
# Source, clip start/end, approximate bank firing-Hz start/end, engine-cycle count.
# No tachometer is recorded: V10 bank order 2.5/rev inferred from idle (~33.4Hz)
# and continuous runs. Receding pass-bys have a small Doppler pitch offset.
# Select windows away from close pass wind and shifts; not a single-cycle wavetable.
ROWS=[
 ('t12',17.0,21.8,33.4,33.4,16),
 ('t10',0.43,0.92,60.0,81.0,4),
 ('t10',1.68,2.38,76.0,97.0,8),
 ('t10',2.40,3.03,98.0,111.5,8),
 ('t10',5.10,5.84,116.0,127.0,8),
 ('t10',6.72,7.42,139.0,149.0,16),
 ('t10',8.20,9.08,157.0,167.0,16),
 ('t10',134.83,135.49,183.0,190.0,16),
 ('t10',9.61,10.34,222.0,257.0,16),
 ('t10',10.29,10.93,254.0,294.0,16),
 ('t10',11.03,11.45,302.0,324.0,16),
]
# Real throttle-release blip tails and receding drive. Off-load tone is a separate
# recording layer when available; high-rpm release is also governed by load/cut.
OFF=[
 ('t12',18.0,22.6,33.2,33.4,16),
 ('t12',30.78,31.45,109.0,69.0,4),
 ('t12',30.27,30.87,168.0,103.0,8),
 ('t12',29.72,30.33,270.0,163.0,8),
 ('t10',16.10,17.20,292.0,278.0,16),
]
# Recorded 140ms mechanical/exhaust gear-cut transients, not invented gunshot
# sounds. Their broad energy is separated from the loop with a gentle high-pass.
CLOSE=[
 ('t12',29.17,29.37,90.,205.,2),
 ('t12',29.30,29.50,155.,286.,4),
 ('t12',29.47,29.69,275.,285.,8),
]
EVENTS=[('t10',9.31,9.53),('t10',11.45,11.70),('t10',13.40,13.64)]
RELEASES=[('t12',29.58,29.89),('t12',34.08,34.37)]
def decode(src):
    name,sha=NAMES[src]
    path=args.input/name
    if hashlib.sha256(path.read_bytes()).hexdigest()!=sha:
        raise ValueError(f"Unexpected source checksum: {name}; use the exact GDC 2019 file")
    pcm=np.frombuffer(subprocess.check_output(['ffmpeg','-hide_banner','-loglevel','error','-i',str(path),'-map','0:a','-ac','1','-ar',str(RATE),'-f','f32le','-']),dtype='<f4').astype(np.float64)
    return pcm
def smoothstep(x):
    return x*x*(3.-2.*x)
def loop(row,kind):
    src,lo,hi,f0,f1,cycles=row
    a=raw[src][round(lo*RATE):round(hi*RATE)].copy()
    # Remove wind/DC below useful engine band; no harmonic synthesis.
    a=signal.sosfiltfilt(signal.butter(3, max(23.,min(65.,(f0+f1)*.17)), fs=RATE,btype='highpass',output='sos'),a)
    # Track the bank line in a narrowly constrained neighbourhood from observed
    # continuous spectrogram, then refine its phase by instantaneous demodulation.
    sec=np.arange(len(a))/RATE
    guide=np.interp(sec,[0,sec[-1]],[f0,f1])
    times=np.arange(.025,sec[-1]-.025,.008)
    found=[]
    for t in times:
        half=int(RATE*.04)
        k=int(t*RATE)
        ix=np.arange(k-half,k+half).clip(0,len(a)-1)
        v=a[ix]*np.hanning(len(ix))
        spec=np.abs(np.fft.rfft(v,n=16384))
        hz=np.arange(len(spec))*RATE/16384
        g=np.interp(t,sec,guide)
        mask=(hz>g*.80)&(hz<g*1.20)
        found.append(float(hz[mask][np.argmax(spec[mask])]))
    found=ndimage.gaussian_filter1d(np.array(found),1.2)
    freq=np.interp(sec,times,found)
    # Analytic tracking refines accumulated phase while preserving natural
    # waveform and the recording's broad-spectrum microtexture.
    phase=2*np.pi*np.cumsum(freq)/RATE
    base=signal.sosfiltfilt(signal.butter(3, max(10.,min(27.,np.median(freq)*.16)),fs=RATE,output='sos'),a*np.exp(-1j*phase))
    residual=np.unwrap(np.angle(base))
    residual=ndimage.gaussian_filter1d(residual, max(5.,RATE*.006))
    inst=(phase+residual)/(2*np.pi)
    # The unwrapped track must advance at plausible physical frequency.
    deriv=np.gradient(inst)*RATE
    if np.mean((deriv>freq*.65)&(deriv<freq*1.35))<.90:
        inst=phase/(2*np.pi)+np.angle(np.sum(base))/(2*np.pi)
    else:
        inst=np.cumsum(np.clip(deriv,freq*.72,freq*1.28))/RATE+inst[0]
    margin=round(.025*RATE)
    safe_lo=inst[margin];safe_hi=inst[-margin-1]
    overlap=1 if cycles<=4 else 2
    while (cycles+overlap)*5+2>safe_hi-safe_lo and cycles>2: cycles//=2
    total=(cycles+overlap)*5
    if total+2>safe_hi-safe_lo: raise ValueError(f"insufficient recorded cycles {row}, {safe_hi-safe_lo:.1f}")
    begin=np.floor((safe_lo+safe_hi-total)/2)
    begin=max(np.ceil(safe_lo),min(begin,np.floor(safe_hi-total)))
    center_hz=float(np.median(freq[(inst>begin)&(inst<begin+total)]))
    # Exact engine-cycle count and phase-matched overlap. Sample-bank entries
    # contain several different real revolutions, not repeated one-wave cycles.
    frames=max(1,round(cycles*5*RATE/center_hz))
    fade=max(1,round(frames*overlap/cycles))
    phase_out=begin+np.arange(frames+fade)*cycles*5/frames
    who=np.interp(phase_out,inst,np.arange(len(a)))
    clip=np.interp(who,np.arange(len(a)),a)
    out=clip[:frames].copy()
    u=smoothstep(np.arange(fade)/(fade-1))
    out[:fade]=clip[frames:frames+fade]*(1-u)+clip[:fade]*u
    out-=np.mean(out)
    rms=np.sqrt(np.mean(out*out))
    # Retain the crest factor from real recording, normalize per band modestly.
    scale=min(.28/max(rms,1e-8), .92/max(np.max(np.abs(out)),1e-8))
    out*=scale
    rpm=int(round(center_hz*24))
    print(f"{kind} {src} {lo:.2f}-{hi:.2f} s: {rpm} estimated RPM, {cycles} cycles, {frames} frames, period variation {freq.min():.1f}-{freq.max():.1f} Hz, source RMS {20*np.log10(rms):.1f} dBFS; peak {np.max(np.abs(out)):.3f}")
    return (kind,rpm,cycles,out)
def event(row,kind=2):
    src,lo,hi=row;a=raw[src][round(lo*RATE):round(hi*RATE)].copy()
    a=signal.sosfiltfilt(signal.butter(2,450,fs=RATE,btype='highpass',output='sos'),a)
    a*=np.minimum(1,np.arange(len(a))/(RATE*.008))*np.minimum(1,np.arange(len(a))[::-1]/(RATE*.045))
    a*=.90/max(np.max(np.abs(a)),1e-9)
    return (kind,0,0,a)
p=argparse.ArgumentParser();p.add_argument('input',type=pathlib.Path);p.add_argument('output',type=pathlib.Path);args=p.parse_args()
raw={x:decode(x) for x in NAMES}
records=sorted([loop(x,0) for x in ROWS],key=lambda x:x[1])+sorted([loop(x,1) for x in OFF],key=lambda x:x[1])+[event(x) for x in EVENTS]+[event(x,3) for x in RELEASES]+sorted([loop(x,4) for x in CLOSE],key=lambda x:x[1])
head=bytearray(b'VEYRV10R'+struct.pack('<II',len(records),RATE))
body=bytearray()
for kind,rpm,cycles,a in records:
    head+=struct.pack('<IIIII',kind,rpm,cycles,len(a),len(body))
    body+=np.rint(np.clip(a,-.99,.99)*32767).astype('<i2').tobytes()
args.output.parent.mkdir(parents=True,exist_ok=True)
args.output.write_bytes(head+body)
print(f"Prepared {len(records)} actual recorded segments, {len(head+body)} bytes; SHA256 {hashlib.sha256(head+body).hexdigest()}")
