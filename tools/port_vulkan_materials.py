#!/usr/bin/env python3
"""Deterministic GLSL ES -> Vulkan ABI-only adaptation of original shaders.
Never rewrites original shader files. Fail if a source declaration or uniform
changes in an unhandled way. Parity variants retain artistic shader math;
BOTANICAL_WORLD explicitly augments only plants in opt-in generated variants.
"""
import pathlib,re,subprocess,sys,zlib
ROOT=pathlib.Path(__file__).resolve().parents[1]
OUT=ROOT/'src/engine2/vulkan/material_shaders'
GEN=ROOT/'target/vulkan-material-generated'
GEN.mkdir(parents=True,exist_ok=True)
OUT.mkdir(exist_ok=True)
WORLD_SAMPLERS=['grain','shade','mirror','pavement','variation','ground','panorama','masonry','biome','foliage','earthColor','earthNrm','ruralColor','ruralNrm','earthRelief','winterPanorama']
CITY_SAMPLERS=['grain','shade','mirror','pavement','variation','groundMap','panorama','masonry','trafficAtlas','foliage','warehouseRelief','scans','normalMap','streetSigns','canopyAtlas','vnrDetail']
# Explicit locations are independent of declaration order and precision.
W_VARY=['xyz','n','localPos','base','materialId','lateral','panelUV']
C_VARY=['xyz','n','base','matID','vehicleSignal','vehicleUV','vehicleLocal','facadeUV','facadeSeed']
UNIFORM=re.compile(r'^\s*uniform\s+(?:highp\s+)?(\w+)\s+([^;]+);(?:[ \t]*//[^\n]*)?\s*$',re.M)
VARY=re.compile(r'^\s*(flat\s+)?(in|out)\s+(?:highp\s+)?(\w+)\s+([^;]+);(?:[ \t]*//[^\n]*)?\s*$',re.M)
def names(list_):
 for name in list_.split(','):
  m=re.fullmatch(r'\s*(\w+)(?:\[(\d+)\])?\s*',name)
  if not m: raise ValueError(name)
  yield m[1],int(m[2] or 1)
def fields(sources):
 result={}
 for s in sources:
  for t,ns in UNIFORM.findall(s):
   if t.startswith('sampler'): continue
   if t not in ('mat4','vec4','int'): raise ValueError(t)
   for name,count in names(ns):
    if name in result and result[name]!=(t,count):raise ValueError(name)
    result[name]=(t,count)
 return result
def convert(source,fs,samplers,vary,vertex):
 def uniform(m):
  t,ns=m[1],m[2]
  if not t.startswith('sampler'):return ''
  return '\n'.join(f'layout(set=0,binding={samplers.index(n)+1}) uniform {t} {n};' for n,c in names(ns) if c==1)
 def varying(m):
  flat,io,t,ns=m.groups()
  if not vertex and io=='out':
   if ns.strip()!='pixel':raise ValueError(ns)
   return 'layout(location=0) out vec4 pixel;'
  return '\n'.join(f'layout(location={vary.index(n)}) {flat or ""}{io} {t} {n};' for n,c in names(ns) if c==1)
 s=re.sub(r'^#version[^\n]*','#version 450',source,count=1,flags=re.M)
 s=re.sub(r'^\s*precision\s+[^;]+;\s*$', '', s,flags=re.M)
 s=UNIFORM.sub(uniform,s)
 s=VARY.sub(varying,s)
 # Keep existing GL clip-space matrices used by the shader for world-space
 # math and shadow/reflection lookup. Adapt only raster gl_Position depth.
 if vertex:
  s,n=re.subn(r'(gl_Position\s*=[^;]+;)',r'\1\n gl_Position.z=(gl_Position.z+gl_Position.w)*0.5;',s)
  if n!=1:raise ValueError('vertex gl_Position assignment not unique')
  s=s.replace('gl_VertexID','gl_VertexIndex').replace('gl_InstanceID','gl_InstanceIndex') # firstInstance=0 in this pass
 if re.search(r'^\s*(?:uniform|flat\s+in|flat\s+out)\s',s,flags=re.M):raise ValueError('unhandled declaration')
 block='layout(set=0,binding=0,std140) uniform MaterialUniforms {\n'+''.join(f'    {t} {name}'+(f'[{count}]' if count>1 else '')+';\n' for name,(t,count) in fs.items())+'};\n'
 s=s.replace('#version 450','#version 450\n'+block,1)
 return s
