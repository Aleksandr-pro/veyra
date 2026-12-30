#version 300 es
layout(location=0) in vec3 pos;
layout(location=1) in vec4 norm;
layout(location=2) in vec4 col;
out vec3 leaf;
out vec2 canopyUV;
flat out highp int materialId;
uniform mat4 light;
uniform int trafficBatch;
uniform vec4 trafficPose[24];
void main(){
 canopyUV=col.rg;leaf=vec3(norm.xy,col.a); materialId=int(col.a*255.+.5);
 vec3 p=pos;
 if(trafficBatch!=0){vec4 t=trafficPose[gl_InstanceID];float s=sin(t.z),c=cos(t.z);p.xz=mat2(c,s,s,-c)*p.xz+t.xy;p.y+=6.;}
 gl_Position=light*vec4(p,1.);
}
