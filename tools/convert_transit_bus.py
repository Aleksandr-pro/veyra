"""Convert the original CC BY 4.0 KurtisMedia Transit Bus | Two Service Doors.
Download ONLY from the original Sketchfab model or official Objaverse source.
Run Blender 4.3: blender -b --factory-startup -t 4 --python tools/convert_transit_bus.py -- source.glb
Source geometry/normal detail, real pivot groups, separate glazed/solid passes.
"""
import bpy,sys,json,struct,zlib,hashlib,math,collections
from pathlib import Path
from mathutils import Vector
src=Path(sys.argv[sys.argv.index('--')+1]);out=Path(__file__).resolve().parent.parent/'assets/meridian/transit'
bpy.ops.wm.read_factory_settings(use_empty=True);bpy.ops.import_scene.gltf(filepath=str(src.resolve()))
def anc(o):
 a=[o.name]
 while o.parent:o=o.parent;a.append(o.name)
 return a
def bounds(o):
 p=[o.matrix_world@Vector(v)for v in o.bound_box];return ([min(v[i]for v in p)for i in range(3)],[max(v[i]for v in p)for i in range(3)])
# Source rig text, viewport controllers and instancer guide objects, not bus parts.
skip=['Details_535','BUS Details CP_499','Shapekey:','BUS SK Lever_547','Path Align Lever Surround_536','Suspension Surround_537']
doors=['Pivot 1_35','Pivot 2_24','Pivot 1.001_76','Pivot 2.001_66']
obs=[]
for ob in bpy.context.scene.objects:
 if ob.type!='MESH':continue
 names=anc(ob);lo,hi=bounds(ob)
 if any(any(k in s for k in skip)for s in names)or ob.name in ('Object_495','Object_693'):continue
 if max(abs(lo[0]),abs(hi[0]))>1.75 or lo[1]<-6.35 or hi[1]>6.1 or lo[2]<-.2 or hi[2]>3.15:continue
 ob.data.calc_loop_triangles();n=len(ob.data.loop_triangles)
 if n<1:continue
 mt=ob.data.materials[0].name if ob.data.materials else 'material_0'
 id=next((i+1 for i,d in enumerate(doors)if d in names),0)
 wheel=any(s.startswith('BUS Tyre ')for s in names)
 sign='Passenger_Signs'==mt
 # The paper-thin source display grill is just a layer over the real panel
 # and intentionally does not occlude the modern digital route text.
 if mt=='Sign_Grill':continue
 obs.append(dict(ob=ob,n=n,mt=mt,door=id,wheel=wheel,sign=sign,names=names,lo=lo,hi=hi))
shell=[a for a in obs if a['mt']=='Exterior_Main']
xlo=min(a['lo'][0]for a in shell);xhi=max(a['hi'][0]for a in shell)
ylo=min(a['lo'][1]for a in shell);yhi=max(a['hi'][1]for a in shell)
floor=min(a['lo'][2]for a in obs if a['wheel']and a['mt']=='Rubber')
origin=((xlo+xhi)*.5,(ylo+yhi)*.5,floor)
sx=2.55/(xhi-xlo);sy=1.;sz=11.76/(yhi-ylo)
def game(p,n=None):
 q=((p.x-origin[0])*sx,(p.z-origin[2])*sy,-(p.y-origin[1])*sz)
 return q if n is None else(q,Vector((n.x/sx,n.z/sy,-n.y/sz)).normalized())
hinges=[game(bpy.data.objects[d].matrix_world.translation)for d in doors]
wheel=[]
for name in ['suspension f.r_101','suspension b.r_117']:
 p=game(bpy.data.objects[name].matrix_world.translation);wheel.append((p[2],p[1]))
