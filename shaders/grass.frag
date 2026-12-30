#version 300 es
precision highp float;
precision highp sampler2DShadow;
uniform sampler2D foliage;
uniform sampler2DShadow shade;
uniform vec4 environment;
in vec2 uv;
in vec3 rgb,projected,extra;
in float level;
flat in float flowers;
out vec4 pixel;
void main(){
 vec3 mask=texture(foliage,uv,-.73).rgb;
 if(mask.r<.36)discard;
 float sun=texture(shade,projected-vec3(0.,0.,.0015));
 vec3 accent=mix(vec3(.86,.71,.43),vec3(1.,.97,.84),flowers);
 vec3 c=mix(rgb,accent,mask.b/mask.r);
 c*=.32+1.19*mask.g/mask.r;
 c*=mix(vec3(.63,.66,.59),vec3(1.1,1.08,.92),level);
 c*=vec3(.57,.63,.69)+vec3(.62,.49,.26)*sun*(.62+environment.z*level);
 c*=mix(vec3(1.),vec3(.331,.376,.592),environment.y);
 pixel=vec4(c+extra*(.6+.58*level),0.);
}
