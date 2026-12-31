"""Pack verified CC0 Poly Haven 1K coastal scans into existing GLES arrays.
Source filenames: <asset>_{diff,nor_gl,rough,disp,ao}_1k.jpg.
Usage: python3 tools/pack_coast_materials.py SOURCE_DIRECTORY
"""
from PIL import Image
from pathlib import Path
import hashlib,json,sys
src=Path(sys.argv[1]);out=Path(__file__).resolve().parents[1]/"assets/coast"
out.mkdir(exist_ok=True)
manifest=[]
for name,size_m,author in [("seaside_rock",2,"Dimitrios Savva"),("coast_sand_rocks_02",15,"Rob Tuytel")]:
    def load(part,mode,size):
        p=src/f"{name}_{part}_1k.jpg"
        return Image.open(p).convert(mode).resize((size,size),Image.Resampling.LANCZOS)
    color=load("diff","RGB",768)
    normal=load("nor_gl","RGB",768)
    rough=load("rough","L",768)
    Image.merge("RGB",(normal.getchannel("R"),normal.getchannel("G"),rough)).save(out/f"{name}_nrm.jpg",quality=96,subsampling=0)
    color.save(out/f"{name}_color.jpg",quality=94,subsampling=0)
    height=load("disp","L",512)
    ao=load("ao","L",512)
    Image.merge("RGB",(height,ao,load("rough","L",512))).save(out/f"{name}_relief.jpg",quality=95,subsampling=0)
    sources={}
    for part in ("diff","nor_gl","rough","disp","ao"):
        p=src/f"{name}_{part}_1k.jpg"
        sources[part]={"url":f"https://dl.polyhaven.org/file/ph-assets/Textures/jpg/1k/{name}/{p.name}","sha256":hashlib.sha256(p.read_bytes()).hexdigest()}
    manifest.append({"asset":name,"author":author,"license":"CC0 1.0","physical_repeat_metres":size_m,"sources":sources,"packed_resolution":768,"relief_resolution":512})
(out/"SOURCES.json").write_text(json.dumps(manifest,indent=2)+"\n")
