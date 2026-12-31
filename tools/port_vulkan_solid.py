#!/usr/bin/env python3
"""Generate main-view-only opaque variants of the existing Vulkan materials.
Keep every texture, lighting, material calculation and vertex shader intact.
Only remove discards that are impossible for admitted source material IDs in
the unmirrored main pass. Cutouts/glass/actors/reflections retain original SPIR-V.
"""
import pathlib, subprocess, sys, re, zlib
root=pathlib.Path(__file__).resolve().parents[1]
subprocess.run([sys.executable,str(root/'tools/port_vulkan_materials.py')],check=True)
gen=root/'target/vulkan-material-generated'
out=root/'src/engine2/vulkan/material_shaders'
for name in ['world_summer','world','botanical_world_world_summer','botanical_world_world','meridian']:
    s=(gen/(name+'.frag')).read_text()
    if name=='meridian':
        for statement in [
            'if(dyn.w==1.&&dot(clipPlane,vec4(xyz,1.))<.015)discard;',
            'if(leafSample.a<mix(.46,.22,smoothstep(22.,180.,dist)))discard;',
            'if(mask.r<.46-.18*smoothstep(26.,142.,dist))discard;',
        ]:
            assert s.count(statement)==1,statement
            s=s.replace(statement,'')
    else:
        a=s.index(' bool mirrored=dynamics.w>.5;')
        b=s.index(' bool panel=',a)
        s=s[:a]+' const bool mirrored=false;\n'+s[b:]
        for statement in [
            'if(mask.r<.46-.18*smoothstep(26.,142.,dist))discard;',
            'if(border>(.25+leaf*.97))discard;',
            'if(bar>.103 && abs(panelUV.y)<.82)discard;',
        ]:
            assert s.count(statement)==1,statement
            s=s.replace(statement,'')
    assert not re.search(r'\bdiscard\s*;',s)
    p=gen/(name+'_solid.frag')
    p.write_text(s)
    spv=pathlib.Path(str(p)+'.spv')
    subprocess.run(['glslangValidator','-V','--target-env','vulkan1.0',str(p),'-o',str(spv)],check=True)
    subprocess.run(['spirv-val','--target-env','vulkan1.0',str(spv)],check=True)
    dis=subprocess.check_output(['spirv-dis',str(spv)],text=True)
    assert 'OpKill' not in dis and 'OpTerminateInvocation' not in dis
    (out/(name+'_solid.frag.spv.zlib')).write_bytes(zlib.compress(spv.read_bytes(),9))

    # Main-view materials whose source triangles are demonstrably homogeneous.
    # The optimizer folds irrelevant material branches, not the selected math.
    variants=([1] if name=='meridian' else [40,90] if name.startswith('botanical_') else [])
    for material in variants:
        decl='int m=matID;' if name=='meridian' else 'int m=materialId;'
        assert s.count(decl)==1
        v=gen/(name+'_m'+str(material)+'.frag')
        v.write_text(s.replace(decl,'const int m='+str(material)+';'))
        spv=pathlib.Path(str(v)+'.spv')
        subprocess.run(['glslangValidator','-V','--target-env','vulkan1.0','-Os',str(v),'-o',str(spv)],check=True)
        subprocess.run(['spirv-val','--target-env','vulkan1.0',str(spv)],check=True)
        (out/(name+'_m'+str(material)+'.frag.spv.zlib')).write_bytes(zlib.compress(spv.read_bytes(),9))

# The blade pass uses exclusively id>=12 (geometric == 1). Cards retain
# the original alpha clip. Reuse precisely the same source lighting math.
s=(gen/'botanical_grass.frag').read_text()
assert s.count('if(geometric<.5)')==1
s=s.replace('if(geometric<.5)','if(false)')
p=gen/'botanical_grass_blades.frag'
p.write_text(s)
spv=pathlib.Path(str(p)+'.spv')
subprocess.run(['glslangValidator','-V','--target-env','vulkan1.0','-Os',str(p),'-o',str(spv)],check=True)
subprocess.run(['spirv-val','--target-env','vulkan1.0',str(spv)],check=True)
assert 'OpKill' not in subprocess.check_output(['spirv-dis',str(spv)],text=True)
(out/'botanical_grass_blades.frag.spv.zlib').write_bytes(zlib.compress(spv.read_bytes(),9))
