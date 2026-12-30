"""Integrate original CC BY EXO90, Generic USA/EU Station wagon, Generic SUV.
Run Blender 4.3+: blender -b --factory-startup -t 4 --python tools/convert_traffic_models.py -- /path/to/GLBs
Baked material id, 12-bit UV, mm position and signed normal; zlib bounded runtime decode.
"""
import bpy,sys,json,struct,zlib,math,hashlib
from pathlib import Path
from mathutils import Vector
ROOT=Path(sys.argv[sys.argv.index('--')+1]);OUT=Path(__file__).resolve().parent.parent/'assets/meridian/traffic'
atlas=json.loads((OUT/'atlas.json').read_text())
MODELS=[
 ('exo90','de022ff489e34c768b193f60183fd7a9','mipa111','EXO90',1,1.90),
 ('wagon','c14f271c9d414b8e8d25e7cec3bb44f5','Anserkon','Generic USA/EU Station wagon',1,1.86),
 ('generic_suv','edc994ad28ed438cb365c0e0389ac177','mk2design','Lowpoly Generic SUV',-1,1.92),
]
def color(mat,rgb):return (*rgb,mat)
def uvcolor(uv,rect,code):
 x,y,w,h=rect
 u=max(0.,min(1.,float(uv.x)));v=max(0.,min(1.,float(uv.y)))
 # Blender's UV bottom origin is flipped to the top-down JPEG source.
 u=(x+0.5+u*(w-1.))/1024;v=(y+0.5+(1-v)*(h-1.))/1024
 U=round(u*4095);V=round(v*4095)
 return (U>>4,V>>4,((U&15)<<4)|(V&15),code)
def bounds(ob):
 pts=[ob.matrix_world@Vector(x) for x in ob.bound_box]
 return [min(p[i] for p in pts) for i in range(3)],[max(p[i] for p in pts) for i in range(3)]
def info(ob,model):
 ob.data.calc_loop_triangles();lo,hi=bounds(ob);mt=ob.data.materials[0].name if ob.data.materials else ''
 if model=='exo90':
  wheel=mt=='wheel';drop=False
 elif model=='generic_suv':
  wheel=ob.name.startswith('Wheel');drop=mt=='Shadow' or mt=='Interior'
 else:
  wheel=lo[2]<.25 and hi[2]<.73 and lo[1]<-1.25 and hi[1]>1.25
  drop=not wheel and lo[2]<.65 and max(abs(lo[0]),abs(hi[0]))<.80 and max(abs(lo[1]),abs(hi[1]))<1.4
 return {'lo':lo,'hi':hi,'mt':mt,'wheel':wheel,'drop':drop,'count':len(ob.data.loop_triangles)}
def target(ob,a,name,lod):
 n=a['count'];mt=a['mt'];wheel=a['wheel']
 if lod==2:
  if name=='wagon' and wheel:return min(n,1300 if mt=='.006' else 640)
  if name=='wagon' and n>450:return min(n,max(360,int(n*.68)))
  if name=='generic_suv' and mt=='Body':return min(n,2900)
  return n
 if lod==1:
  if wheel:return max(36,min(n,180 if name=='wagon' else 90))
  if 'Glass' in mt or mt=='window':return min(n,130)
  if name=='exo90':return min(n,max(42, int(n*.33)))
  if name=='generic_suv':return min(n,max(40,int(n*.30)))
  return min(n,max(18,int(n*.22)))
 if wheel:return max(20,min(n,48 if name=='wagon' else 22))
 if 'Glass' in mt or mt=='window':return min(n,36)
 return min(n,max(8,int(n*(.027 if name=='wagon' else .041))))
