#version 300 es
layout(location=0) in vec3 pos;
layout(location=1) in vec4 norm;
layout(location=2) in vec4 col;
uniform mat4 vp;
uniform vec4 instance;
uniform vec4 trafficPose[24],trafficMotion[24],wheelGeom;
out vec3 xyz,n,base;
flat out highp int matID;
flat out vec4 vehicleSignal;
void main(){
 xyz=pos;
 n=norm.xyz;
 matID=int(col.a*255.+.5);vehicleSignal=vec4(0.);
 if(instance.x>1.5){
   vec4 pose=trafficPose[gl_InstanceID],motion=trafficMotion[gl_InstanceID];
   vehicleSignal=motion;
   if(matID>=145&&matID<=147&&abs(motion.x)>.00001){
       float ax=sign(pos.z)*wheelGeom.x;
       float a=motion.x;mat2 roll=mat2(cos(a),sin(a),-sin(a),cos(a));
       xyz.yz=roll*(pos.yz-vec2(wheelGeom.y,ax))+vec2(wheelGeom.y,ax);
       n.yz=roll*n.yz;
   }
   float s=sin(pose.z),c=cos(pose.z);
   mat2 rot=mat2(c,s,s,-c);
   xyz.xz=rot*xyz.xz+pose.xy;xyz.y+=6.;n.xz=rot*n.xz;
 } else if(instance.x>0.){
    int i=gl_InstanceID/23;
    xyz+=vec3(100.+((i%2)==0?-.29:.29),6.,-2304.+(instance.y+float(i/2)-1.)*128.+20.+4.*float(gl_InstanceID%23));
 }
 base=col.rgb;
 gl_Position=vp*vec4(xyz,1.);
}
