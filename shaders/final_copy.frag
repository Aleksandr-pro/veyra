#version 300 es
precision highp float;
in vec2 uv;
out vec4 pixel;
uniform sampler2D scene;
uniform vec4 viewport;
void main(){
 pixel=texture(scene,clamp(uv,viewport.xy*.5,vec2(1.)-viewport.xy*.5));
}
