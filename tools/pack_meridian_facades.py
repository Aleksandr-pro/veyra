"""Resample original CC0 scans into existing 640² color/normal/roughness array layers.
Usage: python tools/pack_meridian_facades.py ../facade-src
"""
from PIL import Image
import numpy as np
from pathlib import Path
import sys
root=Path(sys.argv[1]);out=Path(__file__).resolve().parent.parent/'assets/meridian'
for source,name in [('concrete_wall_009','facade_cast'),('exterior_wall_cladding_03','facade_cladding'),('concrete_tile_facade','facade_dark_tile')]:
 def img(k):return Image.open(root/f'{source}_{k}.jpg').convert('RGB').resize((640,640),Image.Resampling.LANCZOS)
 d=np.asarray(img('Diffuse'),dtype=float)
 a=np.asarray(img('AO'),dtype=float)[...,:1]/255
 d*=.85+.15*a
 Image.fromarray(np.clip(d,0,255).astype('uint8')).save(out/f'{name}_color.jpg',quality=91,subsampling=0)
 n=img('nor_gl');r=img('Rough');Image.merge('RGB',(*n.split()[:2],r.getchannel(0))).save(out/f'{name}_normal_rough.jpg',quality=91,subsampling=0)
