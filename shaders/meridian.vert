#version 300 es
layout(location=0) in vec3 pos;
layout(location=1) in vec4 norm;
layout(location=2) in vec4 col;
uniform mat4 vp;
uniform vec4 instance;
out vec3 xyz,n,base;
flat out highp int matID;
void main(){
 xyz=pos;
 n=norm.xyz;
 if(instance.x>1.5){
   float s=sin(instance.w),c=cos(instance.w);
   mat2 rot=mat2(c,s,s,-c);
   xyz.xz=rot*pos.xz+instance.yz;xyz.y+=6.;n.xz=rot*n.xz;
 } else if(instance.x>0.){
    int i=gl_InstanceID/23;
    xyz+=vec3(100.+((i%2)==0?-.29:.29),6.,-2304.+(instance.y+float(i/2)-1.)*128.+20.+4.*float(gl_InstanceID%23));
 }
 base=col.rgb;matID=int(col.a*255.+.5);
 gl_Position=vp*vec4(xyz,1.);
}
