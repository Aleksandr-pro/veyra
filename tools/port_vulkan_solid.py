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

    # The quarry's exact support masks are zero outside their analytic
    # bounds. Skip expensive trigonometry/noise/texture-independent work there
    # without approximating any nonzero value. Conservative guard margins
    # include every point of the original smoothstep transition.
    def quarry_prune(src):
        def replace(old,new):
            nonlocal src
            assert src.count(old)==1,old
            src=src.replace(old,new)
        replace(
            'float r=quarryRadius(p),a=atan(p.y-210.,p.x-1450.);',
            'float r=quarryRadius(p);\n'
            '    if(abs(r-.436)>.090&&abs(r-.655)>.090&&abs(r-.85)>.090)return 0.;\n'
            '    float a=atan(p.y-210.,p.x-1450.);')
        replace(
            'return t*(.49+.51*soilNoise(p*.098));',
            'if(t==0.)return 0.;\n    return t*(.49+.51*soilNoise(p*.098));')
        replace('float quarryPile(vec2 p){\n    float g=0.;',
            'float quarryPile(vec2 p){\n'
            '    if(p.x<1419.||p.x>1553.||p.y<164.||p.y>244.)return 0.;\n'
            '    float g=0.;')
        replace('float z=q.y;float offset=.10*sin(z*.39)',
            'float z=q.y;if(z<=-5.||z>=22.||abs(q.x)>1.80)return vec2(0.);\n'
            '    float offset=.10*sin(z*.39)')
        replace(
            'float width=(1.-smoothstep(.35,.52,side))*smoothstep(-5.,-1.2,z)*(1.-smoothstep(15.,22.,z));',
            'float width=(1.-smoothstep(.35,.52,side))*smoothstep(-5.,-1.2,z)*(1.-smoothstep(15.,22.,z));\n'
            '    if(width==0.)return vec2(0.);')
        return src

    # Main-view materials whose source triangles are demonstrably homogeneous.
    # The optimizer folds irrelevant material branches, not the selected math.
    variants=([1] if name=='meridian' else [40,90] if name.startswith('botanical_') else [])
    for material in variants:
        decl='int m=matID;' if name=='meridian' else 'int m=materialId;'
        assert s.count(decl)==1
        v=gen/(name+'_m'+str(material)+'.frag')
        variant=s.replace(decl,'const int m='+str(material)+';')
        if name.startswith('botanical_') and material in (40,90):variant=quarry_prune(variant)
        v.write_text(variant)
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

# Same clip-space vertex program as the botanical world main pass. A depth
# fill with no color outputs uses only previously proven opaque intervals.
p=gen/'world_main_depth_only.frag'
p.write_text('#version 450\nvoid main() {}\n')
spv=pathlib.Path(str(p)+'.spv')
subprocess.run(['glslangValidator','-V','--target-env','vulkan1.0',str(p),'-o',str(spv)],check=True)
subprocess.run(['spirv-val','--target-env','vulkan1.0',str(spv)],check=True)
(out/'world_main_depth_only.frag.spv.zlib').write_bytes(zlib.compress(spv.read_bytes(),9))
