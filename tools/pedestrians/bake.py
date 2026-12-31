from pathlib import Path
import json,struct,zlib
import numpy as np
from scipy.spatial.transform import Rotation as R, Slerp
from PIL import Image
from scipy.ndimage import map_coordinates
import argparse
parser=argparse.ArgumentParser()
parser.add_argument('--models',type=Path,required=True)
parser.add_argument('--output',type=Path,default=Path('assets/pedestrians'))
args=parser.parse_args()
BASE=args.models
OUT=args.output
OUT.mkdir(exist_ok=True,parents=True)
MODELS=['f-young-caucasian','f-young-asian','f-middle-african','m-middle-asian','m-old-caucasian','m-young-african','m-young-caucasian']
CLIPS=[('walk',12),('idle',6),('talk',8)]
class GLB:
 def __init__(self,name):
  self.j=json.loads((BASE/(name+'.glb.json')).read_text())
  self.bin=(BASE/(name+'.glb.bin')).read_bytes()
  self.nodes=self.j['nodes']; self.parent=[-1]*len(self.nodes)
  for i,node in enumerate(self.nodes):
   for c in node.get('children',[]):self.parent[c]=i
  self.t=np.array([n.get('translation',[0,0,0]) for n in self.nodes],dtype=float)
  self.q=R.from_quat([n.get('rotation',[0,0,0,1]) for n in self.nodes])
  self.names={n['name'].lower():i for i,n in enumerate(self.nodes)}
 def acc(self,i):
  a=self.j['accessors'][i];v=self.j['bufferViews'][a['bufferView']]
  typ={5120:'i1',5121:'u1',5122:'<i2',5123:'<u2',5125:'<u4',5126:'<f4'}[a['componentType']]
  n={'SCALAR':1,'VEC2':2,'VEC3':3,'VEC4':4,'MAT4':16}[a['type']]
  stride=v.get('byteStride',np.dtype(typ).itemsize*n)
  d=np.ndarray((a['count'],n),dtype=typ,buffer=self.bin,offset=v.get('byteOffset',0)+a.get('byteOffset',0),strides=(stride,np.dtype(typ).itemsize)).copy()
  if a.get('normalized'):
   maxv=np.iinfo(d.dtype).max; d=np.clip(d.astype(float)/maxv,-1,1)
  return d
 def globals(self,t,q):
  positions=np.zeros_like(t);rots=[None]*len(t)
  def visit(i):
   if rots[i] is not None:return
   p=self.parent[i]
   if p<0: positions[i]=t[i];rots[i]=q[i]
   else:
    visit(p);positions[i]=positions[p]+rots[p].apply(t[i]);rots[i]=rots[p]*q[i]
  for i in range(len(t)):visit(i)
  return positions,R.from_quat([r.as_quat() for r in rots])
def align(a,b):
 a=a/np.linalg.norm(a);b=b/np.linalg.norm(b);d=np.clip(np.dot(a,b),-1,1);v=np.cross(a,b)
 if d<-0.999999:
  axis=np.cross(a,np.array([1.,0,0]) if abs(a[0])<.9 else np.array([0.,1,0]));return R.from_rotvec(axis/np.linalg.norm(axis)*np.pi)
 return R.from_quat(np.r_[v,1+d])
src=GLB('anims'); src_rest_pos,src_rest_rot=src.globals(src.t,src.q)
def srcframes(name,n):
 anim=next(a for a in src.j['animations'] if a['name']==name)
 channels=[];duration=0
 for ch in anim['channels']:
  s=anim['samplers'][ch['sampler']];tt=src.acc(s['input']).ravel();vv=src.acc(s['output'])
  duration=max(duration,float(tt[-1])); channels.append((ch['target']['node'],ch['target']['path'],tt,vv))
 out=[]
 for t0 in np.linspace(0,duration,n,endpoint=False):
  t=src.t.copy();q=src.q.as_quat().copy()
  for i,path,tt,vv in channels:
   t_now=np.clip(t0,tt[0],tt[-1])
   if path=='rotation':
    q[i]=Slerp(tt,R.from_quat(vv))(t_now).as_quat() if len(tt)>1 else vv[0]
   elif path=='translation':
    t[i]=[np.interp(t_now,tt,vv[:,k]) for k in range(3)]
  out.append(src.globals(t,R.from_quat(q)))
 return duration,out
