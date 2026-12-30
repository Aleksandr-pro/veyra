#version 300 es
precision highp float;
layout(location=0) in vec4 point;
layout(location=1) in vec4 tint;
out vec2 uv;
out vec4 col;
uniform vec4 screen;
void main(){
 uv=point.zw; col=tint;
 gl_Position=vec4(point.xy*screen.xy+vec2(-1.,1.),0.,1.);
}
