"""Extract authentic first-person cabin and separable steering from SDC PERFORMANCE's CC BY 4.0 Huracan GLB.
Usage: blender -b --factory-startup -t 4 --python extract_cockpit.py -- /path/huracan.glb output_dir
No added geometry. Original cabin components retained at native detail; window glass omitted for driving visibility;
external components decimated. Steering triangles selected in source geometry by measured wheel plane. The source
material's dark cockpit appearance is maintained with a small grayscale lift for readability in the native game shader.
VYMX binary: <4sII header, 13 bytes/vertex <3h3b4B xyz mm, normal XYZ, RGBA(material), u16 or u32 indices.
"""
import bpy, sys, os, struct, hashlib, json, math,zlib
from mathutils import Vector
from collections import defaultdict,Counter
from pathlib import Path
args=sys.argv[sys.argv.index('--')+1:]
source=Path(args[0]);out=Path(args[1]);out.mkdir(parents=True,exist_ok=True)
assert hashlib.sha256(source.read_bytes()).hexdigest()=='948a7f101398ffa0e2b44d9690f66455bdbbe6aa19a8b3a93b987e20d879cbf6','Unexpected source GLB'
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=str(source.resolve()))
S=2.72/(61.874+69.09127);Z0=61.874-1.48/S;X0=.334;Y0=-27.10044
SCALE=Vector((.02050,S,S))
NOSE=(2.365-1.48)/(2.586-1.48)
# Native body coordinates match existing exterior and collision dimensions.
def game(p):return Vector((-(p.x-X0)*SCALE.x,(p.z-Y0)*SCALE.y,(p.y+Z0)*SCALE.z))
def normal(n):return Vector((-n.x/SCALE.x,n.z/SCALE.y,n.y/SCALE.z)).normalized()
def adapt_nose(p,n):
    p=p.copy();n=n.copy()
    if p.z< -1.48:
        p.z=-1.48+(p.z+1.48)*NOSE;n.z/=NOSE;n.normalize()
    return p,n
PIVOT=Vector((-.358,.686,-.644));AXIS=Vector((0,.34,.9404)).normalized()
def wheel_tri(ps):
    for p in ps:
        d=p-PIVOT;t=d.dot(AXIS);r=(d-AXIS*t).length
        if not(-.058<t<.082 and r<.225):return False
    return True
# Adapted author material palette as shipped in exterior; preserve source graphite/black and original light hues.
palette={
'Black_fond':(21,23,29,0),'Black_metal':(62,66,73,6),'Chrome':(44,49,57,6),
'material':(211,7,10,0),'material_4':(92,94,98,6),'FrontColor':(40,43,49,0),
'Carrosserie':(44,49,59,4),'window':(11,19,26,5),'Vitres':(13,21,29,5),'Color_B04':(239,247,250,8),
'f_light3':(107,244,213,8),'f_light1':(36,41,47,0),'f_light2':(158,164,169,6),
'black':(15,17,21,0),'black5':(23,26,30,0),'Miroir':(113,132,140,6),
'r_light0':(58,38,43,14),'r_light3':(232,55,20,7),'r_light2':(121,11,16,14),
'r_light4':(235,7,10,7),'CHrom':(70,76,83,6),'Color_B04_2':(95,95,98,0),
'Cabonne':(37,40,47,11),'Head':(211,219,225,6),'Material.013':(16,16,15,0),
'Toit':(24,31,25,4),
}
# For inner surfaces made of source Chrome (baseColorFactor=[0,0,0], metallic=.62)
# a subtly lifted black material is more faithful than applying bright exterior environment reflections
# to the actual dark dash, seats, headliner and steering wheel.
def color(name, detail=False, steering=False):
    if steering:return (30,31,33,0)
    if detail and name=='Chrome':return (39,40,42,0)
    if detail and name=='black5':return (22,23,24,0)
    if detail and name=='black':return (22,23,24,0)
    if detail and name=='Black_fond':return (28,29,30,0)
    return palette.get(name,(42,43,45,0))

