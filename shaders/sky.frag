#version 300 es
precision highp float;
in vec2 uv;
out vec4 pixel;
uniform vec4 eye,sun,dynamics;
uniform mat4 inv_vp;
uniform sampler2D grain;
float noise(vec2 x){return texture(grain,x*0.00390625).r;}
void main(){
 vec4 p=inv_vp*vec4(uv*2.-1.,0.,1.);
 vec3 d=normalize(p.xyz/p.w-eye.xyz);
 float at=max(0.,dot(sun.xyz,d));
 float h=sqrt(max(0.,d.y));
 vec3 sky=mix(vec3(1.,.845,.662),vec3(.275,.601,.822),smoothstep(.0,.59,h));
 sky=mix(sky,vec3(.074,.209,.46),smoothstep(.45,1.,h));
 vec2 q=d.xz*6.5/(max(d.y,.01)+.076)+vec2(0.,eye.w*.031);
 float clouds=noise(q)*.55+noise(q*2.1)*.27+noise(q*5.1)*.13+noise(q*13.7)*.05;
 vec3 warm=mix(vec3(.95,.91,.89),vec3(1.,.84,.66),at*at);
 sky=mix(sky,warm,smoothstep(.505,.755,clouds)*smoothstep(.05,.29,d.y)*.79);
 sky+=vec3(1.,.56,.21)*(.33*pow(at,13.)+.53*pow(at,176.)+.8*pow(at,1130.));
 sky=mix(sky,vec3(1.,1.,.934),smoothstep(.99978,.99986,at));
 if(dynamics.y>0.5){
    vec3 twilight=mix(vec3(.93,.414,.348),vec3(.298,.279,.486),smoothstep(.0,.32,h));
    twilight=mix(twilight,vec3(.031,.067,.19),smoothstep(.21,.8,h));
    twilight+=vec3(.037,.128,.22)*(1.-at);
    float edge=smoothstep(.33,.66,clouds);
    vec3 cover=mix(vec3(.46,.225,.35),vec3(.052,.095,.23),smoothstep(.035,.33,d.y));
    sky=mix(twilight,cover,edge*.70);
    sky+=vec3(1.,.345,.14)*(.36*pow(at,19.)+.53*pow(at,185.)+.69*pow(at,1130.));
    sky=mix(sky,vec3(1.,.88,.67),smoothstep(.99968,.9998,at));
 }
 pixel=vec4(sky,smoothstep(.956,1.,at));
}
