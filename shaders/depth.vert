#version 300 es
layout(location=0) in vec3 pos;
layout(location=1) in vec4 norm;
layout(location=2) in vec4 col;
out vec3 leaf;
uniform mat4 light;
void main(){
 leaf=vec3(norm.xy,col.a);
 gl_Position=light*vec4(pos,1.);
}
