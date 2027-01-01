#!/usr/bin/env python3
"""Offline ASTC 4x4 test encoder. Original JPEGs remain as device fallback.

Use the Rust exporter, not a separate decoder, to match the current material
arrays and layer order exactly. Generate each mip via the same center-aligned
linear sampling as the existing Vulkan mip blits; no downscaling of mip 0.
Quality gates retain the original whole array if any meaningful mip fails.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import json
import math
import struct
import subprocess
import tempfile

import numpy as np
from PIL import Image

def next_mip(a):
    h,w,_=a.shape
    nh,nw=max(1,h//2),max(1,w//2)
    # Vulkan LINEAR blit samples the source at destination pixel centers.
    y=(np.arange(nh)+0.5)*h/nh-0.5;x=(np.arange(nw)+0.5)*w/nw-0.5
    y0=np.floor(y).astype(int);x0=np.floor(x).astype(int)
    yy=(y-y0)[:,None,None];xx=(x-x0)[None,:,None]
    y1=np.clip(y0+1,0,h-1);x1=np.clip(x0+1,0,w-1)
    y0=np.clip(y0,0,h-1);x0=np.clip(x0,0,w-1)
    f=a.astype(np.float32)
    out=(f[y0[:,None],x0]*(1-xx)+f[y0[:,None],x1]*xx)*(1-yy)+(f[y1[:,None],x0]*(1-xx)+f[y1[:,None],x1]*xx)*yy
    return np.clip(np.floor(out+0.5),0,255).astype(np.uint8)

def run(*args):
    subprocess.run(args, check=True, stdout=subprocess.DEVNULL)

def compress_layer(args):
    encoder, folder, layer, image, threads, threshold = args
    folder.mkdir(parents=True,exist_ok=True)
    mip=0;records=[];chunks=[]
    while True:
        h,w,_=image.shape
        inp=folder/'input.png';out=folder/'compressed.astc';dec=folder/'decoded.png'
        Image.fromarray(image).save(inp,compress_level=1)
        def attempt(quality):
            run(encoder,'-cl',str(inp),str(out),'4x4',quality,'-j',str(threads),'-silent')
            run(encoder,'-dl',str(out),str(dec),'-j',str(threads),'-silent')
            decoded=np.array(Image.open(dec).convert('RGB'),dtype=np.float32)
            mse=float(np.mean((image.astype(np.float32)-decoded)**2))
            psnr=99. if mse<1e-12 else 10*math.log10(255**2/mse)
            data=out.read_bytes()
            assert data[:4]==bytes.fromhex('13aba15c') and data[4:7]==bytes([4,4,1])
            assert int.from_bytes(data[7:10],'little')==w and int.from_bytes(data[10:13],'little')==h and int.from_bytes(data[13:16],'little')==1
            assert len(data)-16==math.ceil(w/4)*math.ceil(h/4)*16
            return psnr,data[16:]
        psnr,payload=attempt('-medium')
        # Larger levels are visible. Re-encode only failing levels at higher
        # offline effort, then reject the whole material if still under gate.
        gate=threshold if mip==0 else threshold-2
        if min(w,h)>=8 and psnr<gate:
            p2,b2=attempt('-thorough')
            if p2>psnr: psnr,payload=p2,b2
        records.append({'layer':layer,'mip':mip,'w':w,'h':h,'psnr':round(psnr,3),'pass':min(w,h)<8 or psnr>=gate})
        chunks.append(payload)
        if mip==0:
            # A small set of inspectable full-size decoded source samples.
            (folder/'base.astc').write_bytes(bytes.fromhex('13aba15c')+bytes([4,4,1])+w.to_bytes(3,'little')+h.to_bytes(3,'little')+(1).to_bytes(3,'little')+payload)
        if w==1 and h==1: break
        image=next_mip(image);mip+=1
    return chunks,records

def main():
    p=argparse.ArgumentParser()
    p.add_argument('--sources',type=Path,required=True)
    p.add_argument('--output',type=Path,required=True)
    p.add_argument('--report',type=Path,required=True)
    p.add_argument('--encoder',required=True)
    p.add_argument('--workers',type=int,default=4)
    p.add_argument('--threads',type=int,default=2)
    args=p.parse_args()
    source=(args.sources/'source.bin').read_bytes()
    assert len(source)==8
    report=[]; accepted=[]
    with tempfile.TemporaryDirectory(prefix='veyra-astc-',dir=args.output.parent) as temp,ThreadPoolExecutor(max_workers=args.workers) as pool:
        for line in (args.sources/'manifest.tsv').read_text().splitlines():
            name,w,h,layers,channels,flags=line.split('\t')
            w,h,layers,channels,flags=map(int,(w,h,layers,channels,flags))
            data=np.fromfile(args.sources/f'{name}.rgb',dtype=np.uint8).reshape(layers,h,w,channels)
            assert channels==3
            # 4x4 is the highest ASTC LDR bitrate. Do not substitute smaller
            # source images or use a normal-map swizzle on shader data.
            threshold=32. if name not in ('earthNrm','ruralNrm','earthRelief','warehouseRelief') else 31.
            tasks=[(args.encoder,Path(temp)/name/str(i),i,data[i],args.threads,threshold) for i in range(layers)]
            result=list(pool.map(compress_layer,tasks))
            records=[v for _,r in result for v in r]
            mips=len(result[0][0])
            payload=b''.join(result[layer][0][mip] for mip in range(mips) for layer in range(layers))
            base=[r['psnr'] for r in records if r['mip']==0]
            passed=all(r['pass'] for r in records)
            rgba_bytes=sum(max(1,w>>i)*max(1,h>>i)*layers*4 for i in range(mips))
            entry={'name':name,'width':w,'height':h,'layers':layers,'mips':mips,'accepted':passed,
                'min_base_psnr':min(base),'mean_base_psnr':sum(base)/len(base),'base_threshold':threshold,
                'astc_bytes':len(payload),'rgba_mip_bytes':rgba_bytes,'levels':records}
            report.append(entry)
            print(f"{name}: {'ASTC' if passed else 'KEEP RGB'} {w}x{h} x{layers}, min/mean base PSNR {min(base):.2f}/{sum(base)/len(base):.2f}, {len(payload)}B vs RGBA {rgba_bytes}B",flush=True)
            if passed:
                key=name.encode('ascii')
                accepted.append(bytes([len(key)])+key+struct.pack('<6I',w,h,layers,channels,flags,len(payload))+payload)
    assert accepted, 'No quality-qualified material'
    args.output.write_bytes(b'VEYAST01'+source+struct.pack('<I',len(accepted))+b''.join(accepted))
    args.report.write_text(json.dumps(report,indent=2)+'\n')
    print(f"PASS bank {len(accepted)}/{len(report)} entries, {args.output.stat().st_size} bytes",flush=True)

if __name__=='__main__': main()
