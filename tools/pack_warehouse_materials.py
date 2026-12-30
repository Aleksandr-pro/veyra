"""Pack original CC0 1K photo scans into mobile PBR layers + RGB relief.
Usage: python tools/pack_warehouse_materials.py ../warehouse-assets
"""
from PIL import Image
import numpy as np
from pathlib import Path
import sys
root=Path(sys.argv[1]);out=Path(__file__).resolve().parent.parent/'assets/meridian'
relief=[]
for source,name in [('corrugated_iron_04','warehouse_siding'),('rusty_metal_shutter','warehouse_shutter'),('concrete_wall_008','warehouse_concrete')]:
    def img(k):return Image.open(root/f'{source}_{k}.jpg').convert('RGB').resize((640,640),Image.Resampling.LANCZOS)
    c=np.asarray(img('Diffuse'),dtype=float)
    a=np.asarray(img('AO'),dtype=float)[...,:1]/255
    c*=.88+.12*a
    Image.fromarray(np.clip(c,0,255).astype('uint8')).save(out/f'{name}_color.jpg',quality=93,subsampling=0)
    n=img('nor_gl');r=img('Rough')
    Image.merge('RGB',(*n.split()[:2],r.getchannel(0))).save(out/f'{name}_normal_rough.jpg',quality=93,subsampling=0)
    relief.append(img('Displacement').getchannel(0))
Image.merge('RGB',relief).save(out/'warehouse_relief.jpg',quality=94,subsampling=0)
