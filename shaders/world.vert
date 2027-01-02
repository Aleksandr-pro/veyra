#version 300 es
precision highp float;
layout(location=0) in vec3 pos;
layout(location=1) in vec4 normal;
layout(location=2) in vec4 color;
uniform mat4 vp, model;
uniform vec4 eye;
out vec3 xyz,n,localPos;
out vec4 base;
flat out highp int materialId;
out float lateral;
out vec2 panelUV;
void main(){
 vec4 p=model*vec4(pos,1.);
 float boatMat=color.a*255.;
 if(abs(boatMat-20.)<.25||(boatMat>199.5&&boatMat<205.5)) p.y+=.13*sin(eye.w*1.36+normal.w*4.);
 float m=color.a*255.; materialId=int(m+.5);
 float limestoneFade=0.;
 if(materialId==96){
    limestoneFade=smoothstep(11.,17.,distance(p.xyz,eye.xyz));
    p.y-=limestoneFade*(max(normal.w,0.)*.08+.008);
 }
 if(m>31.5 && m<35.5){
    float sway=sin(dot(pos.xz,vec2(.39,.26))-eye.w*1.56)+.46*sin(pos.y*.8-eye.w*2.38);
    p.xz+=vec2(.043,.016)*sway*(normal.y+1.);
 }
 gl_Position=vp*p;
 panelUV=normal.wy;
 localPos=pos; lateral=normal.w; xyz=p.xyz; n=mat3(model)*(materialId==96?normalize(mix(normal.xyz,vec3(0.,1.,0.),limestoneFade)):normal.xyz); base=color;
}
