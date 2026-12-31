#version 300 es
precision highp float;
precision highp sampler2DShadow;
uniform sampler2D grain;
uniform sampler2DShadow shade;
uniform vec4 eye,camRight,camUp,sun,weather;
in vec2 uv;
in vec3 xyz,projected;
in vec4 color;
flat in vec4 state;
flat in float floorLevel;
out vec4 pixel;
float turbulence(vec2 q,float layer){
 vec2 seed=vec2(state.y*.137,state.y*.317);
 vec2 drift=vec2(.11,-.19)*state.z;
 float a=textureLod(grain,q*.028+seed+drift+layer*.071,1.7).r;
 float b=textureLod(grain,q*.083-seed+drift-layer*.093,1.1).r;
 return clamp(.16+.85*a+.42*b,0.,1.);
}
float lobe(vec2 q,vec2 center,vec2 scale){
 float r2=dot((q-center)/scale,(q-center)/scale);
 return sqrt(max(0.,1.-r2))*(1.-smoothstep(.32,1.,r2));
}
void main(){
 int k=int(state.x+.5);
 float alpha=0.;
 vec3 c=color.rgb;
 float day=clamp(sun.w,.07,1.);
 float over=weather.z;
 float sh=1.;
 if(all(greaterThan(projected,vec3(0.)))&&all(lessThan(projected,vec3(1.)))){
    sh=texture(shade,projected-vec3(0.,0.,.0012));
 }
 if(k==0||k==1||k==2||k==6){
    // Analytic view-ray integration through a soft ellipsoidal cloud. Three
    // density evaluations at distinct ray depths provide internal volume
    // and lighting variation without a costly per-pixel noise march.
    float phaseOffset=sin(state.y*8.73);
    vec2 q=uv;
    float n0=turbulence(q,-.6),n1=turbulence(q,0.),n2=turbulence(q,.6);
    q+=vec2(n0-.5,n2-.5)*.18;
    // Intersecting lobes create a continuously evolving irregular density
    // field instead of discrete hard-edged circular puffs.
    float envelope=lobe(q,vec2(-.08,.04),vec2(.72,.72))*.85;
    envelope+=lobe(q,vec2(.30,.18*phaseOffset),vec2(.57,.63))*.61;
    envelope+=lobe(q,vec2(-.30,-.16*phaseOffset),vec2(.56,.57))*.52;
    if(envelope<.004)discard;
    float density=(n0+2.*n1+n2)*.25;
    float grounded=smoothstep(.015,.17,xyz.y-floorLevel);
    float optical=envelope*density*(1.1-.25*state.z)*color.a*grounded;
    alpha=1.-exp(-optical*1.72);
    vec3 L=normalize(sun.xyz);
    vec3 V=normalize(eye.xyz-xyz);
    vec2 projectedSun=vec2(dot(L,camRight.xyz),dot(L,camUp.xyz));
    float lit=clamp(.58+.34*dot(uv,projectedSun)+.15*(n0-n2),.22,1.0);
    float phase=.75+.25*pow(max(0.,dot(-V,L)),3.);
    vec3 ambient=mix(vec3(.25,.30,.39),vec3(.65,.71,.78),day);
    vec3 direct=vec3(1.,.91,.77)*(day*(1.-over*.72)*(.25+.20*phase)*sh)*lit;
    c*=ambient+direct;
    if(k==1)c*=.93+.10*n1;
    if(k==2){c=mix(c,vec3(.79,.85,.88),.18*day*lit);alpha*=.78;}
 }else if(k==4||k==3||k==8){
    // Thin tapered liquid streak, highlight strongest near the leading end.
    float across=1.-smoothstep(.12,.96,abs(uv.x));
    float tail=smoothstep(-1.,-.58,uv.y)*(1.-smoothstep(.58,1.,uv.y));
    float core=(.60+.40*smoothstep(-.75,.65,uv.y));
    alpha=color.a*across*tail*core;
    vec3 L=normalize(sun.xyz);vec3 V=normalize(eye.xyz-xyz);
    float gleam=.55+.45*pow(max(0.,dot(V,L)),4.);
    float brightness=.37+.48*day+.23*gleam*sh;
    c*=brightness;
    if(k==4){alpha*=.92; c*=.91+.09*day;}
 }else if(k==5){
    float edge=1.-smoothstep(.70,1.,max(abs(uv.x),abs(uv.y)+abs(uv.x)*.35));
    alpha=color.a*edge;c*=.65+day*.25*sh+.12*uv.y;
 }else{
    float r2=dot(uv,uv);
    alpha=color.a*(1.-smoothstep(.12,1.,r2));c*=.60+.40*day;
 }
 if(alpha<.0015)discard;
 // Premultiplied RGB with ONE/ONE_MINUS_SRC_ALPHA, no depth writes.
 pixel=vec4(c*alpha,alpha);
}
