#version 300 es
precision highp float;
precision highp sampler2DArray;
precision highp sampler2DShadow;
in vec3 xyz,n,localPos,base;
in vec2 uv;
flat in int materialId;
uniform vec4 eye,sun,climate,weather,state,clip,grime,garage;
uniform mat4 light;
uniform sampler2D grain,panorama,winterSky,pbrMap;
uniform sampler2DArray atlas;
uniform sampler2DShadow shade;
out vec4 pixel;
vec3 env(vec3 r,float day,float over,float gold){
 vec2 t=vec2(.522+atan(r.x,-r.z)*.159155,.5-asin(clamp(r.y,-1.,1.))*.31831);
 vec3 c=textureLod(panorama,t,1.25).rgb;
 c*=mix(vec3(.48,.47,.48),vec3(1.),smoothstep(-.28,.13,r.y));
 c=mix(vec3(.024,.034,.06),c,day);
 c=mix(c,vec3(.36,.42,.49)*(.25+.75*day),over*.52);
 c+=vec3(1.,.65,.34)*pow(max(dot(r,sun.xyz),0.),96.)*.95*day*(1.-over);
 if(weather.x>.001)c=mix(c,textureLod(winterSky,t,1.4).rgb,weather.x*.89);
 return c;
}
float shadow(vec3 N){
 vec3 p=(light*vec4(xyz+N*.045,1.)).xyz*.5+.5;
 float edge=max(abs(p.x-.5),abs(p.y-.5));if(edge>.499||p.z<0.||p.z>1.)return 1.;
 p.z-=.00068+.00045*(1.-max(0.,dot(N,sun.xyz)));
 float a=texture(shade,p);
 if(sun.w>1.5)a=(a+textureOffset(shade,p,ivec2(1,0))+textureOffset(shade,p,ivec2(-1,0))+textureOffset(shade,p,ivec2(0,1))+textureOffset(shade,p,ivec2(0,-1)))*.2;
 return mix(a,1.,smoothstep(.425,.5,edge));
}
void main(){
 int m=materialId;if(state.x==1.&&dot(clip,vec4(xyz,1.))<.003)discard;
 if(state.x==3.&&dot(clip,vec4(xyz,1.))<.012)discard;
 vec3 N=normalize(n),V=normalize(eye.xyz-xyz);if(dot(N,V)<0.)N=-N;
 vec3 L=normalize(sun.xyz);float day=climate.x,gold=climate.y,over=climate.z;
 float dusk=clamp((1.-day)*1.6+over*.18+gold*.40,0.,1.);
 vec3 albedo=base;float rough=.48,metal=.1,coat=0.;vec3 emission=vec3(0.);
 if(m==153||m==155){
  vec4 col=texture(atlas,vec3(uv,1.));vec4 pbr=texture(pbrMap,uv);
  float paint=m==153?col.a:0.;
  // Original artist's PBR maps. Source tangent normal uses unflipped V.
  vec3 dp1=dFdx(xyz),dp2=dFdy(xyz);vec2 du1=dFdx(uv),du2=dFdy(uv);
  vec3 T=dp1*du2.y-dp2*du1.y;vec3 B=dp2*du1.x-dp1*du2.x;float det=du1.x*du2.y-du1.y*du2.x;
  if(abs(det)>.00000001&&dot(T,T)>1e-12&&dot(B,B)>1e-12){
   T=normalize(T*sign(det));T=normalize(T-N*dot(T,N));B=normalize(B*sign(det));B=normalize(B-N*dot(B,N));
   vec2 xy=(pbr.rg*2.-1.)*vec2(.63,-.63);
   N=normalize(T*xy.x+B*xy.y+N*sqrt(max(.12,1.-dot(xy,xy))));
  }
  float val=dot(col.rgb,vec3(.22,.68,.10));
  vec3 mineral=vec3(.16,.205,.270)*clamp(val/.85,.48,1.35);
  albedo=mix(col.rgb,mineral,paint*.96);
  rough=mix(clamp(pbr.b,.11,.91),.145,paint);metal=mix(pbr.a,.15,paint);coat=paint;
  float front=step(1.59,-localPos.z)*step(.38,localPos.y)*step(localPos.y,1.19);
  float rear=step(1.60,localPos.z)*step(.38,localPos.y)*step(localPos.y,1.27);
  float white=smoothstep(.48,.84,val)*(1.-paint)*step(.32,abs(localPos.x));
  float red=smoothstep(.09,.28,col.r-max(col.g,col.b))*smoothstep(.20,.53,col.r);
  float optic=step(.595,uv.x)*step(uv.x,.770)*step(.163,uv.y)*step(uv.y,.25)*front;
  emission+=col.rgb*front*white*(.2+1.65*dusk);
  emission+=col.rgb*optic*(.25+.6*smoothstep(.23,.65,val));
  emission+=vec3(1.,.075,.018)*rear*red*(.18+.9*dusk+2.0*state.y);
  if(optic>.5){rough=.13;coat=.35;}
 }else if(m==142){
  albedo=vec3(.023,.038,.053);rough=.075;metal=.05;coat=.97;
 }else if(m==160){
  float g=texture(grain,localPos.yz*32.+localPos.x*5.).r;
  albedo=base*(.70+.42*g);rough=.85;metal=0.;
 }else if(m==161||m==162){rough=m==162?.55:.22;metal=m==162?.48:.76;coat=m==162?0.:.10;}
 else if(m==163){rough=.28;metal=.1;coat=.35;}
 float dirtAmount=dot(grime,vec4(.25))*(1.-smoothstep(.15,.70,localPos.y));
 albedo=mix(albedo,vec3(.29,.25,.18),dirtAmount*.46);rough=mix(rough,.75,dirtAmount*.45);
 float wet=weather.z;rough=mix(rough,max(.075,rough*.65),wet*.55);
 if(weather.x>.2){float snow=grime.w*weather.x*smoothstep(.05,.6,N.y);albedo=mix(albedo,vec3(.79,.86,.90),snow*.7);}
 vec3 H=normalize(L+V);float nl=max(0.,dot(N,L)),nv=max(.001,abs(dot(N,V))),nh=max(0.,dot(N,H));
 float r=max(.055,rough*rough),a2=r*r;float d=nh*nh*(a2-1.)+1.;
 float D=a2/(3.14159*d*d+.00001);
 float k=.125*(1.+rough)*(1.+rough);float G=nv/(nv*(1.-k)+k)*nl/(nl*(1.-k)+k);
 vec3 f0=mix(vec3(.038),albedo,metal);vec3 F=f0+(1.-f0)*pow(1.-max(0.,dot(H,V)),5.);
 vec3 tint=mix(vec3(1.,.97,.90),vec3(1.,.65,.38),gold);float direct=day*(1.-over*.85)*shadow(N);
 vec3 ambient=mix(vec3(.12,.17,.26),vec3(.51,.58,.66),day)*(.77+.22*N.y);
 vec3 c=albedo*(ambient+nl*direct*tint*.82)*(1.-metal*.25)+min(vec3(2.),D*G*F/max(.045,4.*nv))*direct*tint;
 vec3 R=reflect(-V,N);vec3 e=env(R,day,over,gold);
 float fres=.045+.955*pow(1.-nv,5.);
 c=mix(c,e,coat*(.18+.55*fres));
 if(m==142)c=mix(c,e,.33+.34*fres);c+=e*metal*(.12+.25*fres);
 vec3 gp=xyz-garage.xyz;bool inside=abs(gp.x)<6.9&&abs(gp.z)<8.8&&gp.y>-.02&&gp.y<5.6;
 if(inside){
  float bz=-6.6+clamp(floor((gp.z+8.8)/4.4),0.,3.)*4.4;
  vec3 a=vec3(clamp(gp.x,-4.8,-1.2),3.84,bz)-gp,b=vec3(clamp(gp.x,1.8,5.4),3.84,bz)-gp;
  float la=1./(1.+.15*dot(a,a)),lb=1./(1.+.15*dot(b,b));
  float highlights=pow(max(0.,dot(normalize(normalize(a)+V),N)),65.)*la+pow(max(0.,dot(normalize(normalize(b)+V),N)),65.)*lb;
  c=albedo*(vec3(.30,.33,.37)+vec3(.88,.92,1.)*(la*max(.1,dot(N,normalize(a)))+lb*max(.1,dot(N,normalize(b)))))+vec3(.9,.96,1.)*highlights*(.18+coat*.8+metal*.25)+e*fres*coat*.11;
  // In the workshop, intersect the reflected ray with the actual overhead
  // strips; roof and glass acquire long luminous reflections (not baked).
  if(R.y>.025){
    vec3 rp=gp+R*(3.84-gp.y)/R.y;
    float dz=abs(rp.z-(-6.6+clamp(floor((rp.z+8.8)/4.4),0.,3.)*4.4));
    float dx=min(abs(rp.x+3.),abs(rp.x-3.6));
    float bar=(1.-smoothstep(1.75,1.92,dx))*(1.-smoothstep(.055,.14,dz));
    c+=vec3(.89,.95,1.)*bar*(coat*.37+metal*.24);
  }
 }
 c+=emission;
 float dist=distance(eye.xyz,xyz);vec3 haze=mix(vec3(.12,.19,.28),vec3(.71,.80,.88),day);
 c=mix(c,haze,1.-exp(-max(0.,dist-12.)*(.0007+.0016*over)));
 pixel=vec4(max(vec3(0.),c),0.);
}
