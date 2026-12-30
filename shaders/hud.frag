#version 300 es
precision mediump float;
in vec2 uv;
in vec4 col;
uniform sampler2D atlas;
uniform sampler2D scenePreview;
out vec4 pixel;
void main(){
 // This layer is used only by the pause screen's weather preview.
 // The real scene already exists; no second scene render or new asset.
 if(uv.x< -1.5){
    vec3 realScene=texture(scenePreview,vec2(-uv.x-2.,uv.y)).rgb;
    pixel=vec4(realScene*.92,col.a);return;
 }
 float a=(uv.x<0.)?1.:texture(atlas,uv).r;
 pixel=vec4(col.rgb,col.a*a);
}
