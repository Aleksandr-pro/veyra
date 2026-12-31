"""CC BY mk2design Generic SUV: full-resolution body with original UVs/normals.
blender -b --factory-startup -t 2 --python tools/convert_x6.py -- SUV.glb
"""
from pathlib import Path
import bpy,sys,struct,zlib,hashlib,json,math
from mathutils import Vector
src=Path(sys.argv[-1]);out=Path(__file__).resolve().parent.parent/'assets/garage/x6'
assert hashlib.sha256(src.read_bytes()).hexdigest()=='e5c40b808ef9b172b6e6c425a1421b223e395ec16ff08bcaf768f2020debfbb2'
bpy.ops.wm.read_factory_settings(use_empty=True);bpy.ops.import_scene.gltf(filepath=str(src.resolve()))
obs=[ob for ob in bpy.context.scene.objects if ob.type=='MESH']
def bounds(obj):
 p=[obj.matrix_world@v.co for v in obj.data.vertices];return [(min(v[i] for v in p),max(v[i] for v in p)) for i in range(3)]
front=next(o for o in obs if o.name.startswith('Wheel_FL'));rear=next(o for o in obs if o.name.startswith('Wheel_RL'))
fz=sum(bounds(front)[1])*.5;rz=sum(bounds(rear)[1])*.5
sz=2.972/(rz-fz);sx=2.019/2.091;sy=1.693/1.6552
offset=-1.44-fz*sz
def smooth(t):
 t=max(0.,min(1.,t));return t*t*(3.-2.*t)
def flare(q):
 # The traffic source's axle track was narrow (wheel polygons inside the
 # fenders). Form the Competition-style wheel shoulders to the specified
 # 1699/1688 mm track and 295/315 tyres, without altering its cabin or ends.
 x,y,z=q
 side=1 if x>=0 else -1
 arch=max(math.exp(-((z+1.44)/.68)**4),math.exp(-((z-1.532)/.68)**4))
 band=smooth((y-.19)/.17)*(1-smooth((y-.84)/.32))
 dx=.116*smooth((abs(x)-.58)/.31)*arch*band
 return side*min(1.015,abs(x)+dx)
def convert(p,n):
 q=Vector((-p.x*sx,p.z*sy,p.y*sz+offset));n=Vector((-n.x/sx,n.z/sy,n.y/sz)).normalized()
 # Transform normals by the inverse transpose of the local shape Jacobian.
 eps=.001
 j=[(flare(q+Vector(tuple(eps if i==k else 0 for i in range(3))))-flare(q-Vector(tuple(eps if i==k else 0 for i in range(3)))))/(2*eps) for k in range(3)]
 nx=n.x/max(.25,j[0]);n=Vector((nx,n.y-j[1]*nx,n.z-j[2]*nx)).normalized()
 q.x=flare(q);return q,n
verts=[];indices=[];cache={};seen=set()
for ob in obs:
 if ob.name.startswith(('Wheel','Shadow','Interior')):continue
 mesh=ob.data;mesh.calc_loop_triangles();uv=mesh.uv_layers.active;wm=ob.matrix_world;nm=wm.to_3x3().inverted_safe().transposed()
 for tri in mesh.loop_triangles:
  mat=mesh.materials[tri.material_index].name
  pts=[wm@mesh.vertices[i].co for i in tri.vertices]
  positions=[convert(p,Vector((0,0,1)))[0] for p in pts]
  if mat=='Glass':
   # Outer lamp covers are represented by optical clearcoat on the actual
   # textured lens polygons, not opaque window material.
   q=sum(positions,Vector())/3
   if abs(q.z)>1.72 and abs(q.x)>.28 and .35<q.y<1.1:continue
  rec=[]
  for j,li in enumerate(tri.loops):
   q,n=convert(pts[j],nm@mesh.corner_normals[li].vector)
   q=tuple(round(x*1000) for x in q);ns=tuple(max(-127,min(127,round(x*127))) for x in n)
   if mat=='Glass':c=(42,54,66,142)
   else:
    u,v=uv.data[li].uv
    U=round(((6.5+max(0.,min(1.,u))*1011)/1024)*4095)
    V=round(((6.5+(1-max(0.,min(1.,v)))*1011)/1024)*4095)
    c=(U>>4,V>>4,((U&15)<<4)|(V&15),153 if mat=='Body' else 155)
   rec.append(struct.pack('<3h3b4B',*q,*ns,*c))
  key=tuple(sorted(x[:6] for x in rec))
  if len(set(key))<3 or key in seen:continue
  seen.add(key)
  for x in rec:
   if x not in cache:cache[x]=len(verts);verts.append(x)
   indices.append(cache[x])
raw=struct.pack('<4sII',b'VTMX',len(verts),len(indices))+b''.join(verts)+struct.pack('<'+'H'*len(indices),*indices)
(out/'body.vymx.zlib').write_bytes(zlib.compress(raw,9))
print('Full exterior',len(indices)//3,'triangles',len(verts),'unique,',len(raw),'bytes; scales',sx,sy,sz,'offset',offset)