def components(mesh,positions):
    par=list(range(len(positions)))
    def root(i):
        while par[i]!=i:
            par[i]=par[par[i]];i=par[i]
        return i
    def union(i,j):
        a,b=root(i),root(j)
        if a!=b:par[a]=b
    seen={}
    for i,p in enumerate(positions):
        key=tuple(round(x*20000) for x in p)
        if key in seen:union(i,seen[key])
        else:seen[key]=i
    tris=mesh.loop_triangles
    for tri in tris:
        a,b,c=tri.vertices;union(a,b);union(a,c)
    groups=defaultdict(list)
    for t in tris:groups[root(t.vertices[0])].append(t.index)
    res=[]
    for ts in groups.values():
        points=[positions[v] for i in ts for v in tris[i].vertices]
        lo=[min(p[i] for p in points) for i in range(3)];hi=[max(p[i] for p in points) for i in range(3)]
        detail=lo[2]>=-1.60 and hi[2]<=.95 and lo[1]>.18 and hi[1]>.3 and max(abs(lo[0]),abs(hi[0]))<1.2
        res.append((ts,detail))
    return res
# Decimate exterior only, using shared original indices and copied split corner normals.
def exterior_mesh(ob,positions,norms,faces,target):
    if not faces:return
    m=bpy.data.meshes.new('ext_'+ob.name); subset={}
    verts=[];triangles=[];loops=[]
    for ti in faces:
        tri=ob.data.loop_triangles[ti]
        ix=[]
        for vi,li in zip(tri.vertices,tri.loops):
            if vi not in subset:subset[vi]=len(verts);verts.append(positions[vi])
            ix.append(subset[vi]);loops.append(norms[li])
        triangles.append(ix)
    m.from_pydata(verts,[],triangles);m.update()
    for p in m.polygons:p.use_smooth=True
    m.normals_split_custom_set(loops)
    obj=bpy.data.objects.new('ext_'+ob.name,m);bpy.context.collection.objects.link(obj)
    if len(faces)>target:
        mod=obj.modifiers.new('Exterior mobile decimation','DECIMATE');mod.ratio=target/len(faces);mod.use_collapse_triangulate=True
    bpy.context.view_layer.update();deps=bpy.context.evaluated_depsgraph_get();ev=obj.evaluated_get(deps);mm=ev.to_mesh(preserve_all_data_layers=True,depsgraph=deps);mm.calc_loop_triangles()
    for tri in mm.loop_triangles:
        yield [(mm.vertices[vi].co.copy(),mm.corner_normals[li].vector.copy()) for vi,li in zip(tri.vertices,tri.loops)]
    ev.to_mesh_clear();bpy.data.objects.remove(obj,do_unlink=True);bpy.data.meshes.remove(m)
