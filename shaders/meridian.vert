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
out vec2 vehicleUV;
out vec3 vehicleLocal;
out vec2 facadeUV;
flat out highp float facadeSeed;
void main(){
 xyz=pos;
 n=norm.xyz;
 matID=int(col.a*255.+.5);vehicleSignal=vec4(0.);
 vehicleUV=vec2(0.);vehicleLocal=pos;
 facadeUV=vec2(0.);facadeSeed=0.;
 if((matID>=157&&matID<=163)||matID==169){
    vec3 e=floor(col.rgb*255.+.5);
    facadeUV=vec2((e.r*256.+e.g)/65535.*128.,pos.y-6.18);
    facadeSeed=floor(norm.w*127.+.5);
 }

 if(matID==171||matID==172)facadeSeed=floor(norm.w*127.+.5);
 // Warehouse face orientation is packed in the existing spare normal byte.
 // Stable world metric UVs remain continuous over the actual steel seams.
 if((matID>=173&&matID<=177)||matID==181){
    facadeSeed=floor(norm.w*127.+.5);
    bool axis=facadeSeed==1.||facadeSeed==3.;
    facadeUV=facadeSeed>=3.? (axis?pos.xz:pos.zx):vec2(axis?pos.x:pos.z,pos.y-6.18);
    if(matID==181)vehicleUV=col.rg;
 }

 // Container fold axis; metric coordinates remain stable across the ribs.
 if(matID==182){
    facadeSeed=floor(norm.w*127.+.5);
    facadeUV=vec2((col.r-.5)*12.1,col.g*2.58);
    vehicleSignal.x=mod(floor(col.b*255.+.5),5.);
 }
 if(matID>=153&&matID<=155){
    vec3 e=floor(col.rgb*255.+.5);
    vehicleUV=(e.rg*16.+vec2(floor(e.b/16.),mod(e.b,16.)))/4095.;
 }

 if(instance.x>1.5){
   vec4 pose=trafficPose[gl_InstanceID],motion=trafficMotion[gl_InstanceID];
   vehicleSignal=motion;
   if(((matID>=145&&matID<=147)||matID==154)&&abs(motion.x)>.00001){
       float ax=pos.z>=0.?wheelGeom.x:wheelGeom.z;
       float hy=pos.z>=0.?wheelGeom.y:wheelGeom.w;
       float a=motion.x;mat2 roll=mat2(cos(a),sin(a),-sin(a),cos(a));
       xyz.yz=roll*(pos.yz-vec2(hy,ax))+vec2(hy,ax);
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
 if(matID==182){
    int palette=int(floor(floor(col.b*255.+.5)/5.));
    if(palette==0)base=vec3(.67,.28,.21);
    else if(palette==1)base=vec3(.18,.46,.59);
    else if(palette==2)base=vec3(.68,.45,.24);
    else if(palette==3)base=vec3(.36,.56,.47);
    else if(palette==4)base=vec3(.86,.83,.76);
    else base=vec3(.31,.38,.48);
 }
 gl_Position=vp*vec4(xyz,1.);
}
