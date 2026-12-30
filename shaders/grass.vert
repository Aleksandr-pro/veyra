#version 300 es
precision highp float;
layout(location=0) in vec3 root;
layout(location=1) in vec4 shape;
layout(location=2) in vec4 tint;
uniform mat4 vp,light;
uniform vec4 eye,car,lamps[4];
out vec3 extra;
uniform vec4 environment;
out vec2 uv;
out vec3 rgb,projected;
out float level;
flat out float flowers;
const vec2 corners[6]=vec2[6](vec2(-1,0),vec2(1,0),vec2(1,1),vec2(-1,0),vec2(1,1),vec2(-1,1));
void main(){
 vec2 a=corners[gl_VertexID%6];
 float angle=shape.z*3.141593+(gl_VertexID<6?0.:1.570796);
 vec2 dir=vec2(cos(angle),sin(angle));
 float d=distance(root,eye.xyz);
 float fade=1.-smoothstep(environment.x*.66,environment.x,d);
 float height=tint.a*1.342;
 // Stagger the bunches so their silhouettes do not intersect in an X.
 vec2 stepXZ=(dir*a.x*(.26+height*.49)+vec2(-dir.y,dir.x)*.285)*fade;
 float tip=a.y*height*fade;
 vec3 pos=root+vec3(stepXZ.x,dot(stepXZ,shape.xy)+tip,stepXZ.y);
 float wind=sin(dot(root.xz,vec2(.74,.47))-eye.w*2.27)+.43*sin(root.x*.36-root.z*1.2-eye.w*3.);
 pos.xz+=tip*vec2(.14,.065)*(.57+wind);
 // Bend the tips in the vehicle footprint. The roots remain fixed.
 vec2 rel=root.xz-car.xy;
 vec2 right=vec2(-car.w,car.z);
 float along=dot(rel,car.zw),across=dot(rel,right);
 float contact=(1.-smoothstep(.88,1.42,abs(across)))*(1.-smoothstep(2.,2.8,abs(along)));
 pos.y-=tip*contact*.83;
 pos.xz+=tip*contact*(right*clamp(across,-1.,1.)*.61-car.zw*.34);
 extra=vec3(0.);
 if(environment.y>.5){
    float width=1.9+.27*along;
    float beam=(1.-smoothstep(.17,1.,abs(abs(across)-.73)/max(.01,width)));
    beam*=smoothstep(2.05,4.65,along)*(1.-smoothstep(6.,44.,along));
    extra=vec3(.126,.14,.15)*beam;
    for(int i=0;i<4;i++){
       vec3 v=lamps[i].xyz-pos;
       float ds=dot(v,v);
       float gain=max(v.y,0.)*inversesqrt(ds+.001)*(1.-smoothstep(38.,485.,ds));
       extra+=vec3(.19,.102,.04)*lamps[i].w*gain;
    }
 }
 gl_Position=vp*vec4(pos,1.);
 float kind=floor(shape.w*3.+.5);
 uv=vec2((kind+.5+.485*a.x)*.25,.006+.487*a.y);
 projected=(light*vec4(pos+vec3(0.,.079,0.),1.)).xyz*.5+.5;
 level=a.y;
 flowers=step(2.5,kind);
 rgb=tint.rgb;
}
