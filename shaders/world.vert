#version 300 es
precision highp float;
layout(location=0) in vec3 pos;
layout(location=1) in vec4 normal;
layout(location=2) in vec4 color;
uniform mat4 vp, model;
out vec3 xyz,n;
out vec4 base;
void main(){
 vec4 p=model*vec4(pos,1.);
 gl_Position=vp*p;
 xyz=p.xyz; n=mat3(model)*normal.xyz; base=color;
}