animdata={name:srcframes(name,n) for name,n in CLIPS}
for name in MODELS:
 g=GLB(name); p=g.j['meshes'][2]['primitives'][0]; a=p['attributes']
 pos=g.acc(a['POSITION']); norm=g.acc(a['NORMAL']); uv=g.acc(a['TEXCOORD_0']); weights=g.acc(a['WEIGHTS_0']); joint=g.acc(a['JOINTS_0']).astype(int)
 weights=weights/np.maximum(weights.sum(axis=1,keepdims=True),1e-8)
 idx=g.acc(p['indices']).ravel().astype(np.uint16)
 img=np.array(Image.open(BASE/(name+'.webp')).convert('RGB'),dtype=float)
 # Bilinear sampling of real CC0 color atlas, including skin, clothes, hair.
 x=np.clip(uv[:,0],0,1)*(img.shape[1]-1);y=np.clip(uv[:,1],0,1)*(img.shape[0]-1)
 color=np.stack([map_coordinates(img[:,:,k],[y,x],order=1,mode='nearest') for k in range(3)],axis=1).round().astype('u1')
 skin=g.j['skins'][0]; joints=skin['joints']; rest_head=np.array([g.nodes[i]['extras']['head'] for i in joints]); rest_tail=np.array([g.nodes[i]['extras']['tail'] for i in joints])
 parents=[joints.index(g.parent[i]) if g.parent[i] in joints else -1 for i in joints]
 source=[src.names.get(g.nodes[i]['name'].lower(),-1) for i in joints]
 corr=[]
 for i,si in enumerate(source):
  if si<0: corr.append(R.identity());continue
  dn=rest_tail[i]-rest_head[i]
  tag=g.nodes[joints[i]]['name'].lower()
  limb=tag.startswith(('clavicle','upperarm','lowerarm','hand','thumb','index','middle','ring','pinky','thigh','calf','foot','ball'))
  q=align(dn,src_rest_rot[si].apply([0,1,0])) if limb and np.linalg.norm(dn)>1e-5 else R.identity()
  corr.append(src_rest_rot[si].inv()*q)
 pelvis=next(k for k,ni in enumerate(joints) if g.nodes[ni]['name']=='pelvis');sp=source[pelvis]
 head_scale=rest_head[pelvis,1]/max(.1,src_rest_pos[sp,1])
 # use the actual inverse bind matrices; vertices are world-space rest.
 inv=g.acc(skin['inverseBindMatrices']).reshape(-1,4,4).transpose(0,2,1)
 print(name,len(pos),len(idx)//3,'height',pos[:,1].max(),'colors',color.min(),color.max(),flush=True)
 # geometry common to all clips, quantized positions and normals per pose
 base=struct.pack('<4sHH',b'PED1',len(pos),len(idx))+color.tobytes()+idx.astype('<u2').tobytes()
 (OUT/(name+'.topo.z')).write_bytes(zlib.compress(base,9))
 for clip,count in CLIPS:
  dur,frames=animdata[clip]; data=bytearray(struct.pack('<4sHHf',b'PCL1',len(pos),count,dur))
  for sp0,sr in frames:
   world_rot=[]
   for k,si in enumerate(source):
    if si<0: world_rot.append(world_rot[parents[k]] if parents[k]>=0 else R.identity())
    else: world_rot.append(sr[si]*corr[k])
   wp=np.zeros_like(rest_head)
   hip=(sp0[sp]-src_rest_pos[sp])*head_scale
   hip[0]*=.55;hip[2]*=.55
   for k,parent in enumerate(parents):
    wp[k]=rest_head[k] if parent<0 else wp[parent]+world_rot[parent].apply(rest_head[k]-rest_head[parent])
    if k==pelvis:wp[k]+=hip
   # For idle and talk, retain the library arm/torso gesture but bring
   # the wide authored stance into ordinary sidewalk width using a
   # two-bone solve with invariant segment lengths.
   if clip!='walk':
    names={g.nodes[ni]['name']:k for k,ni in enumerate(joints)}
    for side in ['l','r']:
     th,ca,ft,ba=[names[key+'_'+side] for key in ['thigh','calf','foot','ball']]
     H,K,F=wp[th].copy(),wp[ca].copy(),wp[ft].copy()
     a0=np.linalg.norm(K-H);b0=np.linalg.norm(F-K)
     target=F.copy();target[0]=wp[pelvis,0]+np.sign(F[0]-wp[pelvis,0])*.15
     vec=target-H;d=np.clip(np.linalg.norm(vec),abs(a0-b0)+1e-5,a0+b0-1e-5);u=vec/np.linalg.norm(vec)
     target=H+u*d;along=(a0*a0+d*d-b0*b0)/(2*d)
     pole=K-H-u*np.dot(K-H,u)
     if np.linalg.norm(pole)<1e-6:
      pole=np.array([0.,0,1.])-u*u[2]
     pole/=np.linalg.norm(pole)
     knee=H+u*along+pole*np.sqrt(max(0.,a0*a0-along*along))
     world_rot[th]=align(K-H,knee-H)*world_rot[th]
     world_rot[ca]=align(F-K,target-knee)*world_rot[ca]
    for k,parent in enumerate(parents):
     wp[k]=rest_head[k] if parent<0 else wp[parent]+world_rot[parent].apply(rest_head[k]-rest_head[parent])
     if k==pelvis:wp[k]+=hip
   trs=np.tile(np.eye(4),(len(joints),1,1));trs[:,:3,:3]=R.from_quat([q.as_quat() for q in world_rot]).as_matrix();trs[:,:3,3]=wp
   tr=trs@inv
   pp=np.concatenate([pos,np.ones((len(pos),1))],axis=1)
   v=(np.einsum('nvij,nj->nvi',tr[joint],pp)*weights[:,:,None]).sum(axis=1)[:,:3]
   n=(np.einsum('nvij,nj->nvi',tr[joint,:,:][:,:,:3,:3],norm)*weights[:,:,None]).sum(axis=1)
   n=n/np.maximum(np.linalg.norm(n,axis=1,keepdims=True),1e-8)
   # Both model and library face +Z; VEYRA forward is -Z. Anchor the lowest shoe.
   v[:,1]-=v[:,1].min(); v[:,[0,2]]*=-1; n[:,[0,2]]*=-1
   assert np.isfinite(v).all() and v[:,1].max()<2.4 and abs(v[:,[0,2]]).max()<1.1,(name,clip,v.min(0),v.max(0))
   data.extend(np.round(v*1000).astype('<i2').tobytes());data.extend(np.round(n*127).clip(-127,127).astype('i1').tobytes())
  (OUT/(name+'.'+clip+'.z')).write_bytes(zlib.compress(data,9))
print('done')
