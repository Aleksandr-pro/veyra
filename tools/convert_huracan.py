"""
Offline converter for SDC PERFORMANCE's original CC-BY 4.0 Huracan Black-Panther GLB.
Run: blender -b --factory-startup -t 4 --python convert_huracan.py -- huracan-sdc.glb output_dir
Uses Blender 4.3.2 glTF importer and geometric decimator.
VEYRA compact VYMX format: 4 byte magic, LE u32 vertex count, LE u32 index count;
13-byte vertex <3h3b4B = position mm signed 16, signed normal xyz scaled 127,
rgb bytes + engine material enum. followed by index_count little-endian u32
if vertices >65535 else u16.
"""
import bpy, sys, os, struct, hashlib, json, math
from mathutils import Vector
from collections import Counter
from pathlib import Path
args=sys.argv[sys.argv.index('--')+1:] if '--' in sys.argv else []
source=Path(args[0] if args else 'huracan-sdc.glb'); out=Path(args[1] if len(args)>1 else 'optimized'); out.mkdir(exist_ok=True,parents=True)
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=str(source.resolve()))
objects=[o for o in bpy.context.scene.objects if o.type=='MESH']
# Material adaptation: source GLB linear PBR -> native VEYRA sRGB and material channels.
# Main clear-coated paint retains the author's black graphite tuning. Base color values
# are gently lifted to keep reflections legible in VEYRA's shader. No copyrighted audio
# or embedded extras are included. Textures on tires/carbon are approximated in materials.
mats={
'Black_fond':(21,23,29,0),'Black_metal':(62,66,73,6),'Chrome':(44,49,57,6),
'material':(211,7,10,0),'material_4':(92,94,98,6),'FrontColor':(40,43,49,0),
'Carrosserie':(44,49,59,4),'window':(11,19,26,5),'Vitres':(13,21,29,5),'Color_B04':(239,247,250,8),
'f_light3':(107,244,213,8),'f_light1':(36,41,47,0),'f_light2':(158,164,169,6),
'black':(15,17,21,0),'black5':(23,26,30,0),'Miroir':(113,132,140,6),
'r_light0':(58,38,43,14),'r_light3':(232,55,20,7),'r_light2':(121,11,16,14),
'r_light4':(235,7,10,7),'CHrom':(70,76,83,6),'Color_B04_2':(95,95,98,0),
'Cabonne':(37,40,47,11),'Head':(211,219,225,6),'RIMS_BLACK':(47,53,60,6),
'RIMS_WHITE':(142,148,153,6),'Tire':(36,37,40,11),'plaquette_de_frein.001':(99,103,111,6),
'visse.001':(101,106,113,6),'Material.009':(31,183,27,4),'Material.013':(34,38,43,0),
'Toit':(37,42,50,4),
}
# Imported material names can differ if Blender appends a numeric suffix.
def paint(name):
    if name in mats:return mats[name]
    if name.rsplit('.',1)[0] in mats:return mats[name.rsplit('.',1)[0]]
    print('UNKNOWN MAT',name)
    return (58,64,72,0)
# Source axis conversion Blender->glTF x,z,-y; game rotate 180 Y -> -x,z,y.
# Source wheel centres measured from tire geometry; actual game wheelbase 2.72 m.
S=(2.72/(61.874+69.09127))
Z0=61.874-1.48/S
X0=0.334; Y0=-27.10044
# BODY uses 2.72 m wheelbase, width fitting the in-game contact track.
# Rear right (game +X) wheel source x=-41.28686 m-units. Local X outward.
wheel_center=(-41.286865,-9.635571,-69.091272)
wheel_scale=(0.0180,0.353/17.46486,0.353/17.46486)
body_scale=(.02050,S,S)
def game_coords(p,n,kind):
    x,y,z=p.x,p.z,-p.y
    nx,ny,nz=n.x,n.z,-n.y
    if kind=='body':
        q=(-(x-X0)*body_scale[0], (y-Y0)*body_scale[1], -(z-Z0)*body_scale[2]); scales=body_scale
    else:
        cx,cy,cz=wheel_center
        q=(-(x-cx)*wheel_scale[0],(y-cy)*wheel_scale[1],-(z-cz)*wheel_scale[2]);scales=wheel_scale
    n=Vector((-nx/scales[0],ny/scales[1],-nz/scales[2])).normalized()
    return q,tuple(n)