families=[
 ('WORLD',['world.vert','world_summer.frag','world.frag'],WORLD_SAMPLERS,W_VARY),
 ('BOTANICAL_WORLD',['world.vert','world_summer.frag','world.frag'],WORLD_SAMPLERS,W_VARY),
 ('CITY',['meridian.vert','meridian.frag'],CITY_SAMPLERS,C_VARY),
 ('DEPTH',['depth.vert','depth.frag'],['foliage','canopyAtlas'],['leaf','canopyUV','materialId']),
 ('SKY',['triangle.vert','sky_summer.frag'],['panorama'],['uv']),
 ('WINTER_SKY',['triangle.vert','sky.frag'],['panorama','winterPanorama','winterSky'],['uv']),
 ('SEA_SUMMER',['sea.vert','sea_summer.frag'],['waves','depthMap','surfaceView','skyMap'],['xyz','swell','projected']),
 ('SEA_WINTER',['sea.vert','sea.frag'],['waves','depthMap','surfaceView','skyMap','winterBed','winterPanorama'],['xyz','swell','projected']),
 ('GLASS',['world.vert','garage_glass.frag'],['panorama','windowMirror','grain'],W_VARY),
 ('SUV',['suv.vert','suv.frag'],['grain','shade','panorama','atlas','pbrMap','winterSky'],['xyz','n','localPos','base','uv','materialId']),
 ('ACTOR_DEPTH',['actor_depth.vert','actor_depth.frag'],[],[]),
 ('GRASS',['botanical_grass.vert','botanical_grass.frag'],['foliage','shade'],['uv','rgb','projected','bladeNormal','level','flowers','geometric']),
 ('FINAL_AO',['triangle.vert','winter_ao.frag'],['sceneDepth'],['uv']),
 ('FINAL_SUMMER',['triangle.vert','present.frag'],['scene'],['uv']),
 ('FINAL_WINTER',['triangle.vert','present_winter.frag'],['scene','ambientOcclusion','sceneDepth'],['uv']),
 ('FINAL_COPY',['triangle.vert','final_copy.frag'],['scene'],['uv']),
 ('DISPLAY',['triangle.vert','display_present.frag'],['scene'],['uv']),
 ('HUD',['hud.vert','hud.frag'],['atlas','scenePreview'],['uv','col']),
 ('PARTICLES',['effect_particles.vert','effect_particles.frag'],['grain','shade'],['uv','xyz','projected','color','state','floorLevel']),
 ('GRASS_DEPTH',['botanical_grass.vert','actor_depth.frag'],[],['uv','rgb','projected','bladeNormal','level','flowers','geometric']),
 ('TRAFFIC_DEPTH',['meridian.vert','actor_depth.frag'],[],C_VARY),
]
rust=['// Generated by tools/port_vulkan_materials.py; do not edit.','use super::{Field,FieldKind};']
for family,files,samplers,vary in families:
 src=[(ROOT/'shaders'/f).read_text() for f in files]
 fs=fields(src)
 off=0
 expected_offsets=[]
 rust.append(f'pub(super) const {family}_FIELDS:&[Field]=&[')
 for name,(t,count) in fs.items():
  align=16 if t!='int' or count>1 else 4
  off=(off+align-1)//align*align
  size={'mat4':64,'vec4':16,'int':4}[t]
  expected_offsets.append((name,off))
  rust.append(f'    Field{{name:"{name}",kind:FieldKind::{ {"mat4":"Mat4","vec4":"Vec4","int":"Int"}[t]},offset:{off},count:{count}}},')
  off+=size*count
 rust.append('];')
 rust.append(f'pub(super) const {family}_BYTES:usize={(off+15)//16*16};')
 rust.append(f'pub(super) const {family}_SAMPLERS:&[&str]=&{samplers!r};'.replace("'",'"'))
 for f,source in zip(files,src):
  if family=='BOTANICAL_WORLD' and f.endswith('.vert'):
   old='''if(m>31.5 && m<35.5){
    float sway=sin(dot(pos.xz,vec2(.39,.26))-eye.w*1.56)+.46*sin(pos.y*.8-eye.w*2.38);
    p.xz+=vec2(.043,.016)*sway*(normal.y+1.);
 }'''
   new='''if((m>31.5 && m<35.5)||abs(m-106.)<.25){
    float primary=sin(dot(pos.xz,vec2(.19,.13))-eye.w*1.24);
    float flutter=sin(dot(pos.xz,vec2(.82,-.41))+pos.y*.86-eye.w*3.11);
    float sway=primary+.27*flutter;
    float flex=smoothstep(-.85,1.,normal.y)*(m>100.?.46:1.);
    p.xz+=vec2(.12,.053)*sway*flex;
 }'''
   assert source.count(old)==1
   source=source.replace(old,new)
  if family=='BOTANICAL_WORLD' and f.endswith('.frag'):
   # Exact original world ABI. Only leaf and bark material branches change.
   old='N=normalize(vec3(n.x,.53+n.y,.32)+vec3(.81,.65,-1.13)*(lit-.53));'
   new='''N=normalize(vec3(n.x,.53+n.y,.32)+vec3(.81,.65,-1.13)*(lit-.53));
        vec3 leafPlane=cross(geoDx,geoDy);
        if(dot(leafPlane,leafPlane)>1e-10){
            leafPlane=normalize(leafPlane);
            if(dot(leafPlane,N)<0.)leafPlane=-leafPlane;
            N=normalize(mix(N,leafPlane,.33*(1.-smoothstep(35.,145.,dist))));
        }
        soilAO=mix(.69,1.,smoothstep(.24,.71,lit));
        rough=mix(.88,.55,wet?.45:0.);'''
   assert source.count(old)==1
   source=source.replace(old,new)
   old='''vec2 st=vec2(dot(uv,vec2(.81,.73))*.68,-xyz.y*.255);
        float bark=texture(biome,st,-.35).r;
        albedo*=.32+1.29*bark;
        N=normalize(N+vec3(bark-.5,.05,.5-bark)*.57);'''
   new='''vec2 st=vec2(dot(uv,normalize(vec2(-N.z,N.x)+.0001))*.83,xyz.y*.61);
        vec3 bark=texture(ruralColor,vec3(st,12.)).rgb;
        vec3 relief=texture(ruralNrm,vec3(st,12.)).rgb;
        albedo=mix(albedo,bark*vec3(.94,.92,.87),.78);
        vec2 micro=(relief.xy*2.-1.)*.34;
        N=normalize(N+vec3(-N.z*micro.x,micro.y,N.x*micro.x));
        rough=mix(relief.b,.55,wet?.4:0.);'''
   assert source.count(old)==1
   source=source.replace(old,new)
   old='c=albedo*(skyLight*ambient*soilAO+vec3(1.095,.872,.621)*sqrt(nl)*shadeVal);'
   new=old+'\n    if((m>=32&&m<=35)||m==106){c+=albedo*vec3(.90,1.0,.57)*pow(max(0.,dot(-N,L)),1.5)*(.09+.10*shadeVal);}'
   assert source.count(old)==1
   source=source.replace(old,new)
  converted=convert(source,fs,samplers,vary,f.endswith('.vert'))
  filename=family.lower()+'_'+f if f in ('triangle.vert','sea.vert') or (family=='GLASS' and f=='world.vert') or family in ('TRAFFIC_DEPTH','BOTANICAL_WORLD','GRASS_DEPTH') else f
  target=GEN/filename
  target.write_text(converted)
  if '--compile' in sys.argv:
   subprocess.run(['glslangValidator','-V','--target-env','vulkan1.0',str(target),'-o',str(target)+'.spv'],check=True)
   subprocess.run(['spirv-val','--target-env','vulkan1.0',str(target)+'.spv'],check=True)
   dis=subprocess.check_output(['spirv-dis',str(target)+'.spv'],text=True)
   reflected={int(i):n for i,n in re.findall(r'OpMemberName %MaterialUniforms (\d+) "([^"]+)"',dis)}
   offsets={int(i):int(o) for i,o in re.findall(r'OpMemberDecorate %MaterialUniforms (\d+) Offset (\d+)',dis)}
   actual=[(reflected[i],offsets[i]) for i in range(len(reflected))]
   if actual!=expected_offsets:raise RuntimeError(f'UBO ABI mismatch {f}: {actual}')
   # Ensure every declared sampler retained its explicit descriptor binding.
   for t,ns in UNIFORM.findall(source):
    if t.startswith('sampler'):
     for n,count in names(ns):
      ids=re.findall(r'OpName (%\S+) "'+re.escape(n)+r'"',dis)
      if count!=1 or not any(re.search(r'^\s*OpDecorate '+re.escape(i)+r' Binding '+str(samplers.index(n)+1)+r'$',dis,re.M) and re.search(r'^\s*OpDecorate '+re.escape(i)+r' DescriptorSet 0$',dis,re.M) for i in ids):raise RuntimeError(f'sampler ABI mismatch {f}: {n}')
   (OUT/(filename+'.spv.zlib')).write_bytes(zlib.compress(pathlib.Path(str(target)+'.spv').read_bytes(),9))
(OUT/'layout.rs').write_text('\n'.join(rust)+'\n')
