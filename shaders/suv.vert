#version 300 es
precision highp float;
layout(location=0) in vec3 pos;
layout(location=1) in vec4 normal;
layout(location=2) in vec4 color;
uniform mat4 vp,model;
out vec3 xyz,n,localPos,base;
out vec2 uv;
flat out int materialId;
void main(){
 vec4 w=model*vec4(pos,1.);xyz=w.xyz;n=normalize(mat3(model)*normal.xyz);
 localPos=pos;base=color.rgb;materialId=int(color.a*255.+.5);
 vec3 e=floor(color.rgb*255.+.5);uv=(e.rg*16.+vec2(floor(e.b/16.),mod(e.b,16.)))/4095.;
 gl_Position=vp*w;
}