def triangles(model,uid,ob,a,lod,origin,scale,forward):
 if a['drop']:return []
 # Keep main exterior and wheel silhouette even at lowest tier; remove tiny
 # interior and trim meshes whose screen size is below one pixel.
 if lod==0 and not a['wheel'] and a['count']<35 and a['mt'] not in ['.003','plate_de']:return []
 limit=target(ob,a,model,lod);n=a['count']
 mod=None
 if n>limit:
  mod=ob.modifiers.new('Mobile LOD','DECIMATE');mod.ratio=max(0.015,limit/n);mod.use_collapse_triangulate=True
 bpy.context.view_layer.update();deps=bpy.context.evaluated_depsgraph_get();ev=ob.evaluated_get(deps)
 mesh=ev.to_mesh(preserve_all_data_layers=True,depsgraph=deps);mesh.calc_loop_triangles()
 wm=ob.matrix_world;nm=wm.to_3x3().inverted_safe().transposed()
 p=[wm@v.co for v in mesh.vertices];uvlayer=mesh.uv_layers.active
 sx,sy,sz=scale
 def game(p,n):
  return (-forward*(p.x-origin[0])*sx,(p.z-origin[2])*sy,forward*(p.y-origin[1])*sz),Vector((-forward*n.x/sx,n.z/sy,forward*n.y/sz)).normalized()
 result=[];seen=set()
 for tri in mesh.loop_triangles:
  pp=[p[i] for i in tri.vertices]
  mt=mesh.materials[tri.material_index].name if mesh.materials else a['mt']
  rect=atlas.get(uid,{}).get(mt);iswheel=a['wheel']
  c=None
  if model=='exo90':
   if mt=='window':c=color(142,(42,57,71))
   elif mt=='wheel':code=154
   elif mt=='car1':code=153
   elif mt=='plate_de':code=155
   else:c=color(143,(40,44,45))
  elif model=='generic_suv':
   if mt=='Glass':
    # The source has translucent outer lamp covers over the original
    # textured optics. The traffic shader uses opaque cabin glazing;
    # omit only the cover faces over head/tail lenses, preserving all windows.
    q=[game(v,Vector((0,0,1)))[0] for v in pp]
    cx,cy,cz=[sum(v[i] for v in q)/3 for i in range(3)]
    if abs(cz)>1.57 and abs(cx)>.28 and .33<cy<1.08:continue
    c=color(142,(42,54,66))
   elif mt=='Body':code=153
   elif mt=='Texture':code=154 if iswheel else 155
   else:c=color(143,(38,39,42))
  else:
   mid=sum(v.z for v in pp)/3;long=sum(v.y for v in pp)/3;lat=abs(sum(v.x for v in pp)/3)
   if iswheel:
    c=color(145,(32,34,35)) if mt=='.006' else color(146,(132,140,147)) if mt=='.002' else color(147,(83,85,87))
   elif mt in ['.001','.006','.007','material'] and long>1.77 and lat>0.44 and .62<mid<.86:
    # Original source lens surfaces were black glass; restore a clear
    # multi-reflector light response on the actual model polygons.
    c=color(156,(132,153,170))
   elif mt=='.002':c=color(141,(142,148,155))
   elif mt=='.003':c=color(149,(182,26,22))
   elif mt in ['.004','.006'] and mid>.96:c=color(142,(55,68,77))
   elif mt=='material' and long>1.75 and mid>.56:c=color(148,(178,193,207))
   elif mt=='Material':c=color(144,(175,179,182))
   elif mt=='material':c=color(144,(100,110,116))
   elif mt=='material_0':c=color(143,(46,47,48))
   else:c=color(143,(37,40,43))
  if c is None and (rect is None or uvlayer is None):c=color(143,(55,57,60))
  rec=[];points=[]
  for j,li in enumerate(tri.loops):
   q,n=game(pp[j],nm@mesh.corner_normals[li].vector)
   qc=tuple(round(x*1000) for x in q);points.append(qc)
   sn=tuple(max(-127,min(127,round(x*127))) for x in n)
   if sn==(0,0,0):sn=(0,127,0)
   cc=c if c is not None else uvcolor(uvlayer.data[li].uv,rect,code)
   rec.append(struct.pack('<3h3b4B',*qc,*sn,*cc))
  key=tuple(sorted(points))
  if len(set(points))<3 or key in seen:continue
  a0=Vector(points[1])-Vector(points[0]);a1=Vector(points[2])-Vector(points[0])
  if a0.cross(a1).length_squared<1e-4:continue
  seen.add(key);result.extend(rec)
 ev.to_mesh_clear()
 if mod:ob.modifiers.remove(mod)
 return result