groups={'body':[], 'wheel':[], 'caliper':[]}; original=Counter(); reduced=Counter()
deps=bpy.context.evaluated_depsgraph_get()
for ob in sorted(objects,key=lambda x:x.name):
    # rear wheel only, one side; engine instances mirrored copies for all four contacts.
    name=ob.name
    if name.startswith('Roues avant'): continue
    wheel=name.startswith('Roues arri')
    mt=ob.data.materials[0].name if ob.data.materials else ''
    kind=('caliper' if wheel and mt.startswith('Material.009') else 'wheel') if wheel else 'body'
    ob.data.calc_loop_triangles()
    count=len(ob.data.loop_triangles); original[kind]+=count
    if kind=='body':
        # Preserve body silhouette, curve breaks and optical modules. Large hidden chrome/black
        # assemblies carry most excess topology and receive stronger simplification.
        if 'Carrosserie' in mt: target=15000 if count>60000 else int(count*.75)
        elif mt=='Chrome':target=1800 if count>15000 else count
        elif mt=='Black_metal':target=3300
        elif mt=='Black_fond':target=1900
        elif mt=='f_light1':target=1500
        else: target=count if count<600 else max(500,int(count*.57)) if count<3500 else max(1100,int(count*.30))
    else:
        if mt.startswith('RIMS_BLACK'):target=4400
        elif mt.startswith('RIMS_WHITE'):target=3600
        elif mt.startswith('visse'):target=1100
        elif mt.startswith('plaquette'):target=1350
        elif mt.startswith('Material.009'):target=2000
        else:target=count
    if count>target:
        mod=ob.modifiers.new('Mobile mesh decimation','DECIMATE'); mod.ratio=min(1,target/count); mod.use_collapse_triangulate=True
    bpy.context.view_layer.update()
    deps=bpy.context.evaluated_depsgraph_get()
    ev=ob.evaluated_get(deps); mesh=ev.to_mesh(preserve_all_data_layers=True,depsgraph=deps)
    mesh.calc_loop_triangles()
    wm=ob.matrix_world; nm=wm.to_3x3().inverted_safe().transposed()
    positions=[wm@v.co for v in mesh.vertices]
    colors=[paint(m.name) for m in mesh.materials]
    norm=mesh.corner_normals
    for tri in mesh.loop_triangles:
        pts=[positions[i] for i in tri.vertices]
        if wheel and sum(p.x for p in pts)>=0:continue
        col=colors[tri.material_index] if colors else (55,59,65,0)
        tri_verts=[]
        for i,li in enumerate(tri.loops):
            n=nm@norm[li].vector
            q,v=game_coords(pts[i],n,kind)
            tri_verts.append((q,v,col))
        groups[kind].append(tri_verts);reduced[kind]+=1
    ev.to_mesh_clear()
    print(name,mt,count,'->',len(mesh.loop_triangles) if False else reduced[kind],kind,flush=True)

def write_group(name, tris):
    verts=[];lookup={};indices=[];native=bytearray(); bounds=[[math.inf]*3,[-math.inf]*3]
    for t in tris:
        for p,n,c in t:
            for i,a in enumerate(p):bounds[0][i]=min(bounds[0][i],a);bounds[1][i]=max(bounds[1][i],a)
            q=tuple(round(x*1000) for x in p)
            sn=tuple(max(-127,min(127,round(x*127))) for x in n)
            rec=struct.pack('<3h3b4B',*q,*sn,*c)
            idx=lookup.get(rec)
            if idx is None:idx=len(verts);lookup[rec]=idx;verts.append(rec)
            indices.append(idx)
            native+=struct.pack('<3f4b4B',*p,*sn,0,*c)
    idx_fmt='I' if len(verts)>65535 else 'H'
    bin=struct.pack('<4sII',b'VYMX',len(verts),len(indices))+b''.join(verts)+struct.pack('<'+str(len(indices))+idx_fmt,*indices)
    for suffix,data in [('vymx',bin),('native',native)]:
        p=out/(name+'.'+suffix);p.write_bytes(data)
    print('EXPORT',name,'tris',len(tris),'unique',len(verts),'bytes',len(bin),'bbox',bounds,flush=True)
    return dict(triangles=len(tris),vertices=len(verts),bytes=len(bin),sha256=hashlib.sha256(bin).hexdigest(),bounds=bounds,indexSize=4 if idx_fmt=='I' else 2)
stats={name:write_group(name,tri) for name,tri in groups.items()}
(out/'manifest.json').write_text(json.dumps(dict(source=str(source),sourceSha256=hashlib.sha256(source.read_bytes()).hexdigest(),format='VYMX, xyz millimeters, signed normals normalized; colors/material enum',groups=stats,author='SDC PERFORMANCE',license='CC BY 4.0',url='https://sketchfab.com/3d-models/huracan-black-panthertm-f61f211f21c442e68fb4a1fc0cc0d6ea',modifications='Geometry simplified, rescaled and axis-converted; wheel and caliper separated, original textures remapped to engine materials.'),indent=2))
