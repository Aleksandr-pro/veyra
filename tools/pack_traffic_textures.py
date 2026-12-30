"""Original CC BY vehicle texture atlas build. Run with path to source GLBs."""
from pathlib import Path
from PIL import Image
import sys,json,struct,io,numpy as np
root=Path(sys.argv[1]);out=Path(__file__).resolve().parent.parent/'assets/meridian/traffic'
X='de022ff489e34c768b193f60183fd7a9';S='edc994ad28ed438cb365c0e0389ac177'
def read(uid):
 b=(root/(uid+'.glb')).read_bytes();n,t=struct.unpack_from('<II',b,12);d=json.loads(b[20:20+n]);bin=b[20+n+8:];maps={}
 for m in d['materials']:
  t=m.get('pbrMetallicRoughness',{}).get('baseColorTexture',{}).get('index')
  if t is None:continue
  v=d['bufferViews'][d['images'][d['textures'][t]['source']]['bufferView']]
  off=v.get('byteOffset',0)
  maps[m['name']]=Image.open(io.BytesIO(bin[off:off+v['byteLength']])).convert('RGB')
 return maps
def pack(id,desc,maskfn,name):
 atlas=Image.new('RGB',(1024,1024),(24,25,27));mask=Image.new('L',(1024,1024),0);rects={}
 for mat,im,x,y,w,h,mm in desc:
  im=im.resize((w,h),Image.Resampling.LANCZOS)
  if mm is None:m=Image.new('L',(w,h),0)
  else:m=mm.resize((w,h),Image.Resampling.LANCZOS)
  atlas.paste(im,(x,y));mask.paste(m,(x,y))
  # Four edge pixels prevent trilinear filtering from pulling colours across tiles.
  for a in range(1,5):
   atlas.paste(im.crop((0,0,1,h)),(x-a,y));atlas.paste(im.crop((w-1,0,w,h)),(x+w+a-1,y))
   atlas.paste(im.crop((0,0,w,1)),(x,y-a));atlas.paste(im.crop((0,h-1,w,h)),(x,y+h+a-1))
   mask.paste(m.crop((0,0,1,h)),(x-a,y));mask.paste(m.crop((w-1,0,w,h)),(x+w+a-1,y))
   mask.paste(m.crop((0,0,w,1)),(x,y-a));mask.paste(m.crop((0,h-1,w,h)),(x,y+h+a-1))
  rects[mat]=[x,y,w,h]
 atlas.save(out/(name+'_color.jpg'),quality=94,subsampling=0)
 Image.merge('RGB',(mask,mask,mask)).save(out/(name+'_paint.jpg'),quality=95,subsampling=0)
 return rects
e=read(X);v=read(S)
rgb=np.asarray(e['car1'],dtype=float);r,g,b=np.moveaxis(rgb,-1,0)
# The grey-blue original body islands are isolated from dark trim, lamps and plates.
# The smooth small feathered edges preserve native seam/handle detail.
paint=np.clip((b-r-2)/8,0,1)*np.clip((g-44)/15,0,1)*np.clip((200-g)/15,0,1)*np.clip((r+18-g)/10,0,1)
# The body paint material is neutralized based on luminance, not flattened.
paint=Image.fromarray((paint*255).astype('uint8'))
# Use authored white diffuse atlas; red-paint UV regions in the coloured version identify paint.
red=np.asarray(v['Body'],dtype=float);r,g,b=np.moveaxis(red,-1,0)
suvmask=np.clip((r-np.maximum(g,b)-14)/38,0,1)*np.clip((r-35)/25,0,1)
suvmask=Image.fromarray((suvmask*255).astype('uint8'))
# Original detail map includes a plate; retain the artist's original texture.
m0=pack(X,[('car1',e['car1'],6,6,752,752,paint),('wheel',e['wheel'],766,6,250,250,None),('plate_de',e['plate_de'],766,266,250,250,None)],None,'exo90')
m1=pack(S,[('Texture',v['Texture'],6,6,1012,1012,suvmask)],None,'generic_suv')
m1['Body']=m1['Texture']
(out/'atlas.json').write_text(json.dumps({X:m0,S:m1},indent=2)+'\n')