manifest=[]
for model,uid,author,title,forward,w in MODELS:
 bpy.ops.wm.read_factory_settings(use_empty=True)
 src=ROOT/(uid+'.glb');bpy.ops.import_scene.gltf(filepath=str(src.resolve()))
 obs=[ob for ob in bpy.context.scene.objects if ob.type=='MESH'];data={ob.name:info(ob,model) for ob in obs}
 used=[a for a in data.values() if not a['drop']]
 lo=[min(a['lo'][i] for a in used) for i in range(3)];hi=[max(a['hi'][i] for a in used) for i in range(3)]
 origin=((hi[0]+lo[0])/2,(hi[1]+lo[1])/2,lo[2])
 scale=(w/(hi[0]-lo[0]),4.46/(hi[1]-lo[1]),4.46/(hi[1]-lo[1]))
 # Exact front/rear source tire centers, not guessed symmetric wheelbases.
 wp=[]
 for ob in obs:
  a=data[ob.name]
  if not a['wheel']:continue
  if model=='wagon' and a['mt']!='.006':continue
  if model!='wagon' and not a['wheel']:continue
  wp.extend(ob.matrix_world@v.co for v in ob.data.vertices)
 centers=[]
 for side in [1,-1]:
  pts=[p for p in wp if (p.y-origin[1])*forward*side>0]
  ymin=min(p.y for p in pts);ymax=max(p.y for p in pts);zmin=min(p.z for p in pts);zmax=max(p.z for p in pts)
  centers.append([forward*((ymin+ymax)/2-origin[1])*scale[2],((zmin+zmax)/2-origin[2])*scale[1],(zmax-zmin)*scale[1]/2])
 summary={'model':model,'uid':uid,'title':title,'author':author,'sha256':hashlib.sha256(src.read_bytes()).hexdigest(),'centers':centers,'triangles':[],'scale':scale,'origin':origin}
 for lod in (0,1,2):
  rec=[]
  for ob in obs:rec.extend(triangles(model,uid,ob,data[ob.name],lod,origin,scale,forward))
  assert len(rec)%3==0
  # Deduplicate geometrically coincident triangles across separate source parts
  # while retaining artist materials per face whenever they do not coincide.
  result=[];seen={}
  def priority(mat):
   return 4 if mat in [148,149,155,156] else 3 if mat in [142,144,154] else 1
  for j in range(0,len(rec),3):
   chunk=rec[j:j+3]
   k=tuple(sorted(struct.unpack_from('<3h',x) for x in chunk))
   if k in seen:
    at=seen[k]
    if priority(chunk[0][-1])>priority(result[at][-1]):result[at:at+3]=chunk
    continue
   seen[k]=len(result);result.extend(chunk)
  # compact indexed layout
  verts=[];indices=[];lookup={}
  for x in result:
   if x not in lookup:lookup[x]=len(verts);verts.append(x)
   indices.append(lookup[x])
  assert len(verts)<65536
  raw=struct.pack('<4sII',b'VTMX',len(verts),len(indices))+b''.join(verts)+struct.pack('<'+'H'*len(indices),*indices)
  path=OUT/(model+f'_lod{lod}.vymx.zlib');path.write_bytes(zlib.compress(raw,9))
  summary['triangles'].append(len(indices)//3)
  print('EXPORT',model,lod,len(indices)//3,len(verts),path.stat().st_size,centers,flush=True)
 manifest.append(summary)
(OUT/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n')
# Wheel centre xyz in native metres. Different front and rear overhangs are preserved.
(OUT/'wheel_data.rs').write_text('['+',\n'.join('['+','.join(f'{a:.8f}' for a in [m['centers'][0][0],m['centers'][0][1],m['centers'][1][0],m['centers'][1][1],m['centers'][0][2]])+']' for m in manifest)+']\n')
