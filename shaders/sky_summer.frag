#version 300 es
precision highp float;
in vec2 uv;
out vec4 pixel;
uniform vec4 eye,sun,dynamics;
uniform mat4 inv_vp;
uniform vec4 urbanSky;
uniform sampler2D panorama;
void main(){
 vec4 p=inv_vp*vec4(uv*2.-1.,0.,1.);
 vec3 d=normalize(p.xyz/p.w-eye.xyz);
 float at=clamp(dot(sun.xyz,d),0.,1.);
 float h=max(d.y,0.);
 vec2 st=vec2(.522+atan(d.x,-d.z)*.159155,.5-asin(clamp(h,0.,1.))*.31831);
 vec3 photo=textureLod(panorama,st,0.).rgb;
 float cloud=smoothstep(.28,.92,dot(photo,vec3(.3,.6,.1)));
 vec3 sky=mix(vec3(.85,.82,.78),photo,smoothstep(0.,.055,h));
 sky*=vec3(.98,1.,1.04);
 sky+=vec3(1.,.64,.27)*(.15*pow(at,12.)+.29*pow(at,188.)+.6*pow(at,1600.));
 if(dynamics.y>.5){
    vec3 twilight=mix(vec3(.36,.325,.42),vec3(.04,.085,.185),smoothstep(.01,.48,h));
    vec3 clouds=mix(vec3(.2,.208,.31),vec3(.84,.399,.224),pow(at,6.))*cloud;
    sky=mix(twilight,clouds,.69*cloud)+photo*.135;
    sky+=vec3(1.,.39,.12)*(.19*pow(at,15.)+.55*pow(at,180.)+.59*pow(at,1500.));
 }
 sky=mix(sky,vec3(1.,.979,.804),smoothstep(.99981,.99988,at));
 if(urbanSky.x>0.){
    float day=urbanSky.y,gold=urbanSky.z,over=urbanSky.w;
    vec2 wind=st+vec2(eye.w*.00042,0.);
    vec3 scan=textureLod(panorama,wind,0.).rgb;
    float mist=smoothstep(.17,.875,dot(scan,vec3(.299,.587,.114)));
    vec3 horizon=mix(mix(vec3(.073,.112,.188),vec3(.72,.823,.918),day),vec3(1.,.65,.406),gold*day*(1.-over))*(1.-over*.29);
    vec3 blue=mix(vec3(.015,.031,.081),mix(vec3(.18,.48,.825),scan,.73),day);
    blue=mix(blue,vec3(.29,.27,.43)*(.35+.65*day),gold*.76);
    vec3 sky2=mix(horizon,blue,smoothstep(-.02,.49,h));
    vec3 clouds=mix(vec3(.065,.094,.153),mix(vec3(1.,.994,.98),vec3(.991,.515,.293),gold),day);
    sky2=mix(sky2,clouds,mist*.71*smoothstep(0.,.12,h));
    sky2=mix(sky2,(.36+.44*mist)*vec3(.71,.8,.91)*(.21+.79*day),over*.81);
    sky2+=vec3(1.,.57,.25)*day*(1.-over)*(.32*pow(at,6.)+.51*pow(at,65.)+.71*pow(at,960.));
    sky2=mix(sky2,vec3(1.,.971,.836),smoothstep(.99983,.9999,at)*day*(1.-over));
    sky=mix(sky,sky2,urbanSky.x);
 }
 pixel=vec4(sky,smoothstep(.956,1.,at));
}