w=[wheel[0][0],wheel[0][1],wheel[1][0],wheel[1][1],(wheel[0][1]+wheel[1][1])*.5]
(out/'wheel_data.rs').write_text('['+','.join(f'{v:.6f}'for v in w)+']\n')
# Native city material classes. Source-generated empty/default white PBR
# colours are made plausible for transit fixtures; no body/door shape generated.
def rgb_hex(v):return tuple(int(v[i:i+2],16)for i in (0,2,4))
def color(mt,entry):
 mat=bpy.data.materials.get(mt)
 base=mat.node_tree.nodes.get('Principled BSDF').inputs['Base Color'].default_value if mat and mat.use_nodes and mat.node_tree.nodes.get('Principled BSDF') else (0.5,0.5,0.5,1.)
 c=tuple(round(255*min(1.,max(0.,v))**(1/2.2))for v in base[:3]);code=229
 if entry['wheel']:
  code=235 if mt=='Rubber' else 236;c=rgb_hex('262a2c' if code==235 else 'b4b9be')
 elif mt=='Windows':code=219;c=rgb_hex('38525f')
 elif mt=='Exterior_Main':code=225;c=rgb_hex('e3e8e7')
 elif mt=='Passenger_Signs':code=228;c=(0,0,0)
 elif mt in ('Underpanel','Rubber','Window_Frames','Black_Hardware','Brush','Door_Parts','Vent','Driver_Casing','Drivers_Carpet','Light_Casing_Frames','Light_Casing_Frames.001'):
  code=226;c=rgb_hex('20272c' if mt not in ('Vent','Underpanel') else '161c20')
 elif mt in ('Wheel_Rims','Metal_Grips','Hinge','Exterior_Light_Casing','Light_Films'):
  code=227;c=rgb_hex('a5afb2')
 elif mt in ('Passenger_Poles','Rails'):
  code=227;c=rgb_hex('d0af45')
 elif mt in ('Chair','Seat_Base','Chair_Mounts'):
  code=229;c=rgb_hex({'Chair':'435866','Seat_Base':'242d34','Chair_Mounts':'727b7d'}[mt])
 elif mt in ('Interior_Floor','Wall_Panel','Drivers_Wall_Panel','Roof_Panel'):
  code=229;c=rgb_hex({'Interior_Floor':'495258','Wall_Panel':'a8b3b5','Drivers_Wall_Panel':'667378','Roof_Panel':'c4c9c8'}[mt])
 elif 'Red_Light' in mt or 'Break_Light' in mt or 'Fog_Light_Rear' in mt:code=231;c=rgb_hex('d12722')
 elif 'Orange_Light' in mt or 'Indicator' in mt:code=232;c=rgb_hex('f1a124')
 elif 'White_Light' in mt or 'Bulb_High' in mt or 'Bulb_Side' in mt or 'Bulb_Reverse' in mt:code=230;c=rgb_hex('dce7ed')
 elif 'Passenger_Lights' in mt or 'Cabin_Lights' in mt or 'Door_Lights' in mt:code=233;c=rgb_hex('eff1e0')
 elif mt=='MIrrors':code=234;c=rgb_hex('a0aeb5')
 elif mt=='Registration_Plates':code=229;c=rgb_hex('c6cfc9')
 return (*c,code)
