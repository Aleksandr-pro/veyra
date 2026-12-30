#version 300 es
precision highp float;
in vec2 uv;
out vec4 pixel;
uniform sampler2D sceneDepth;
uniform vec4 params,pixelSize;
// View-space reconstruction avoids cancellation at the distant island.
float zAt(vec2 p){float d=texture(sceneDepth,p).r;return params.x*2400./max(.0001,2400.-d*(2400.-params.x));}
vec3 pointAt(vec2 p){float z=zAt(p);return vec3((p*2.-1.)*vec2(params.y,1.)*params.z*z,-z);}
void main(){
 vec3 P=pointAt(uv);float z=-P.z;
 if(z>75.){pixel=vec4(1.,1.,0.,1.);return;}
 vec2 t=pixelSize.xy;
 vec3 a=P-pointAt(uv-vec2(t.x,0)),b=pointAt(uv+vec2(t.x,0))-P;
 vec3 c=P-pointAt(uv-vec2(0,t.y)),d=pointAt(uv+vec2(0,t.y))-P;
 vec3 N=normalize(cross(abs(a.z)<abs(b.z)?a:b,abs(c.z)<abs(d.z)?c:d));
 float radius=mix(.55,1.45,smoothstep(3.,24.,z));
 vec2 r=vec2(1./params.y,1.)*(radius/(2.*params.z*z));
 float sum=0.;
 // Rotated spiral with two radii captures contact shade, not broad dark halos.
 float phase=fract(dot(floor(gl_FragCoord.xy),vec2(.75487766,.56984029)))*6.2831853;
 for(int i=0;i<8;i++){
  float angle=float(i)*2.399963+phase;
  vec2 offset=vec2(cos(angle),sin(angle))*r*(.30+.70*float(i+1)/8.);
  vec2 p=uv+offset;
  if(any(lessThan(p,vec2(0.)))||any(greaterThan(p,vec2(1.))))continue;
  vec3 D=pointAt(p)-P;float len=length(D);
  float horizon=max(0.,dot(N,D)/max(len,.001)-.065);
  sum+=horizon*(1.-smoothstep(radius*.55,radius*1.5,len));
 }
 float occ=1.-clamp(sum*.29,0.,.48)*(1.-smoothstep(44.,75.,z))*params.w;
 pixel=vec4(occ,clamp(z/75.,0.,1.),0.,1.);
}
