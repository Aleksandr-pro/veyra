#version 300 es
precision highp float;
in vec3 xyz;
in vec2 swell;
in vec4 projected;
uniform vec4 eye,sun,params,bedOffset,winterBedInfo,winterWeather;
uniform sampler2D waves,depthMap,surfaceView,skyMap,winterBed,winterPanorama;
out vec4 pixel;
void main(){
 vec3 V=eye.xyz-xyz;
 float dist=length(V);
 V/=max(.01,dist);
 vec2 q=xyz.xz;
 vec2 uv=(q+bedOffset.xy)*params.zw;
 float shore=textureLod(depthMap,uv,0.).r;
 float depth=mix(6.,6.-shore*12.+xyz.y,1.-smoothstep(.486,.499,max(abs(uv.x-.5),abs(uv.y-.5))));
 vec2 winterUV=(q+winterBedInfo.xy)*winterBedInfo.zw;
 if(winterUV.x>0.&&winterUV.y>0.&&winterUV.x<1.&&winterUV.y<1.){
    float s=textureLod(winterBed,winterUV,0.).r;
    depth=mix(6.,6.-s*12.+xyz.y,1.-smoothstep(.486,.499,max(abs(winterUV.x-.5),abs(winterUV.y-.5))));
 }
 vec2 time=vec2(eye.w*.032,eye.w*.012);
 vec3 a=texture(waves,q*vec2(.020,.013)+time,-.55).rgb-.5;
 vec3 b=texture(waves,mat2(.043,.027,-.027,.043)*q-time*.91,-.45).rgb-.5;
 vec3 fine=texture(waves,q*.16+time*1.61,-.25).rgb-.5;
 // Rotate slope vectors back to the common world basis before combining.
 vec2 slope=swell+a.rg*vec2(.23,.158)+mat2(.846,-.533,.533,.846)*b.rg*.156+fine.rg*.076;
 vec3 N=normalize(vec3(slope.x,1.,slope.y));
 vec3 R=reflect(-V,N);
 float nv=clamp(dot(N,V),0.,1.);
 float fresnel=.022+.978*pow(1.-nv,5.);
 vec3 tint=mix(vec3(.067,.486,.455),vec3(.02,.232,.302),smoothstep(.05,5.9,depth));
 vec2 st=vec2(.522+atan(R.x,-R.z)*.159155,.5-asin(clamp(R.y,.012,1.))*.31831);
 vec3 sky=mix(textureLod(skyMap,st,2.2).rgb,textureLod(winterPanorama,st,2.2).rgb,winterWeather.x);
 tint*=mix(vec3(1.),vec3(.42,.42,.61),params.x);
 sky=mix(sky,sky*vec3(.48,.38,.535)+vec3(.34,.084,.035)*pow(max(dot(R,sun.xyz),0.),6.),params.x);
 vec3 env=sky;
 if(params.y>.5){
    vec2 p=projected.xy/max(.001,projected.w)*.5+.5;
    vec2 at=p+vec2(dot(slope,vec2(V.z,-V.x)),dot(slope,V.xz))*vec2(.05,.095);
    float edge=max(abs(at.x-.5),abs(at.y-.5));
    vec3 reflected=texture(surfaceView,clamp(at,.001,.999)).rgb;
    env=mix(sky,reflected,(1.-smoothstep(.45,.505,edge))*(1.-smoothstep(winterWeather.z*(210./410.),winterWeather.z,dist)));
 }
 vec3 c=mix(tint,env,.105+.795*fresnel);
 vec3 H=normalize(V+sun.xyz);
 float glitter=clamp(dot(N,H),0.,1.);
 float glint=pow(glitter,1600.)*2.6+pow(glitter,183.)*.185;
 c+=mix(vec3(1.,.839,.608),vec3(1.,.38,.14),params.x)*glint;
 float tide=sin(depth*4.5+eye.w*2.1+a.b*2.);
 float froth=1.-smoothstep(.23,1.9,depth-.52*tide+.75*b.b);
 froth*=smoothstep(-.28,.34,.72*a.b+fine.b+b.b+.15*tide);
 c=mix(c,mix(vec3(.89,.95,.92),vec3(.51,.46,.555),params.x),froth*.9);
 float haze=1.-exp(-dist*.00097);
 c=mix(c,mix(vec3(.71,.79,.88),vec3(.275,.25,.39),params.x),haze);
 vec3 polar=mix(c*vec3(.73,.88,1.02),vec3(.69,.77,.84),1.-exp(-dist*(.0012+.009*winterWeather.y*winterWeather.y)));
 c=mix(c,polar,winterWeather.x);
 pixel=vec4(c,0.);
}
