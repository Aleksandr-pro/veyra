#version 300 es
precision highp float;
layout(location=0) in vec3 root;
layout(location=1) in vec4 shape;
layout(location=2) in vec4 tint;
uniform mat4 vp,light;
uniform vec4 eye,car,environment,sunlight;
out vec2 uv;
out vec3 rgb,projected,bladeNormal;
out float level;
flat out float flowers,geometric;
const vec2 corners[6]=vec2[6](vec2(-1,0),vec2(1,0),vec2(1,1),vec2(-1,0),vec2(1,1),vec2(-1,1));
float noise1(float n){return fract(sin(n*17.713+dot(root.xz,vec2(12.13,9.17)))*43758.54);}
void main(){
 int id=gl_VertexID;
 vec2 a=corners[id%6];
 float d=distance(root,eye.xyz);
 float fade=1.-smoothstep(environment.x*.78,environment.x,d);
 float wet=environment.y;
 float angle=shape.z*3.141593;
 float height=tint.a*1.342;
 float lawn=1.-smoothstep(440.,470.,root.x)*(1.-smoothstep(855.,890.,root.x));
 height*=mix(.57,.78,lawn);
 float kind=floor(shape.w*3.+.5);
 geometric=id>=12?1.:0.;
 vec2 dir=vec2(cos(angle),sin(angle));
 vec2 stepXZ;
 float tip;
 if(id<12){
    angle+=id<6?0.:1.570796;
    dir=vec2(cos(angle),sin(angle));
    stepXZ=(dir*a.x*(.26+height*.49)+vec2(-dir.y,dir.x)*.285)*fade;
    tip=a.y*height*fade;
    uv=vec2((kind+.5+.485*a.x)*.25,.006+.487*a.y);
    level=a.y;
    bladeNormal=normalize(vec3(-dir.y,.38,dir.x));
 }else{
    int b=(id-12)/18,seg=((id-12)%18)/6;
    float idx=float(b);
    // Twelve independent tapering, three-segment leaves. Roots distributed
    // in the tuft; seed shape gives height/azimuth and species.
    float az=angle+idx*2.399963+noise1(idx)*.55;
    dir=vec2(cos(az),sin(az));vec2 side=vec2(-dir.y,dir.x);
    float t=(float(seg)+a.y)/3.;
    float bladeH=height*mix(.38,.89,noise1(idx+10.));
    float width=mix(.0038,.012,noise1(idx+19.))*(1.-t)*(.85+.15*cos(t*3.14));
    vec2 base=dir*sqrt(noise1(idx+27.))*.31;
    float lean=bladeH*mix(.23,.86,noise1(idx+31.));
    stepXZ=base+dir*lean*t*t+side*width*a.x;
    tip=bladeH*t*(1.-.17*t*t);
    uv=vec2(a.x*.5+.5,t);
    level=t;bladeNormal=normalize(vec3(dir.x,.24+.94*t,dir.y));
 }
 vec3 pos=root+vec3(stepXZ.x,dot(stepXZ,shape.xy)+tip,stepXZ.y);
 float gust=sin(dot(root.xz,vec2(.42,.29))-eye.w*1.72)+.43*sin(root.x*.31-root.z*.73-eye.w*2.9);
 pos.xz+=tip*level*vec2(.19,.087)*(.52+gust)*(1.+wet*.23);
 vec2 rel=root.xz-car.xy;
 vec2 right=vec2(-car.w,car.z);
 float along=dot(rel,car.zw),across=dot(rel,right);
 float contact=(1.-smoothstep(.88,1.42,abs(across)))*(1.-smoothstep(2.,2.8,abs(along)));
 pos.y-=tip*contact*.83;
 pos.xz+=tip*contact*(right*clamp(across,-1.,1.)*.61-car.zw*.34);
 gl_Position=vp*vec4(pos,1.);
 projected=(light*vec4(pos+vec3(0.,.079,0.),1.)).xyz*.5+.5;
 rgb=tint.rgb;
 flowers=step(2.5,kind);
}
