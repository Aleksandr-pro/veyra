#version 300 es
layout(location=0) in vec3 pos;
layout(location=1) in vec4 norm;
layout(location=2) in vec4 col;
out vec3 leaf;
out vec2 canopyUV;
flat out highp int materialId;
uniform mat4 light;
void main(){
 canopyUV=col.rg;leaf=vec3(norm.xy,col.a); materialId=int(col.a*255.+.5);
 gl_Position=light*vec4(pos,1.);
}
