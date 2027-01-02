"""Regenerate exact city shader variants for the appended VNR sampler."""
from pathlib import Path
import subprocess,sys,zlib,re
root=Path(__file__).resolve().parents[1]
subprocess.run([sys.executable,str(root/'tools/port_vulkan_materials.py')],check=True)
gen=root/'target/vulkan-material-generated';out=root/'src/engine2/vulkan/material_shaders'
s=(gen/'meridian.frag').read_text()
solid=s
for statement in ['if(dyn.w==1.&&dot(clipPlane,vec4(xyz,1.))<.015)discard;','if(leafSample.a<mix(.46,.22,smoothstep(22.,180.,dist)))discard;','if(mask.r<.46-.18*smoothstep(26.,142.,dist))discard;','if(dot(normalize(n+vec3(.00001)),V)<0.)discard;']:
    assert solid.count(statement)==1
    solid=solid.replace(statement,'')
assert not re.search(r'\bdiscard\s*;',solid)
assert solid.count('int m=matID;')==1
for name,data in [('meridian.frag',s),('meridian_solid.frag',solid),('meridian_m1.frag',solid.replace('int m=matID;','const int m=1;'))]:
    p=gen/name;p.write_text(data);spv=Path(str(p)+'.spv')
    subprocess.run(['glslc','-O',str(p),'-o',str(spv)],check=True)
    subprocess.run(['spirv-val','--target-env','vulkan1.0',str(spv)],check=True)
    (out/(name+'.spv.zlib')).write_bytes(zlib.compress(spv.read_bytes(),9))
    print(name,len(spv.read_bytes()))