def target(a,lod):
 n=a['n'];mt=a['mt'];names=a['names']
 if a['sign'] or mt=='Windows':return n
 # Window-frame meshes have actual holes. Generic collapse can bridge
 # those holes with long black triangles; keep the artist topology.
 if mt=='Window_Frames':
  if lod<2 and a['ob'].name in ('Object_250','Object_439'):return 0 # interior-only backing
  if lod==0 and not a['door'] and a['ob'].name not in ('Object_533','Object_381','Object_221','Object_258','Object_183'):return 0
  return n
 if mt=='Exterior_Main' and (lod==2 or a['ob'].name in ('mesh_262','Object_262')):return n
 if lod==2 and mt in ('Exterior_Light_Casing','White_Light_Glass','Red_Light_Glass','Orange_Light_Glass','White_Light_Glass.001','Red_Light_Glass.001','Orange_Light_Glass.001'):
  # Lens/optic geometry is source detail. The rig itself is excluded.
  return min(n,max(180,min(3000,int(n*.45))))
 external=mt in ('Exterior_Main','Underpanel','Window_Frames','Rubber','Black_Hardware','Vent','Registration_Plates','Exterior_Light_Casing','Light_Films','Light_Casing_Frames','Light_Casing_Frames.001','White_Light_Glass','Red_Light_Glass','Orange_Light_Glass','White_Light_Glass.001','Red_Light_Glass.001','Orange_Light_Glass.001','MIrrors') or ('Bulb_' in mt and 'Cabin' not in mt and 'Passenger' not in mt and 'Door' not in mt)
 if lod==0 and not (external or a['wheel'] or a['door']):return 0
 if a['wheel']:
  # Wheel tread, rim holes and lug nuts retain actual artist topology near.
  maxn=([92,310,1700] if mt=='Rubber' else [36,115,510] if 'Rim' in ''.join(names)else[12,35,110])[lod]
 elif mt=='Exterior_Main':maxn=max([12,28,100][lod],int(n*[.030,.10,.43][lod]))
 elif a['door']:maxn=[34,120,440][lod]
 elif mt=='Chair':maxn=[0,24,130][lod]
 elif mt in ['Seat_Base','Chair_Mounts']:maxn=[0,12,36][lod]
 elif mt in ['Passenger_Poles','Rails']:maxn=[0,35,140][lod]
 elif mt in ['Wall_Panel','Roof_Panel','Interior_Floor','Drivers_Wall_Panel']:maxn=[0,75,270][lod]
 elif mt in ['Exterior_Light_Casing','White_Light_Glass','Red_Light_Glass','Orange_Light_Glass','Vent','MIrrors']:maxn=[22,75,390][lod]
 else:maxn=[8,16,85][lod]
 if lod==0 and n<18 and not a['door'] and mt not in ('Exterior_Main','Window_Frames','Registration_Plates','White_Light_Glass','Red_Light_Glass','Orange_Light_Glass'):return 0
 return min(n,maxn)
def sign_uv(uv,group):
 x,y,z=uv; axis,lo,hi=group
 h=(y-lo[1])/max(.00001,hi[1]-lo[1])
 if axis==0: u=(z-lo[2])/max(.00001,hi[2]-lo[2]) # side
 else:
  u=(x-lo[0])/max(.00001,hi[0]-lo[0])
  if axis==1:u=1-u
 u=max(0.,min(1.,u));v=max(0.,min(1.,1-h));U=round(u*4095);V=round(v*4095)
 return U>>4,V>>4,((U&15)<<4)|(V&15),228
def sign_axis(p):
 return 1 if p[2]>4.2 else 2 if p[2]<-4.2 else 0
manifest={'author':'KurtisMedia','title':'Transit Bus | Two Service Doors (variant)','uid':'80ccd0ba61af4c0cbc862db81b85a3e1','license':'CC BY 4.0','source_sha256':hashlib.sha256(src.read_bytes()).hexdigest(),'source_triangles':1919469,'render_objects':len(obs),'origin':origin,'scale':[sx,sy,sz],'wheel':w,'hinges':hinges,'triangles':[],'sign_faces':[]}
for a in obs:
 if a['sign'] or a['mt'] in ('Windows','Window_Frames','Exterior_Main'):continue
 mod=a['ob'].modifiers.new('Collapse exact split glTF vertices','WELD')
 mod.merge_threshold=.00007
