#version 300 es
precision highp float;
precision highp sampler2DShadow;
uniform sampler2D foliage;
uniform sampler2DShadow shade;
uniform vec4 environment,sunlight;
in vec2 uv;
in vec3 rgb,projected,bladeNormal;
in float level;
flat in float flowers,geometric;
out vec4 pixel;
void main(){
 vec3 c=rgb;
 float tissue;
 if(geometric<.5){
    vec3 mask=texture(foliage,uv,-.53).rgb;
    if(mask.r<.36)discard;
    vec3 accent=mix(vec3(.86,.71,.43),vec3(1.,.97,.84),flowers);
    c=mix(c,accent,mask.b/max(mask.r,.001));
    tissue=.59+1.01*mask.g/max(mask.r,.001);
 }else{
    float vein=1.-smoothstep(.018,.13,abs(uv.x-.5));
    tissue=.72+.36*sqrt(max(0.,1.-pow(uv.x*2.-1.,2.)))+.10*vein;
 }
 float shadow=1.;
 if(all(greaterThan(projected,vec3(0.)))&&all(lessThan(projected,vec3(1.)))){
   shadow=texture(shade,projected-vec3(0.,0.,.0015));
 }
 vec3 N=normalize(bladeNormal);
 vec3 L=normalize(sunlight.xyz);
 float diffuse=abs(dot(N,L));
 float transmitted=pow(max(0.,-dot(N,L)),2.);
 float occlusion=mix(.66,1.,smoothstep(0.,.72,level));
 float day=clamp(sunlight.w,.06,1.);
 vec3 ambient=vec3(.70,.76,.78)*(.36+.64*day);
 vec3 sun=vec3(1.,.89,.64)*shadow*(.23+.41*diffuse+.23*transmitted)*day;
 vec3 outColor=c*tissue*occlusion*(ambient+sun);
 outColor*=mix(vec3(1.),vec3(.74,.83,.89),environment.y*.42);
 pixel=vec4(outColor,0.);
}
