#version 300 es
precision highp float;
in vec2 uv;
out vec4 pixel;
uniform vec4 eye,sun,dynamics,winterWeather;
uniform mat4 inv_vp;
uniform sampler2D panorama,winterPanorama;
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
 vec3 winterPhoto=textureLod(winterPanorama,st,1.1).rgb;
 // The HDR forest supplies the lighting/reflections, not a painted
 // forest canopy overhead. Use its luminance to modulate an overcast sky.
 float cloudLight=smoothstep(.16,.88,dot(winterPhoto,vec3(.299,.587,.114)));
 vec3 overcast=mix(vec3(.71,.75,.79),vec3(.87,.89,.92),.32+.53*cloudLight);
 vec3 polar=mix(vec3(.84,.86,.88),overcast,smoothstep(.02,.38,h));
 polar=mix(polar,vec3(.72,.77,.83)+cloud*.045,winterWeather.y*.87);
 sky=mix(sky,polar,winterWeather.x);
 pixel=vec4(sky,smoothstep(.956,1.,at)*(1.-winterWeather.x*.88));
}