groups={'cockpit':[],'steering':[]};detail_count=0;skip_count=0;steering_count=0;mat_counts=Counter()
objects=sorted([o for o in bpy.context.scene.objects if o.type=='MESH' and not o.name.startswith('Roues')],key=lambda ob:ob.name)
for ob in objects:
    mesh=ob.data;mesh.calc_loop_triangles()
    mt=mesh.materials[0].name
    if mt in ('window','Vitres'):
        skip_count+=len(mesh.loop_triangles)
        print('omit actual opaque glass',ob.name,len(mesh.loop_triangles),flush=True);continue
    wm=ob.matrix_world;nm=wm.to_3x3().inverted_safe().transposed()
    positions=[game(wm@v.co) for v in mesh.vertices];norms=[normal(nm@n.vector) for n in mesh.corner_normals]
    cs=components(mesh,positions)
    ext=[];before=len(groups['cockpit']);dcount=0
    for ts,detail in cs:
        for ti in ts:
            t=mesh.loop_triangles[ti];ps=[positions[v] for v in t.vertices]
            if mt=='Chrome' and wheel_tri(ps):kind='steering';steering_count+=1;col=color(mt,True,True)
            elif detail or mt=='Toit' or mt=='Material.013':
                kind='cockpit';detail_count+=1;dcount+=1;col=color(mt,True)
            else:ext.append(ti);continue
            groups[kind].append([(ps[i],norms[li],col) for i,li in enumerate(t.loops)])
    n=len(ext)
    if mt=='Carrosserie':target=min(n,15000)
    elif mt=='Chrome':target=min(n,1800)
    elif mt=='Black_metal':target=min(n,3300)
    elif mt=='Black_fond':target=min(n,1900)
    elif mt=='f_light1':target=min(n,1500)
    else:target=min(n,n if n<600 else max(500,int(n*.57)) if n<3500 else max(1100,int(n*.30)))
    col=color(mt)
    for face in exterior_mesh(ob,positions,norms,ext,target) or []:
        groups['cockpit'].append([(p,n,col) for p,n in face])
    mat_counts[mt]+=len(groups['cockpit'])-before
    print(ob.name,mt,'original',len(mesh.loop_triangles),'preserved interior',dcount,'total mesh',len(groups['cockpit'])-before,flush=True)

def write(name,faces):
    verts=[];lookup={};ix=[];bounds=[[math.inf]*3,[-math.inf]*3];degenerate=0
    for f in faces:
        recs=[]
        for p,n,c in f:
            p,n=adapt_nose(p,n)
            for i,x in enumerate(p):bounds[0][i]=min(bounds[0][i],x);bounds[1][i]=max(bounds[1][i],x)
            if n.length_squared<1e-6:n=Vector((0,1,0))
            recs.append(struct.pack('<3h3b4B',*(round(x*1000) for x in p),*(round(x*127) for x in n),*c))
        if len(set(rec[:6] for rec in recs))<3:degenerate+=1;continue
        for rec in recs:
            i=lookup.get(rec)
            if i is None:i=len(verts);lookup[rec]=i;verts.append(rec)
            ix.append(i)
    fmt='I' if len(verts)>65535 else 'H'
    data=struct.pack('<4sII',b'VYMX',len(verts),len(ix))+b''.join(verts)+struct.pack('<'+str(len(ix))+fmt,*ix)
    compressed=zlib.compress(data,9)
    (out/(name+'.vymx')).write_bytes(data);(out/(name+'.vymx.zlib')).write_bytes(compressed)
    d=dict(vertices=len(verts),triangles=len(ix)//3,indexSize=4 if fmt=='I' else 2,bytes=len(data),compressedBytes=len(compressed),sha256=hashlib.sha256(data).hexdigest(),compressedSha256=hashlib.sha256(compressed).hexdigest(),bounds=bounds,quantizedDegeneratesRemoved=degenerate)
    print('EXPORT',name,d,flush=True);return d
stats={n:write(n,f) for n,f in groups.items()}
(out/'cockpit-manifest.json').write_text(json.dumps(dict(sourceSha256=hashlib.sha256(source.read_bytes()).hexdigest(),author='SDC PERFORMANCE',license='CC BY 4.0',sourceURL='https://sketchfab.com/3d-models/huracan-black-panthertm-f61f211f21c442e68fb4a1fc0cc0d6ea',groups=stats,sourceInteriorTriangles=detail_count,sourceGlazingTrianglesOmitted=skip_count,sourceSteeringTriangles=steering_count,steeringPivot=list(PIVOT),steeringAxis=list(AXIS),firstPersonEye=[-.358,.96,-.20],modifications='Original cabin components preserved un-decimated; exterior decimated; author glazing omitted for first-person visibility; source steering triangle region separated, no geometry fabricated; engine-native grayscale/graphite material adaptation and existing collision-envelope/scale.',sourceMaterials=dict(mat_counts)),indent=2))
