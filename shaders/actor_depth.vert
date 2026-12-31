#version 300 es
precision highp float;
layout(location=0) in vec3 pos;
uniform mat4 light,model;
void main(){gl_Position=light*model*vec4(pos,1.);}
