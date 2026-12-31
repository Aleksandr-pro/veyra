#version 300 es
precision highp float;
layout(location=0) in vec4 center;
layout(location=1) in vec4 axis;
layout(location=2) in vec4 pigment;
layout(location=3) in vec4 info;
uniform mat4 vp,light;
uniform vec4 eye,camRight,camUp,sun,weather;
out vec2 uv;
out vec3 xyz,projected;
out vec4 color;
flat out vec4 state;
flat out float floorLevel;
const vec2 corners[6]=vec2[6](vec2(-1,-1),vec2(1,-1),vec2(1,1),vec2(-1,-1),vec2(1,1),vec2(-1,1));
void main(){
 vec2 q=corners[gl_VertexID%6];
 int kind=int(info.x+.5);
 vec3 R=camRight.xyz,U=camUp.xyz;
 float radius=center.w;float height=radius*info.w;
 if(kind==3||kind==4||kind==7||kind==8){
    // World-space trajectory projected into the view plane. A moving rain
    // drop is a thin streak, not a screen-space decorative overlay.
    vec2 v=vec2(dot(axis.xyz,R),dot(axis.xyz,U));
    vec2 t=length(v)>0.001?normalize(v):vec2(0.,-1.);
    vec3 oldR=R;R=oldR*t.y-U*t.x;U=oldR*t.x+U*t.y;
    float fraction=length(v)/max(length(axis.xyz),.001);
    height=max(radius,axis.w*clamp(fraction,.22,1.));
    // Small highlights remain visible across pixels without a thick line.
    float distanceToEye=length(center.xyz-eye.xyz);
    radius=max(radius,min(.014,distanceToEye*.00052));
 }else if(kind==5){
    float a=info.y*6.283+info.z*5.1;
    vec3 oldR=R;R=oldR*cos(a)+U*sin(a);U=U*cos(a)-oldR*sin(a);
    height=radius*.75;
 }else{
    // Slowly rotating ellipsoidal cloud instead of repeating fixed circles.
    float a=.32*sin(info.y*2.1+info.z*1.3);
    vec3 oldR=R;R=oldR*cos(a)+U*sin(a);U=U*cos(a)-oldR*sin(a);
 }
 vec3 p=center.xyz+R*q.x*radius+U*q.y*height;
 gl_Position=vp*vec4(p,1.);
 xyz=p;uv=q;color=pigment;state=info;floorLevel=axis.w;
 projected=(light*vec4(p,1.)).xyz*.5+.5;
}
