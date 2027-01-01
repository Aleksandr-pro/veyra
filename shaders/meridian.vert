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
 if((matID>=153&&matID<=155)||matID==228){
    vec3 e=floor(col.rgb*255.+.5);
    vehicleUV=(e.rg*16.+vec2(floor(e.b/16.),mod(e.b,16.)))/4095.;
 }

 if(instance.x>1.5){
   vec4 pose=trafficPose[gl_InstanceID],motion=trafficMotion[gl_InstanceID];
   vehicleSignal=motion;
   if(((matID>=145&&matID<=147)||matID==154||matID==235||matID==236)&&abs(motion.x)>.00001){
       float ax=pos.z>=0.?wheelGeom.x:wheelGeom.z;
       float hy=pos.z>=0.?wheelGeom.y:wheelGeom.w;
       float a=motion.x;mat2 roll=mat2(cos(a),sin(a),-sin(a),cos(a));
       xyz.yz=roll*(pos.yz-vec2(hy,ax))+vec2(hy,ax);
       n.yz=roll*n.yz;
   }
   // Original front wheel mesh, actual 1.185 m hub offset and 6.0795 m
   // wheelbase. Ackermann inner/outer correction; source mesh unchanged.
   if((matID==235||matID==236)&&pos.z>0.&&abs(pose.w)>.0001){
       float side=sign(pos.x);
       float k=tan(pose.w)/6.07952;
       float steer=atan(k*6.07952/(1.-side*1.185*k));
       vec2 hub=vec2(side*1.185,wheelGeom.x);
       mat2 angle=mat2(cos(steer),-sin(steer),sin(steer),cos(steer));
       xyz.xz=angle*(xyz.xz-hub)+hub;n.xz=angle*n.xz;
   }
   // KurtisMedia's four actual source door leaves and glazing share their
   // original pivots. Encoded in the otherwise unused bus normal byte.
   if((matID==219||(matID>=225&&matID<=236))&&motion.w>.001){
       int leaf=int(floor(norm.w*127.+.5));
       if(leaf>=1&&leaf<=4){
          vec2 h=vec2(1.223474,leaf==1?5.237533:leaf==2?4.425513:leaf==3?.768598:-.043422);
          float a=(leaf==1||leaf==3?-1.:1.)*motion.w*1.48;
          mat2 hinge=mat2(cos(a),sin(a),-sin(a),cos(a));
          xyz.xz=hinge*(xyz.xz-h)+h-vec2(.10*motion.w,0.);
          n.xz=hinge*n.xz;
       }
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
