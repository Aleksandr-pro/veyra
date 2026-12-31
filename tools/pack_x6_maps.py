"""Extract mk2design's original normal and rough/metal maps from verified GLB.
Atlas placement matches the existing CC BY traffic diffuse and paint masks.
"""
from pathlib import Path
import sys,io,struct,json,hashlib
from PIL import Image
b=Path(sys.argv[1]).read_bytes()
assert hashlib.sha256(b).hexdigest()=='e5c40b808ef9b172b6e6c425a1421b223e395ec16ff08bcaf768f2020debfbb2'
n=struct.unpack_from('<I',b,12)[0];d=json.loads(b[20:20+n]);bin=b[20+n+8:]
out=Path(__file__).resolve().parent.parent/'assets/garage/x6'
for index,name,fill in [(2,'normal',(128,128,255)),(1,'material',(255,145,0))]:
 v=d['bufferViews'][d['images'][index]['bufferView']];off=v.get('byteOffset',0)
 im=Image.open(io.BytesIO(bin[off:off+v['byteLength']])).convert('RGB').resize((1012,1012),Image.Resampling.LANCZOS)
 atlas=Image.new('RGB',(1024,1024),fill);atlas.paste(im,(6,6))
 for a in range(1,5):
  atlas.paste(im.crop((0,0,1,1012)),(6-a,6));atlas.paste(im.crop((1011,0,1012,1012)),(1017+a,6))
  atlas.paste(im.crop((0,0,1012,1)),(6,6-a));atlas.paste(im.crop((0,1011,1012,1012)),(6,1017+a))
 atlas.save(out/(name+'.jpg'),quality=98,subsampling=0)
