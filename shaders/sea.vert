#version 300 es
precision highp float;
layout(location=0) in vec3 pos;
uniform mat4 vp;
uniform vec4 eye;
out vec3 xyz;
out vec2 swell;
out vec4 projected;
void main(){
    vec2 q=pos.xz;
    float fade=1.-smoothstep(300.,472.,length(q-eye.xz));
    vec2 phase=vec2(dot(q,vec2(.257,.093)),dot(q,vec2(-.088,.33)))+eye.w*vec2(1.63,1.85);
    vec2 a=vec2(.148,.077)*fade;
    vec2 grad=cos(phase)*a;
    swell=-mat2(.257,.093,-.088,.33)*grad;
    xyz=pos+vec3(0.,dot(a,sin(phase)),0.);
    projected=vp*vec4(pos,1.);
    gl_Position=vp*vec4(xyz,1.);
}