for lod in range(3):
 mods=[];entries=[]
 for a in obs:
  lim=target(a,lod)
  if lim==0:continue
  ob=a['ob'];mod=None
  if a['n']>lim and lim>=4:
   if a['mt']=='Exterior_Main' and lod<2:
    weld=ob.modifiers.new('Distant panel split vertex weld','WELD');weld.merge_threshold=.00007;mods.append((ob,weld))
   mod=ob.modifiers.new('Native mobile LOD','DECIMATE');mod.ratio=max(.0001,lim/a['n']);mod.use_collapse_triangulate=True;mods.append((ob,mod))
  entries.append(a)
 # Only one evaluated dependency-graph rebuild for all 400 objects per LOD.
 bpy.context.view_layer.update();dg=bpy.context.evaluated_depsgraph_get()
 solid=[];glass=[]
 for a in entries:
  ob=a['ob'];ev=ob.evaluated_get(dg);mesh=ev.to_mesh(preserve_all_data_layers=True,depsgraph=dg);mesh.calc_loop_triangles();wm=ob.matrix_world;nm=wm.to_3x3().inverted_safe().transposed()
  pp=[wm@v.co for v in mesh.vertices]; mt=a['mt'];cc=color(mt,a);isglass=cc[3]==219
  # Source sign has three actual quad surfaces. UV coordinates are computed
  # per face from the actual position and never from generated geometry.
  sign_groups={}
  if a['sign']:
   groups=collections.defaultdict(list)
   for t in mesh.loop_triangles:
    p=[game(pp[i])for i in t.vertices];g=sign_axis([sum(v[i]for v in p)/3 for i in range(3)]);groups[g].extend(p)
   for g,p in groups.items():
    lo=[min(v[i]for v in p)for i in range(3)];hi=[max(v[i]for v in p)for i in range(3)];sign_groups[g]=(g,lo,hi)
   if lod==2:manifest['sign_faces']=[v for v in sign_groups.values()]
  seen=set()
  for t in mesh.loop_triangles:
   pns=[game(pp[vi],nm@mesh.corner_normals[li].vector)for vi,li in zip(t.vertices,t.loops)]
   centroid=[sum(v[0][i] for v in pns)/3 for i in range(3)]
   if isglass:
    # Exclude inner/bottom/edge faces of thick source windows. One outward
    # glass skin per window: no doubled alpha and actual interior behind it.
    n=Vector([sum(v[1][i] for v in pns)/3 for i in range(3)])
    outward=Vector((1. if centroid[0]>0 else -1.,0.,0.)) if abs(n.x)>abs(n.z) else Vector((0.,0.,1. if centroid[2]>0 else -1.))
    if n.dot(outward)<.35:continue
   rec=[];pairs=[]
   # Collapse can produce occasional spikes beyond the original artist
   # object bounds. Bound those vertices to the exact author envelope.
   p0=game(Vector(a['lo']));p1=game(Vector(a['hi']))
   lo=[min(p0[i],p1[i])for i in range(3)];hi=[max(p0[i],p1[i])for i in range(3)]
   for p,n in pns:
    p=tuple(max(lo[i]-.001,min(hi[i]+.001,p[i]))for i in range(3))
    q=(round(p[0]*1000),max(0,round(p[1]*1000)),round(p[2]*1000));pairs.append(q)
    sn=tuple(max(-127,min(127,round(v*127)))for v in n)
    if sn==(0,0,0):sn=(0,127,0)
    col=sign_uv(p,sign_groups[sign_axis(centroid)]) if a['sign'] else cc
    rec.append(struct.pack('<3h4b4B',*q,*sn,a['door'],*col))
   key=tuple(sorted(pairs))
   if len(set(pairs))<3 or key in seen:continue
   seen.add(key);(glass if isglass else solid).extend(rec)
  ev.to_mesh_clear()
 for ob,mod in reversed(mods):ob.modifiers.remove(mod)
 for suffix,records in [('solid',solid),('glass',glass)]:
  verts=[];inds=[];index={}
  for r in records:
   if r not in index:index[r]=len(verts);verts.append(r)
   inds.append(index[r])
  raw=b'VBUS'+struct.pack('<II',len(verts),len(inds))+b''.join(verts)+struct.pack('<'+'I'*len(inds),*inds)
  (out/f'kurtis_lod{lod}_{suffix}.vymx.zlib').write_bytes(zlib.compress(raw,9))
  print('LOD',lod,suffix,len(verts),len(inds)//3,flush=True)
 manifest['triangles'].append({'solid':len(solid)//3,'glass':len(glass)//3})
 print('finished LOD',lod,flush=True)
(out/'source.json').write_text(json.dumps(manifest,indent=2)+'\n')
print('manifest',manifest,flush=True)
