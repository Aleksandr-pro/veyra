#version 300 es
precision highp float;
precision highp sampler2DShadow;
precision highp sampler2DArray;
in vec3 xyz,n,base;
flat in highp int matID;
flat in vec4 vehicleSignal;
in vec2 vehicleUV;
in vec3 vehicleLocal;
in vec2 facadeUV;
flat in highp float facadeSeed;
uniform vec4 carPaint;
out vec4 pixel;
uniform vec4 eye,sun,car,clipPlane,lamps[4],dyn,weather;
uniform vec4 dockLamps[8],craneLamps[4],restaurantLamps[6];
uniform mat4 light,mirroredVP;
uniform sampler2D grain,mirror,pavement,variation,groundMap,panorama,masonry,foliage,streetSigns,canopyAtlas,warehouseRelief;
uniform sampler2DArray scans,normalMap,trafficAtlas,vnrDetail;
uniform sampler2DShadow shade;
// VNR 0.6 baked signed detail, world-locked. Exact neutral at mip 2
// and higher, with explicit footprint-based LOD and distance fade.
vec3 vnrMicro(vec2 coord,float layer,float dist,float fp,float scale){
    float lod=log2(max(1.,fp*128.*scale*.55));
    if(lod>=2.||dist>=60.)return vec3(0.);
    vec3 signal=(textureLod(vnrDetail,vec3(coord,layer),lod).rgb*255.-128.)/127.;
    signal*=1.-smoothstep(1.4,2.,lod);
    signal*=1.-smoothstep(36.,60.,dist);
    return signal*vec3(.055,.055,.16);
}
float hash(vec2 p){
 vec3 q=fract(vec3(p.xyx)*vec3(.1031,.11369,.13787));
 q+=dot(q,q.yzx+19.19);
 return fract((q.x+q.y)*q.z);
}
float mark(float x,float size,float aa){return 1.-smoothstep(size-aa,size+aa,abs(x));}
float roadWidth(float i){
 float u=abs(i);return u<.5?12.:((u==3.||u==5.||u==7.)?9.:6.);
}
// Metrically spaced, filtered paint on the road surface itself.
vec3 lines(vec2 p,float footprint,out float wear){
 vec2 q=p-vec2(100.,-2304.);
 vec2 k=round(q/vec2(144.,128.));
 vec2 d=q-k*vec2(144.,128.);
 vec2 w=vec2(roadWidth(k.x),roadWidth(k.y));
 bool north=abs(d.x)-w.x<abs(d.y)-w.y;
 float lane=north?abs(d.x):abs(d.y),dist=north?abs(d.y):abs(d.x);
 float width=north?w.x:w.y,crossing=north?w.y:w.x;
 float aa=clamp(footprint,.012,.28);
 float block=dist-crossing;
 float away=smoothstep(4.7,5.25,block);
 float stripe=width>10.?4.:4.36;
 float wheel=abs(mod(lane,stripe)-stripe*.5);
 wear=away*(1.-smoothstep(.09,.48,abs(wheel-.83)))*step(lane,width-1.);
 float edge=mark(lane-width+.42,.095,aa);
 float divider=mark(lane-.145,.069,aa)*away;
 float dash=mark(lane-stripe,.082,aa);
 if(width>10.)dash+=mark(lane-stripe*2.,.082,aa);
 float broken=mark(mod(north?q.y:q.x,8.)-4.,1.47,aa);
 float zebra=mark(block-2.26,1.46,aa)*mark(mod(lane+.38,.76)-.38,.205,aa)*step(lane,width-.75);
 float stopLine=mark(block-4.66,.185,aa)*step(.30,lane)*step(lane,width-.65);
 if((north?d.x*d.y:-d.x*d.y)<0.)stopLine=0.;
 float white=max(max(zebra,stopLine),max(edge*smoothstep(.14,.42,block),dash*broken*away*step(7.,width)));
 if(lane>width||abs(xyz.y-6.)>.01||p.y> -1399.)return vec3(0.);
 if(abs(p.y+2496.)<45.&&!north)return vec3(0.);
 return vec3(white,divider,0.)*(1.-smoothstep(.22,.89,footprint));
}
float occlusion(vec3 N){
 vec4 s=light*vec4(xyz+N*.06,1.);
 vec3 q=s.xyz*.5+.5;
 float edge=max(abs(q.x-.5),abs(q.y-.5));
 if(edge>=.5||q.z<0.||q.z>=1.)return 1.;
 q.z-=.00029+.00029*(1.-max(0.,dot(N,sun.xyz)));
 float a=texture(shade,q);
 if(sun.w>1.5)a=(a+textureOffset(shade,q,ivec2(1,0))+textureOffset(shade,q,ivec2(0,1))+textureOffset(shade,q,ivec2(-1,0))+textureOffset(shade,q,ivec2(0,-1)))*.2;
 return mix(a,1.,smoothstep(.425,.5,edge));
}
vec3 horizon(float day,float gold,float over){
 return mix(mix(vec3(.073,.112,.188),vec3(.72,.823,.918),day),vec3(1.,.65,.406),gold*day*(1.-over))*(1.-over*.29);
}
vec3 env(vec3 r,float day,float gold,float over){
 vec2 uv=vec2(.522+atan(r.x,-r.z)*.159155,.5-asin(clamp(r.y,0.,1.))*.31831);
 vec3 photo=textureLod(panorama,uv,2.7).rgb;
 vec3 sky=mix(horizon(day,gold,over),mix(vec3(.024,.04,.094),photo,day),smoothstep(.0,.51,r.y));
 sky=mix(sky,vec3(.37,.43,.50)*(.29+.71*day),over*.67);
 return sky+vec3(1.,.66,.35)*pow(max(0.,dot(r,sun.xyz)),32.)*.59*day*(1.-over);
}
// Bus-only local reflection proxy: cast a stable world-space reflected ray
// onto the near street corridor. This is a filtered environment approximation,
// not a second scene pass or screen-space reflection; it stays coherent as
// the bus moves and avoids repeating black window grids.
vec3 transitEnvironment(vec3 r,float day,float gold,float over,float roughness){
    vec3 reflected=env(r,day,gold,over);
    vec2 grid=(xyz.xz-vec2(100.,-2304.))/vec2(144.,128.);
    vec2 lane=round(grid);
    vec2 d=(grid-lane)*vec2(144.,128.);
    vec2 width=vec2(roadWidth(lane.x),roadWidth(lane.y))+vec2(8.5,8.5);
    vec2 t=(sign(r.xz)*width-d)/(r.xz+sign(r.xz+vec2(.00001))*.0001);
    t=mix(vec2(140.),t,step(vec2(.055),abs(r.xz)));
    float tx=t.x>0.?t.x:140.,tz=t.y>0.?t.y:140.;
    float hit=min(tx,tz);
    float along=tx<tz?xyz.z+r.z*hit:xyz.x+r.x*hit;
    float height=xyz.y-6.+r.y*hit;
    float street=tx<tz?128.:144.;
    float facade=(1.-smoothstep(29.,48.,height))*smoothstep(-.2,2.,height)*(1.-smoothstep(55.,95.,hit));
    float q=fract((along+36.)/street);
    facade*=smoothstep(.08,.16,q)*(1.-smoothstep(.84,.93,q));
    vec2 pane=fract(vec2(along/3.1,height/3.6));
    float edgeWidth=.11+.22*roughness;
    float glass=smoothstep(edgeWidth,.25+edgeWidth,pane.x)*(1.-smoothstep(.75-edgeWidth,.96-edgeWidth,pane.x))
               *smoothstep(.12,.29,pane.y)*(1.-smoothstep(.72,.89,pane.y));
    glass=mix(glass,.48,smoothstep(20.,66.,hit)+roughness*.24);
    float cloudTone=textureLod(variation,vec2(along*.038,height*.075),2.+roughness*3.).r;
    vec3 wallTint=mix(vec3(.39,.405,.41),vec3(.12,.16,.195),clamp(glass,0.,1.))*(.84+.27*cloudTone)*(.21+.79*day);
    wallTint+=vec3(.13,.083,.035)*(1.-day)*glass;
    reflected=mix(reflected,wallTint,facade*(.79-.34*roughness));
    vec3 road=vec3(.115,.123,.13)*(.22+.78*day);
    return mix(reflected,road,smoothstep(.05,.58,-r.y));
}
// Original outlined sans-serif operator marks. Evaluate the stencil
// directly on the folds; antialias the edges in metric space without an
// extra texture, pixel-font staircase, or floating decal geometry.
float cLine(vec2 p,vec2 a,vec2 b){
    vec2 v=b-a;return length(p-a-v*clamp(dot(p-a,v)/dot(v,v),0.,1.));
}
float cRing(vec2 p,vec2 halfSize,float radius){
    vec2 k=abs(p)-halfSize+radius;
    return abs(length(max(k,0.))+min(max(k.x,k.y),0.)-radius);
}
float containerInk(vec2 p,int label,float fp){
    highp uint word=0u;int len=0;
    if(label==1){word=801u;len=3;}
    if(label==2){word=554580u;len=5;}
    if(label==3){word=9032u;len=4;}
    if(label==4){word=689977u;len=5;}
    if(len==0)return 0.;
    vec2 q=vec2(p.x/.82+float(len)*.5,(p.y-1.40)/.48);
    if(q.x<0.||q.x>=float(len)||abs(q.y)>1.21)return 0.;
    highp uint g=(word>>uint(int(floor(q.x))*4))&15u;
    vec2 v=vec2((fract(q.x)-.5)*2.,q.y);
    vec2 tl=vec2(-.65,.85),tr=vec2(.65,.85),bl=vec2(-.65,-.85),br=vec2(.65,-.85);
    float left=cLine(v,tl,bl),right=cLine(v,tr,br);
    float top=cLine(v,tl,tr),bottom=cLine(v,bl,br);
    float mid=cLine(v,vec2(-.65,0.),vec2(.55,0.));
    float dist=9.;
    if(g==1u)dist=min(min(left,right),min(cLine(v,tl,vec2(0.,-.13)),cLine(v,tr,vec2(0.,-.13))));
    else if(g==2u)dist=min(left,cRing(v,vec2(.65,.85),.39));
    else if(g==3u){
        float bowl=cRing(v-vec2(0.,.43),vec2(.65,.42),.30);
        dist=min(left,min(bowl,cLine(v,vec2(-.02,.015),br)));
    }else if(g==4u)dist=cRing(v,vec2(.65,.85),.37);
    else if(g==5u)dist=min(left,min(top,bottom));
    else if(g==6u)dist=min(min(left,mid),min(top,bottom));
    else if(g==7u)dist=min(mid,min(cLine(v,bl,vec2(0.,.85)),cLine(v,br,vec2(0.,.85))));
    else if(g==8u)dist=min(min(left,right),cLine(v,tl,br));
    else if(g==9u)dist=min(top,cLine(v,vec2(0.,.85),vec2(0.,-.85)));
    else if(g==10u)dist=min(min(top,bottom),min(mid,min(cLine(v,tl,vec2(-.65,0.)),cLine(v,vec2(.65,0.),br))));
    float aa=clamp(fp*2.,.012,.25);
    float ink=1.-smoothstep(.13-aa,.13+aa,dist);
    return ink*(1.-smoothstep(.09,.24,fp));
}
int transitGlyph(int ch,int row){
  if(ch==48){const int a[7]=int[7](14,17,19,21,25,17,14);return a[row];}
  if(ch==49){const int a[7]=int[7](4,12,4,4,4,4,14);return a[row];}
  if(ch==50){const int a[7]=int[7](14,17,1,2,4,8,31);return a[row];}
  if(ch==52){const int a[7]=int[7](2,6,10,18,31,2,2);return a[row];}
  if(ch==55){const int a[7]=int[7](31,1,2,4,8,8,8);return a[row];}
  if(ch==80){const int a[7]=int[7](30,17,17,30,16,16,16);return a[row];}
  if(ch==79){const int a[7]=int[7](14,17,17,17,17,17,14);return a[row];}
  if(ch==82){const int a[7]=int[7](30,17,17,30,20,18,17);return a[row];}
  if(ch==84){const int a[7]=int[7](31,4,4,4,4,4,4);return a[row];}
  if(ch==67){const int a[7]=int[7](14,17,16,16,16,17,14);return a[row];}
  if(ch==69){const int a[7]=int[7](31,16,16,30,16,16,31);return a[row];}
  if(ch==77){const int a[7]=int[7](17,27,21,21,17,17,17);return a[row];}
  if(ch==73){const int a[7]=int[7](31,4,4,4,4,4,31);return a[row];}
  if(ch==68){const int a[7]=int[7](30,17,17,17,17,17,30);return a[row];}
  if(ch==78){const int a[7]=int[7](17,25,25,21,19,19,17);return a[row];}
  if(ch==65){const int a[7]=int[7](14,17,17,31,17,17,17);return a[row];}
  if(ch==83){const int a[7]=int[7](14,17,16,14,1,17,14);return a[row];}
  return 0;
}
float transitSign(vec2 uv,int route,bool rear){
    int count=rear?2:(route==1?9:7);
    vec2 q=(uv-vec2(.035,.12))/vec2(.93,.76);
    if(any(lessThan(q,vec2(0.)))||any(greaterThan(q,vec2(1.))))return 0.;
    q.x*=float(count);
    int i=clamp(int(floor(q.x)),0,count-1);
    const int w0[9]=int[9](48,55,32,80,79,82,84,32,32);
    const int w1[9]=int[9](49,50,32,67,69,78,84,82,69);
    const int w2[9]=int[9](50,52,32,69,65,83,84,32,32);
    int ch=route==0?w0[i]:route==1?w1[i]:w2[i];
    vec2 bit=vec2(fract(q.x)*6.,q.y*7.);
    int x=clamp(int(bit.x),0,5),y=clamp(int(bit.y),0,6);
    if(x>=5)return 0.;
    int row=transitGlyph(ch,y);
    float v=float((row>>(4-x))&1);
    vec2 d=abs(fract(bit)-.5);
    return v*(1.-smoothstep(.43,.52,max(d.x,d.y)));
}

float transitOperator(vec3 p,float fp){
    if(abs(p.x)<1.02||p.y<.62||p.y>.84||fp>.065)return 0.;
    // Text on the existing side panels only. Readable from both sides.
    float side=sign(p.x);
    vec2 q=vec2((p.z+1.3)*side/1.96+.5,(.84-p.y)/.22);
    if(q.x<0.||q.x>=1.)return 0.;
    const int title[8]=int[8](77,69,82,73,68,73,65,78);
    float cell=q.x*8.;
    int index=int(floor(cell));
    vec2 bit=vec2(fract(cell)*6.,q.y*7.);
    int x=int(floor(bit.x)),y=clamp(int(floor(bit.y)),0,6);
    if(x>=5)return 0.;
    float on=float((transitGlyph(title[index],y)>>(4-x))&1);
    float aa=clamp(fp*12.,.04,.40);
    return on*(1.-smoothstep(.48-aa,.5+aa,max(abs(fract(bit.x)-.5),abs(fract(bit.y)-.5))))*(1.-smoothstep(.035,.065,fp));
}
void main(){
 int m=matID;
 if(dyn.w==1.&&dot(clipPlane,vec4(xyz,1.))<.015)discard;
 vec3 delta=eye.xyz-xyz;
 float dist=length(delta);
 vec3 V=delta/max(.001,dist),N=normalize(n+vec3(.00001));
 if(dot(N,V)<0.)N=-N;
 vec3 L=sun.xyz;
 float day=weather.x,gold=weather.y,over=weather.z;
 float dusk=clamp((1.-day)*1.6+gold*.42+over*.15,0.,1.);
 vec3 haze=horizon(day,gold,over),albedo=base,emission=vec3(0.);
 if(m==219){
    // Source glass is a real window over the real interior; only its
    // front-facing skin contributes. CityContact does alpha blending
    // and depth-tests without writing depth over the actual seats.
    if(dot(normalize(n+vec3(.00001)),V)<0.)discard;
    float face=clamp(abs(dot(N,V)),0.,1.);
    float fres=pow(1.-face,5.);
    float wetGlass=dyn.y;
    vec3 reflection=transitEnvironment(reflect(-V,N),day,gold,over,mix(.085,.045,wetGlass));
    // Neutral laminated grey automotive glass, translucent at normal
    // incidence, increasingly reflective at grazing incidence.
    float tint=vehicleLocal.z>4.65?.25:.43;
    float alpha=mix(tint+(1.-tint)*.90*fres+.045*wetGlass,.94,smoothstep(77.,112.,dist));
    vec3 coat=mix(vec3(.049,.057,.061)*(.42+.58*day),reflection,.66+.32*fres);
    pixel=vec4(coat,alpha);return;
 }
 if(m==150){
    vec2 q=abs(base.rg-.5)*2.;
    float fall=(1.-smoothstep(.58,1.,q.x))*(1.-smoothstep(.82,1.,q.y));
    float fade=1.-smoothstep(40.,76.,dist);
    pixel=vec4(vec3(.018,.021,.026),fall*fade*(.58+.10*over));return;
 }
 // Alpha clip leaf fragments before lighting/shadow work (same cutout).
 vec4 leafSample=vec4(0.);
 if(m==138){
    leafSample=texture(canopyAtlas,base.rg,-.32);
    if(leafSample.a<mix(.46,.22,smoothstep(22.,180.,dist)))discard;
 }
 if(m==130||m==170){
    float fres=pow(1.-clamp(abs(dot(N,V)),0.,1.),4.);
    vec3 refl=env(reflect(-V,N),day,gold,over);
    float dust=.03+texture(variation,xyz.xz*.137+xyz.y*.17).r*.06;
    float streak=texture(grain,vec2(xyz.x+xyz.z,xyz.y*.17)).r;
    float weathered=dyn.y*streak*.055;
    vec3 color=mix(vec3(.13,.27,.29)*(.5+.5*day),refl,.44+.48*fres);
    float opacity=clamp(.145+fres*.52+dust+weathered,.14,.76);
    if(m==170){
        color=mix(vec3(.12,.19,.21)*(.3+.7*day),refl,.67+.21*fres);
        opacity=clamp(.14+.39*fres+.045*day+weathered,.12,.66);
    }
    pixel=vec4(color,opacity);return;
 }
 float rough=.72,metal=.025,ao=1.,pane=0.,film=0.,coatWeight=0.;
 vec3 coatColor=vec3(0.);
 float tunnel=step(abs(xyz.x-100.),15.)*step(xyz.y,12.33)*(1.-smoothstep(42.,51.,abs(xyz.z+2496.)));
 float wet=dyn.y*(1.-tunnel);
 vec2 uv=xyz.xz;
 bool up=abs(N.y)>.75;
 vec2 wall=up?uv:vec2(dot(uv,normalize(vec2(-N.z,N.x)+.00001)),xyz.y-6.18);
 float fp=clamp(.55*length(fwidth(xyz)),.002,10.);
 float shadeVal=dist<138.?occlusion(N):1.;
 if(m==1){
    vec2 scan=mat2(.964,.266,-.266,.964)*uv*.152+texture(variation,uv*.018).rb*.056;
    vec3 micro=texture(pavement,scan,-.55).rgb;
    vec3 field=texture(variation,uv*.049,-.45).rgb;
    float patches=texture(variation,uv*.012).b;
    float dust=field.r-.389,wear=0.;
    vec3 paint=lines(uv,fp,wear);
    float pool=smoothstep(.29,.75,field.b*.72+.34*patches+.19*dust-.081*wear);
    film=wet*(.29+.71*pool);
    float grit=clamp(1.+1.6*(micro.b-.35)+1.03*dust-.135*wear,.39,1.48);
    vec3 vnr=vnrMicro(scan,0.,dist,fp,.152);
    albedo=vec3(.31,.318,.333)*grit*mix(.96,1.04,patches)*(1.+vnr.z);
    float fleck=.68+.32*smoothstep(.15,.38,micro.b+dust*.29);
    albedo=mix(albedo,vec3(.92,.913,.849)*fleck,paint.x);
    albedo=mix(albedo,vec3(.996,.686,.159)*fleck,paint.y);
    rough=mix(clamp(.69+1.55*(texture(variation,scan).g-.77)+dust,.36,.98),.067,film);
    vec2 relief=(micro.rg-.5)*(.38-.31*film)+.018*(field.gb-.5)+vnr.xy*(1.-.82*film);
    if(weather.w>.01&&dist<45.&&tunnel<.5){
        vec2 ripple=uv*1.28;
        float t=fract(eye.w*2.3+hash(floor(ripple)));
        vec2 r=fract(ripple)-.5;
        relief+=r*sin(length(r)*132.-t*44.)*.17*mark(length(r)-t*.32,.039,.025)*(1.-t)*weather.w;
    }
    N=normalize(N+vec3(relief.x,0.,relief.y));albedo*=1.-.33*film;
    // Soft footprint below the car, in the car's local coordinate system.
    vec2 rel=uv-car.xy;
    float u=dot(rel,car.zw),v=dot(rel,vec2(-car.w,car.z));
    ao*=.31+.69*smoothstep(.76,1.24,length(vec2(u*.417,v*.826)));
 }else if(m>=32&&m<=35){
    vec2 st=(vec2(float(m-32)+.5,1.5)+n.xy*.49)*vec2(.25,.5);
    float mip=clamp(log2(max(.01,length(fwidth(st)*vec2(1024.,512.))))-.65,0.,4.4);
    vec3 mask=textureLod(foliage,st,mip).rgb;
    if(mask.r<.46-.18*smoothstep(26.,142.,dist))discard;
    float lit=mask.g/mask.r;
    albedo=mix(base,vec3(.31,.21,.118),mask.b/mask.r)*(.27+lit*1.48)*(.96+.27*n.y);
    N=normalize(vec3(n.x,.53+n.y,.32)+vec3(.81,.65,-1.13)*(lit-.53));
 }else if(m==138){
    // True alpha-tested leaf sprays; smooth radial normals light the crown
    // as a volume, with softer transmitted light from leaf undersides.
    vec4 leaf=leafSample;
    float tone=base.b;
    vec3 leafTint=mix(vec3(.88,.93,.87),vec3(1.15,.83,.55),smoothstep(.68,.82,tone)*.74);
    albedo=mix(leaf.rgb,vec3(dot(leaf.rgb,vec3(.22,.68,.10))),.12)*leafTint*mix(.84,1.19,tone);
    N=normalize(n+vec3(.0,.11,.0));
    float transmission=pow(max(0.,dot(-L,N)),1.4);
    ao=.70+.25*max(0.,N.y)+.05*leaf.a;
    emission=albedo*day*(1.-over*.73)*transmission*.16;
    rough=mix(.75,.46,wet);metal=0.;
 }else if(m==137){
    vec2 coord=wall*vec2(.83,.61);
    vec3 bark=texture(scans,vec3(coord,12.)).rgb;
    vec3 pbr=texture(normalMap,vec3(coord,12.)).rgb;
    albedo=bark*vec3(.94,.94,.89)*(.79+.30*texture(variation,xyz.xz*.29).r);
    vec2 relief=(pbr.xy*2.-1.)*.34;
    N=normalize(N+vec3(-N.z*relief.x,relief.y,N.x*relief.x));
    rough=mix(pbr.b,.54,wet*.55);ao=.83+.17*smoothstep(6.18,7.3,xyz.y);
 }else if(m==139){
    vec3 mulch=texture(scans,vec3(uv*.71,12.)).rgb;
    albedo=mulch*vec3(.67,.60,.49);rough=.94;ao=.81;
 }else if(m==140){
    albedo*=.75+.25*texture(variation,uv*.44).g;
    N=normalize(N+vec3(0.,1.4,0.));rough=.9;metal=0.;
 }else if(m==171){
    float wood=step(base.b*1.27,base.r)*step(base.g*.94,base.r)*step(base.g,.70);
    vec3 detail=texture(scans,vec3(wall*.57,wood>.5?9.:13.)).rgb;
    albedo=base*(.70+.22*dot(detail,vec3(.22,.68,.10)));
    rough=.82;metal=.0;ao=.78;
    // Whole distinct display rooms share their occupancy and colour of light.
    // Warm interior fill remains clearly darker than exterior daylight.
    float open=step(.19,hash(vec2(facadeSeed,21.3)));
    float tone=hash(vec2(facadeSeed,14.7));
    vec3 bulb=mix(vec3(1.,.69,.42),vec3(.82,.92,1.),tone*.79);
    emission=albedo*mix(.075,mix(.075,.81,open),dusk)*mix(vec3(.93,.97,1.),bulb,dusk);
 }else if(m==172){
    float open=step(.19,hash(vec2(facadeSeed,21.3)));
    float tone=hash(vec2(facadeSeed,14.7));
    vec3 bulb=mix(vec3(1.,.69,.42),vec3(.82,.92,1.),tone*.79);
    albedo=base*.10;
    emission=base*mix(.28,mix(.035,1.43,open),dusk)*mix(vec3(1.),bulb,dusk);
    rough=.43;metal=0.;
 }else if((m>=157&&m<=163)||m==169){
    // Seven architectural facade families. The vertex-local metric grid
    // is shared with native inset window geometry in the lower stories.
    vec2 module=vec2(3.55,3.6),hw=vec2(.427,.310);
    if(m==157){module=vec2(2.64,3.6);hw=vec2(.455,.395);}
    if(m==158){module=vec2(3.05,3.6);hw=vec2(.322,.335);}
    if(m==159){module=vec2(3.50,3.6);hw=vec2(.456,.305);}
    if(m==160){module=vec2(3.20,3.2);hw=vec2(.299,.327);}
    if(m==161){module=vec2(3.50,3.2);hw=vec2(.365,.325);}
    if(m==162){module=vec2(3.80,3.2);hw=vec2(.426,.325);}
    bool home=m>=160&&m<=162,curtain=m==157||m==159,store=m==169;
    if(store){module=vec2(4.55,3.6);hw=vec2(.49,.49);}
    vec2 grid=facadeUV/module;
    vec2 cell=floor(grid),r=fract(grid)-.5;
    float bseed=hash(vec2(facadeSeed,17.83));
    float seed=hash(cell+vec2(facadeSeed*2.91,facadeSeed*.73));
    float floorSeed=hash(vec2(cell.y,facadeSeed));
    float aa=clamp(fp/max(module.x,module.y)*.68,.003,.16);
    float opening=mark(r.x,hw.x,aa)*mark(r.y,hw.y,aa);
    float glassMask=mark(r.x,hw.x-.022,aa)*mark(r.y,hw.y-.023,aa);
    // Mechanical floors and the heavy spandrels of different tower systems.
    float mech=curtain?step(5.5,mod(cell.y,7.+float(m==159))):0.;
    opening*=1.-mech;
    glassMask*=1.-mech;
    if(store){opening=1.;glassMask=1.;}
    float frame=max(0.,opening-glassMask);
    float post=mark(r.x+(home&&seed>.62?.09:0.),curtain?.009:.011,aa)*glassMask;
    float transom=mark(r.y+.15,.009,aa)*glassMask*float(m==157||m==162||m==163);
    float muntin=store?0.:max(post,transom);
    glassMask*=1.-muntin;
    frame=max(frame,muntin);
    float edgeDist=min(hw.x-abs(r.x),hw.y-abs(r.y));
    float recess=smoothstep(.002,.08,edgeDist);
    float windowAO=1.-.22*smoothstep(.0,.08,edgeDist)*(1.-smoothstep(.08,.20,edgeDist));
    float layer=m==160?4.:(m==159?15.:(m==158||m==161||m==163?14.:13.));
    vec2 coord=facadeUV/(layer==13.?1.80:2.06);
    vec3 stone=vec3(.55),bump=vec3(.5,.5,.76);
    vec2 dx=dFdx(coord),dy=dFdy(coord);
    if(glassMask<.96){
        stone=textureGrad(scans,vec3(coord,layer),dx,dy).rgb;
        bump=textureGrad(normalMap,vec3(coord,layer),dx,dy).rgb;
    }
    vec3 vnr=vec3(0.);
    if(glassMask<.05&&(layer==13.||layer==14.)){
        vnr=vnrMicro(coord,layer==13.?2.:3.,dist,fp,layer==13.?1./1.8:1./2.06)*(1.-opening);
    }
    float value=dot(stone,vec3(.22,.68,.10));
    vec3 masonryColor;
    if(m==157)masonryColor=mix(vec3(.20,.31,.36),vec3(.37,.45,.48),bseed)*(0.79+.34*value);
    else if(m==159)masonryColor=stone*vec3(.82,.94,1.07)*(.89+.21*bseed);
    else if(m==160)masonryColor=stone*mix(vec3(1.19,1.02,.92),vec3(.82,.82,.86),bseed*.58);
    else if(m==158)masonryColor=stone*mix(vec3(1.31,1.15,.88),vec3(.89,.99,1.13),bseed);
    else if(m==161)masonryColor=stone*mix(vec3(1.22,1.08,.89),vec3(1.03,1.08,1.12),bseed);
    else if(m==162)masonryColor=stone*mix(vec3(1.25,1.24,1.18),vec3(.86,.97,1.14),bseed);
    else masonryColor=stone*mix(vec3(1.05,1.03,.95),vec3(.72,.83,.89),bseed);
    float joint=mark(r.x+.49,.013,aa)+mark(r.y+.49,.013,aa);
    // Stone sill, header and deeper reveals; concrete rain streaks descend
    // under every opening and course. Subtle at speed, legible close.
    float lintel=mark(r.y-hw.y-.032,.027,aa)*mark(r.x,hw.x+.035,aa)*float(!curtain);
    float sill=mark(r.y+hw.y+.034,.026,aa)*mark(r.x,hw.x+.043,aa)*float(!curtain);
    float below=step(r.y,-hw.y)*(1.-smoothstep(.0,.21,-hw.y-r.y));
    float weathering=texture(variation,vec2(facadeUV.x*.47,facadeUV.y*.075)).r;
    masonryColor*=1.-.12*clamp(joint,0.,1.)-.15*below*mark(r.x,hw.x+.04,aa)*weathering;
    masonryColor=mix(masonryColor,masonryColor*1.19,clamp(lintel+sill,0.,1.));
    float fin=mark(r.x+.5,.045,aa)*float(m==158||m==161||m==162)*(1.-glassMask);
    masonryColor*=.94+fin*.13;
    vec3 frameColor=curtain?mix(vec3(.105,.143,.167),vec3(.38,.41,.43),bseed*.74):mix(vec3(.11,.122,.13),vec3(.37,.38,.38),seed*.38);
    albedo=mix(masonryColor,frameColor,frame)*(1.+vnr.z);
    albedo*=1.-opening*.30*(1.-recess);
    vec2 relief=(bump.xy*2.-1.)*.36*(1.-opening)+vnr.xy;
    N=normalize(N+vec3(-N.z*relief.x,relief.y,N.x*relief.x));
    rough=mix(clamp(bump.b,.49,.91),.26,frame);
    metal=0.;ao=windowAO;
    if(glassMask>.001){
        // Virtual room-box ray cast in metres: walls/ceiling/floor behind
        // glass shift with the view. Expensive room detail fades at distance.
        vec3 glassN=normalize(n+vec3(.00001));
        if(dot(glassN,V)<0.)glassN=-glassN;
        float close=1.-smoothstep(34.,160.,dist);
        vec3 roomLight=mix(vec3(.58,.52,.43),vec3(.69,.76,.81),seed);
        vec3 roomSurface=roomLight*.54;
        float lamp=.15;
        if(close>.06&&fp<.82){
        vec3 U=normalize(vec3(glassN.z,0.,-glassN.x)+vec3(.00001));
        vec2 ray=-vec2(dot(V,U),V.y)/(module*max(.20,abs(dot(V,glassN))));
        vec2 safeRay=sign(ray+.00001)*max(abs(ray),vec2(.0001));
        vec2 limits=(sign(safeRay)*vec2(.49,.49)-r)/safeRay;
        float roomDepth=store?6.4:(home?2.85:4.7);
        float travel=min(roomDepth,min(limits.x,limits.y));
        vec2 room=r+ray*travel;
        float sideRoom=1.-step(roomDepth-.015,travel);
        float ceiling=sideRoom*step(limits.y,limits.x)*step(0.,ray.y);
        float floorRoom=sideRoom*step(limits.y,limits.x)*step(ray.y,0.);
        roomSurface=roomLight*(.34+.33*(1.-floorRoom)-.16*sideRoom);
        lamp=mark(room.x+(seed-.5)*.12,.19,.012)*mark(room.y-.425,.044,.012)*ceiling;
        float blindOn=store?0.:step(home?.46:.61,seed);
        float blindLevel=.25+(seed-.5)*.55;
        float shadeBlind=blindOn*smoothstep(blindLevel-.018,blindLevel+.018,r.y);
        float slats=(.88+.12*mark(fract(r.y*23.)-.5,.10,aa))*shadeBlind;
        float curtainSide=home?step(.50,seed)*smoothstep(.22,.38,abs(room.x)):0.;
        float furniture=home?mark(room.y+.285,.068,.028)*mark(room.x+(seed-.5)*.24,.22,.025):
            mark(room.y+.305,.045,.023)*mark(room.x,.34,.022);
        float screen=mark(room.x-.15+seed*.18,.064,.023)*mark(room.y+.075,.095,.026)*step(.61,seed);
        roomSurface*=1.-close*(furniture*.45+screen*.23);
        if(store){
            // Framed display cases, dark shelving, floor and overhead
            // pendant fixtures appear at virtual depth rather than flat glass.
            float shelves=mark(fract((room.y+.5)*3.)-.5,.071,.018)*step(abs(room.x),.39);
            float merchandise=mark(fract((room.x+.5)*7.)-.5,.19,.031)*mark(room.y+.11,.18,.025);
            float shopLamp=mark(room.x-(seed-.5)*.20,.28,.032)*mark(room.y-.40,.052,.016);
            roomSurface*=1.-close*(.33*shelves+.24*merchandise);
            roomSurface+=vec3(.18,.105,.042)*close*merchandise;
            lamp=max(lamp,shopLamp);
        }
        roomSurface=mix(roomSurface,vec3(.78,.73,.64)*(.78+.22*slats),close*(shadeBlind*.79+curtainSide*.48));
        }
        float occupied=step(store?.18:(home?.60:.47),seed*.72+floorSeed*.28);
        float houseGlow=(occupied*(store?1.10:(home?.74:.83))+.035)*(1.-day*.94);
        houseGlow+=gold*occupied*.23;
        vec3 bulb=mix(vec3(1.,.63,.30),vec3(.66,.84,1.),home?seed*.45:seed*.93);
        vec3 inside=roomSurface*(.17+.69*day)+bulb*houseGlow*(.41+.48*roomSurface+lamp*.69);
        inside=mix(inside,bulb*houseGlow*.71+roomSurface*.38,1.-close);
        // Physically plausible reflection lobe of sky and nearby skyline.
        vec3 R=reflect(-V,glassN);
        vec3 reflected=env(R,day,gold,over);
        float az=atan(R.x,R.z)*7.2;
        float towerH=7.+hash(vec2(floor(az),floor(xyz.x*.014)))*32.;
        float h=xyz.y+R.y*82.;
        float building=1.-smoothstep(towerH-2.6,towerH+2.6,h);
        float reflectedWindows=step(.74,hash(vec2(floor(az*3.),floor(h*.28))))*
            mark(fract(h*.28)-.5,.32,.08);
        reflected=mix(reflected,reflected*vec3(.58,.67,.73)+vec3(.23,.14,.065)*dusk*reflectedWindows,building*.73);
        reflected=mix(reflected,vec3(.13,.16,.18)*(.25+.75*day),smoothstep(.0,.50,-R.y));
        vec3 glassTint=mix(vec3(.58,.78,.90),vec3(.86,.82,.68),bseed);
        if(m==159)glassTint*=vec3(.78,.90,1.03);
        if(home)glassTint=mix(glassTint,vec3(.82,.90,.95),.42);
        float fres=pow(1.-abs(dot(glassN,V)),4.);
        float reflection=clamp((store?.15:.22)+(store?.39:.48)*day+.31*fres+.10*wet,.16,.87);
        vec3 glazing=mix(inside,reflected*glassTint,reflection);
        glazing*=store?(.86+.09*seed):(.70+.26*seed+.10*recess);
        emission=glazing*glassMask;
        albedo*=1.-glassMask*.94;
        rough=mix(rough,.18,glassMask);
    }
 }else if((m>=173&&m<=176)||m==181){
    // Industrial scanned PBR: physically sized steel rolls, sectional
    // shutter and precast concrete. No change to the main city materials.
    float layer=m==173?16.:(m==174?17.:(m==175?2.:(m==181?6.:18.)));
    float scale=m==173?1.80:(m==174?1.90:(m==175?2.20:(m==181?2.0:2.71)));
    vec2 coord=facadeUV/scale;
    bool xAxis=facadeSeed==1.||facadeSeed==3.;
    vec3 tangent=xAxis?vec3(1.,0.,0.):vec3(0.,0.,1.);
    tangent=normalize(tangent-N*dot(tangent,N)+vec3(.000001));
    vec3 bitangent=normalize(cross(N,tangent));
    vec3 desired=facadeSeed>=3.?(xAxis?vec3(0.,0.,1.):vec3(1.,0.,0.)):vec3(0.,1.,0.);
    if(dot(bitangent,desired)<0.)bitangent=-bitangent;
    vec2 ddx=dFdx(coord),ddy=dFdy(coord);
    // Short two-step parallax only at useful viewing distances. Geometry
    // still provides the real recesses and folded sheet joint silhouette.
    float detailed=1.-smoothstep(22.,58.,dist);
    if(m!=175&&m!=181&&detailed>.001){
        float facing=max(.20,abs(dot(N,V)));
        vec2 slope=vec2(dot(V,tangent),dot(V,bitangent))/facing;
        float amp=(m==173?.020:(m==174?.013:.007))*detailed/scale;
        vec3 relief=textureGrad(warehouseRelief,coord,ddx,ddy).rgb;
        float height=m==173?relief.r:(m==174?relief.g:relief.b);
        vec2 next=coord-slope*amp*(height-.5);
        relief=textureGrad(warehouseRelief,next,ddx,ddy).rgb;
        float nextH=m==173?relief.r:(m==174?relief.g:relief.b);
        coord-=slope*amp*((height+nextH)*.5-.5);
    }
    vec3 sampleC=textureGrad(scans,vec3(coord,layer),ddx,ddy).rgb;
    vec3 bump=textureGrad(normalMap,vec3(coord,layer),ddx,ddy).rgb;
    float luminance=dot(sampleC,vec3(.22,.68,.10));
    float stain=texture(variation,vec2(facadeUV.x*.075,facadeUV.y*.13)).r;
    float weathering=texture(variation,vec2(facadeUV.x*.41,facadeUV.y*.038)).b;
    if(m==176||m==181){
        albedo=mix(sampleC,m==181?vec3(.60,.61,.59):base,.28)*(.88+.22*stain);
        if(m==176)albedo*=1.-.21*(1.-smoothstep(.12,1.12,xyz.y-6.18))*(.45+.55*weathering);
        else{
            albedo*=.80+.20*texture(variation,facadeUV*.14).r;
            vec2 joint=abs(fract(facadeUV/vec2(5.2,4.8))-.5);
            float seam=max(mark(joint.x,.006,.004+fp/5.2),mark(joint.y,.006,.004+fp/4.8));
            albedo*=1.-seam*.17;
            film=wet*(.18+.32*weathering);
            // Painted truck guide lines are evaluated on the slab itself.
            // The same antialiasing approach as the existing road markings
            // avoids depth conflict or glitter at shallow camera angles.
            float bayCount=max(1.,floor(base.b*255.+.5));
            float pitch=(facadeSeed==3.?96.:80.)/bayCount;
            float u=(fract(vehicleUV.x*bayCount)-.5)*pitch;
            float t=vehicleUV.y*11.;
            float aa=clamp(max(fwidth(vehicleUV.x)*bayCount*pitch,fwidth(t))*.58,.008,.28);
            float outer=mark(abs(u)-2.82,.0475,aa)*step(.65,t)*step(t,9.55);
            float stop=mark(t-9.495,.055,aa)*step(abs(u),2.82);
            float guide=mark(abs(u)-2.42,.045,aa)*step(.68,t)*step(t,1.92);
            float ink=max(max(outer,stop),guide);
            float worn=.68+.32*texture(variation,facadeUV*.84).r;
            albedo=mix(albedo,vec3(.82,.65,.21)*worn,ink);
        }
        metal=.015;rough=clamp(bump.b,.51,.97);
    }else{
        albedo=base*(.47+1.03*luminance)*(.85+.30*stain);
        albedo+=.30*(sampleC-vec3(luminance));
        if(m==174)albedo=mix(albedo,sampleC*.83,.22);
        if(m==175)albedo=mix(albedo,sampleC*.72,.24);
        // Oxidation and dusty rain runs vary across the actual panels;
        // colors remain mostly intact, not a uniformly rusty building.
        float rust=smoothstep(.64,.9,weathering)*smoothstep(.2,.72,stain);
        albedo=mix(albedo,vec3(.37,.21,.12),rust*(m==174?.27:.14));
        rough=clamp(bump.b,.24,.89);
        metal=m==175?.58:(m==174?.28:.12);
    }
    vec2 bumpXY=(bump.xy*2.-1.)*(m==181?.28:(m==176?.55:(m==175?.35:.68)));
    N=normalize(N+tangent*bumpXY.x+bitangent*bumpXY.y);
    ao=.89+.11*stain;
    albedo*=1.-wet*(m==176||m==181?.18:.10);
    rough=mix(rough,m==176||m==181?.58:.27,wet*(m==175?.69:.35));
    // Subtle warm bounce underneath the actual dock-mounted strip fixture.
    if(m==174){
        float lamp=dusk*(smoothstep(2.8,5.05,xyz.y-6.18))*0.18;
        emission+=albedo*vec3(1.,.76,.42)*lamp;
    }
 }else if(m==182||m==183){
    // Powder-coated steel over actual folded geometry. Reuse the original
    // CC0 rusty metal scan, so no extra GPU texture allocations occur.
    bool axis=mod(facadeSeed,2.)==1.;
    bool roof=facadeSeed==5.||facadeSeed==6.;
    vec2 metric=m==182?(roof?(axis?xyz.xz:xyz.zx):vec2(axis?xyz.x:xyz.z,xyz.y-6.)):wall;
    vec2 tex=metric/1.5;
    vec3 scan=texture(scans,vec3(tex,3.)).rgb;
    vec3 bump=texture(normalMap,vec3(tex,3.)).rgb;
    float grainValue=dot(scan,vec3(.24,.64,.12));
    float field=texture(variation,metric*vec2(.19,.63)).r;
    float streak=texture(variation,metric*vec2(1.63,.12)).b;
    float height=fract((xyz.y-6.+.001)/2.6)*2.6;
    float edge=1.-smoothstep(.07,.53,min(height,2.6-height));
    float rust=smoothstep(.52,.73,grainValue*.62+field*.46+streak*.20)*(.32+.68*edge);
    float fading=.88+.32*field;
    albedo=base*fading*(.78+.45*grainValue);
    albedo=mix(albedo,vec3(.31,.16,.086),rust*(m==182?.55:.64));
    float streakDirt=smoothstep(.53,.85,streak)*(.24+.76*edge);
    albedo*=1.-streakDirt*.29;
    float oxidation=smoothstep(.55,.80,field*.52+streak*.48);
    albedo=mix(albedo,vec3(.45,.28,.16),oxidation*.16);
    vec3 tangent=up?(facadeSeed==6.?vec3(0.,0.,1.):vec3(1.,0.,0.)):
        (m==182?(mod(facadeSeed,2.)==1.?vec3(1.,0.,0.):vec3(0.,0.,1.)):vec3(-N.z,0.,N.x));
    tangent=normalize(tangent-N*dot(tangent,N)+vec3(.00001));
    vec3 bitangent=normalize(cross(N,tangent));
    if(dot(bitangent,up?vec3(0.,0.,1.):vec3(0.,1.,0.))<0.)bitangent=-bitangent;
    vec2 b=(bump.xy*2.-1.)*.24*(1.-wet*.33);
    N=normalize(N+tangent*b.x+bitangent*b.y);
    // The medium tier and roof have filtered trapezoid-profile shading;
    // close wall folds already have their exact geometric normals.
    if(m==182&&facadeSeed>=3.&&facadeSeed<=6.){
        float u=fract((facadeUV.x+5.895)/.3684);
        float blend=1.-smoothstep(.035,.20,fp);
        float a=smoothstep(.16,.20,u)*(1.-smoothstep(.33,.37,u));
        float c=smoothstep(.69,.73,u)*(1.-smoothstep(.86,.90,u));
        float valley=1.-smoothstep(.16,.35,u)+smoothstep(.70,.88,u);
        N=normalize(N+tangent*(c-a)*.72*blend);
        albedo*=1.-.33*valley*blend;
    }
    if(m==182){
        float ink=containerInk(facadeUV,int(vehicleSignal.x+.5),fp);
        vec3 logo=base.r>.79&&base.g>.75?vec3(.13,.18,.20):vec3(.90,.91,.85);
        albedo=mix(albedo,logo*(.79+.18*field),ink*(1.-rust*.35));
        if(facadeSeed==7.||facadeSeed==8.)albedo*=.72;
        else if(facadeSeed>=9.)albedo*=.88;
    }
    ao=1.-edge*.12;
    rough=mix(clamp(.43+.43*bump.b+.24*rust,.40,.91),.29,wet*.68);
    metal=m==182?.18:.36;
    albedo*=1.-wet*.12;
 }else if(m==195||m==198){
    // Shaped yacht gelcoat and marine steel, separate anti-fouling band,
    // actual view-dependent reflections over the curved hull.
    vec2 metric=up?uv:vec2(abs(N.x)>.7?xyz.z:xyz.x,xyz.y);
    float field=texture(variation,metric*.21).r;
    float run=texture(variation,metric*vec2(1.3,.09)).b;
    float value=texture(grain,metric*7.).r;
    albedo=base*(.89+.17*field+.06*value);
    if(m==198){
      vec3 scan=texture(scans,vec3(metric/1.5,3.)).rgb;
      float corro=smoothstep(.53,.82,run*.62+field*.46)*(.28+.72*(1.-smoothstep(.2,4.,xyz.y)));
      albedo=mix(albedo,vec3(.31,.17,.095),corro*.27);
      albedo*=.82+.36*dot(scan,vec3(.22,.68,.10));
    }
    float hull=step(abs(N.y),.84)*step(xyz.y,m==195?1.65:5.65);
    float stripe=(1.-smoothstep(.26,.40,xyz.y))*smoothstep(.09,.22,xyz.y)*hull;
    float under=(1.-smoothstep(.02,.16,xyz.y))*hull;
    albedo=mix(albedo,m==198?vec3(.31,.105,.065):vec3(.11,.185,.23),under);
    albedo=mix(albedo,vec3(.075,.091,.105),stripe*.88);
    rough=mix(m==195?.23:.47,.19,wet*.67);
    metal=m==195?.015:.14;
    vec3 R=reflect(-V,N);float fres=pow(1.-clamp(abs(dot(N,V)),0.,1.),4.);
    coatColor=env(R,day,gold,over);
    coatColor=mix(coatColor,vec3(.08,.20,.24)*(.27+.73*day),smoothstep(.04,.7,-R.y));
    coatWeight=(m==195?.09:.033)+(m==195?.34:.19)*fres;
    coatWeight*=1.-under*.50;
 }else if(m==196){
    float fres=pow(1.-clamp(abs(dot(N,V)),0.,1.),3.4);
    vec3 R=reflect(-V,N);vec3 refl=env(R,day,gold,over);
    refl=mix(refl,vec3(.09,.17,.20)*(.23+.77*day),smoothstep(.03,.7,-R.y));
    albedo=base*.24;
    rough=mix(.13,.08,wet);
    emission=refl*(.32+.52*fres)*(.42+.58*day)+vec3(.19,.139,.085)*dusk*.33;
    metal=.08;
 }else if(m==197){
    // White/warm tensioned canvas with subtle stitched seams and a small
    // transmission contribution. The billow is geometry, not a flat decal.
    float fabric=texture(grain,vec2(wall.x*30.,xyz.y*31.)).r;
    float seam=(1.-smoothstep(.006,.019+fp,abs(fract(xyz.y/2.1)-.5)))*(1.-smoothstep(.045,.20,fp));
    albedo=base*(.91+.15*fabric)*(1.-seam*.075);
    rough=.86;metal=0.;emission=base*.055*day*(1.-abs(dot(N,sun.xyz)));
 }else if(m==199){
    vec2 metric=up?uv:wall;
    vec3 wood=texture(scans,vec3(metric*vec2(.85,1.0),0.)).rgb;
    float row=floor(metric.y/.19);
    float joint=min(abs(fract(metric.y/.19)-.5)*.19,abs(fract((metric.x+mod(row,3.)*.65)/2.5)-.5)*2.5);
    float gap=(1.-smoothstep(.003,.010+fp,joint))*(1.-smoothstep(.03,.11,fp));
    albedo=mix(base,wood,.63)*(1.-gap*.42)*(.9+.17*hash(vec2(row,12.)));
    rough=mix(.79,.44,wet*.55);metal=.0;
 }else if(m==190){
    // Marine concrete: shot-blast aggregate / salt, vertical rain runs and
    // a tide line, not solid brown paint. Reuses the existing concrete scan.
    vec2 metric=up?uv:vec2(abs(N.x)>.7?xyz.z:xyz.x,xyz.y);
    vec3 scan=texture(scans,vec3(metric/2.71,18.)).rgb;
    vec3 bump=texture(normalMap,vec3(metric/2.71,18.)).rgb;
    float lightness=dot(scan,vec3(.22,.68,.10));
    float broad=texture(variation,metric*.21).r;
    float streak=texture(variation,metric*vec2(1.7,.095)).b;
    albedo=mix(base*(.70+.52*lightness),scan,.52)*(.90+.19*broad);
    if(up){
        // Large slab-to-slab aggregate variation and traffic staining.
        // De-correlate the repeated source scan so it does not read as a grid.
        float slab=texture(variation,uv*.026).r;
        float patches=texture(variation,uv*.066).b;
        float worn=smoothstep(.36,.81,slab*.64+patches*.42);
        albedo=mix(base*(.66+.42*lightness),scan*.83,.47)*(.80+.24*slab);
        albedo=mix(albedo,albedo*vec3(.59,.62,.61),worn*.46);
    }
    float joint=up?min(abs(fract(metric.x/5.5)-.5),abs(fract(metric.y/5.5)-.5)):
                   abs(fract(metric.x/4.6)-.5);
    float seam=(1.-smoothstep(.003,.006+fp*.12,joint))*(1.-smoothstep(.06,.30,fp));
    albedo*=1.-seam*.32;
    if(!up){
        float tide=1.-smoothstep(.5,2.05,xyz.y+.27*(broad-.5));
        float algae=(1.-smoothstep(.25,1.29,xyz.y))*(.28+.72*broad);
        float runs=smoothstep(.45,.82,streak)*(.35+.65*smoothstep(1.,5.9,xyz.y));
        albedo*=1.-.23*runs;
        albedo=mix(albedo,vec3(.16,.22,.16),algae*.57);
        albedo*=1.-.30*tide;
        rough=mix(.82,.53,tide);
    }else{rough=mix(clamp(bump.b,.52,.96),.48,wet*.6);film=wet*.16;}
    vec3 u=up?vec3(1.,0.,0.):normalize(vec3(-N.z,0.,N.x)+vec3(.00001));
    vec3 v=normalize(cross(N,u));vec2 micro=(bump.xy*2.-1.)*(up?.17:.31);
    N=normalize(N+u*micro.x+v*micro.y);
    albedo*=1.-.16*wet;metal=.015;ao=.96;
 }else if(m==191){
    // Worn elastomer and UHMW shield, with muted rather than metallic highlights.
    float scuff=texture(grain,wall*12.).r;
    float field=texture(variation,wall*.87).r;
    albedo=base*(.68+.38*scuff+.22*field);
    albedo=mix(albedo,vec3(.25,.25,.235),smoothstep(.68,.88,field)*.16);
    rough=mix(.89,.50,wet*.57);metal=0.;ao=.92;
 }else if(m==192||m==194){
    // Timber deck boards: oriented grain, staggered end joints and wet relief.
    vec2 metric=up?(m==192?uv:uv.yx):wall;
    vec3 boards=texture(scans,vec3(metric*vec2(.7,1.1),0.)).rgb;
    vec3 bump=texture(normalMap,vec3(metric*vec2(.7,1.1),0.)).rgb;
    float row=floor(metric.y/.215);
    float seam=min(abs(fract(metric.y/.215)-.5)*.215,
       abs(fract((metric.x+mod(row,3.)*.72)/2.75)-.5)*2.75);
    float gap=(1.-smoothstep(.0035,.012+fp,seam))*(1.-smoothstep(.03,.13,fp));
    albedo=mix(base,boards,.72)*(.87+.23*hash(vec2(row,11.)))*(1.-gap*.61);
    vec2 grad=(bump.xy*2.-1.)*.25;
    N=normalize(N+vec3(m==192?grad.x:grad.y,0.,m==192?grad.y:grad.x));
    rough=mix(.80,.46,wet*.70);ao=1.-gap*.14;metal=0.;albedo*=1.-.22*wet;
 }else if(m==193){
    float strand=texture(grain,wall*70.).r;
    albedo=base*(.72+.36*strand);rough=.94;metal=0.;
 }else if(m==185||m==186||m==188||m==189){
    // Real painted structural steel, galvanised mechanical parts and
    // grated walkways. Reuse the existing CC0 scans; no added texture
    // allocations, texture resampling or changes to other materials.
    vec2 metric=up?uv:vec2(abs(N.x)>.7?xyz.z:xyz.x,xyz.y-6.);
    float layer=m==186?8.:3.;
    vec3 scan=texture(scans,vec3(metric/1.5,layer)).rgb;
    vec3 bump=texture(normalMap,vec3(metric/1.5,layer)).rgb;
    float value=dot(scan,vec3(.22,.68,.10));
    float broad=texture(variation,metric*vec2(.14,.28)).r;
    float runs=texture(variation,metric*vec2(1.1,.12)).b;
    float rust=smoothstep(.46,.73,value*.58+broad*.45+runs*.16);
    float fading=.87+.29*broad;
    albedo=base*fading*(.80+.58*value);
    if(m==185||m==188)albedo=mix(albedo,vec3(.37,.20,.095),rust*.31);
    if(m==186)albedo=mix(albedo,scan*.88,.22);
    albedo*=1.-smoothstep(.62,.85,runs)*.20;
    vec2 micro=(bump.xy*2.-1.)*(m==186?.12:.25);
    vec3 u=up?vec3(1.,0.,0.):normalize(vec3(-N.z,0.,N.x)+vec3(.00001));
    vec3 v=normalize(cross(N,u));N=normalize(N+u*micro.x+v*micro.y);
    metal=m==186?.55:.19;
    rough=mix(clamp(.44+.34*bump.b+rust*.15,.36,.94),.29,wet*.56);
    if(m==188){
        float stripe=fract((metric.x+metric.y)*1.85);
        float aa=clamp(fp*1.85,.015,.32);
        float black=smoothstep(.04-aa,.04+aa,stripe)*(1.-smoothstep(.49-aa,.49+aa,stripe));
        albedo=mix(albedo,vec3(.10,.12,.13)*(.70+.3*value),black*(1.-smoothstep(.15,.38,fp)));
        rough=.61;metal=.08;
    }
    if(m==189){
        vec2 g=abs(fract(metric*vec2(12.,3.8))-.5);
        float hole=(1.-smoothstep(.22,.36,g.x))*(1.-smoothstep(.32,.44,g.y))*(1.-smoothstep(.014,.09,fp));
        albedo*=1.-.68*hole;rough=.73;ao=.90;
    }
    albedo*=1.-.13*wet;
 }else if(m==187){
    // Recessed cabin glass has a tinted interior and a sky reflection
    // response that changes with the view angle and rain.
    float facing=clamp(abs(dot(N,V)),0.,1.);
    float fres=pow(1.-facing,4.);
    vec3 R=reflect(-V,N);
    vec3 reflected=env(R,day,gold,over);
    reflected=mix(reflected,vec3(.11,.15,.18)*(.34+.66*day),smoothstep(.02,.65,-R.y));
    float dirt=texture(variation,wall*vec2(.66,.23)).r;
    albedo=base*(.19+.16*dirt);
    emission=mix(vec3(.07,.18,.20)*(.25+.75*day),reflected,.46+.46*fres)*vec3(.78,.94,1.)*(.57+.43*day);
    emission+=vec3(.24,.17,.085)*dusk*.23*(1.-fres);
    rough=mix(.26,.13,wet*.62);metal=.12;
 }else if(m==184){
    // Contour-matched weathered paint, not lit text or a decal billboard.
    albedo=base*(.83+.19*texture(variation,wall*3.2).r);
    rough=.66;metal=.02;
 }else if(m==177){
    float facing=clamp(abs(dot(N,V)),0.,1.);
    float fres=pow(1.-facing,4.);
    vec3 reflectSky=env(reflect(-V,N),day,gold,over);
    float grime=texture(variation,facadeUV*vec2(.22,.95)).r;
    albedo=mix(base*.50,base*.88,grime);
    rough=.19+.11*grime;metal=.08;
    emission=mix(reflectSky*.53,reflectSky*.91,fres)*(.40+.60*day);
    // Translucent industrial glazing: warm occupancy behind the privacy
    // panels, never open see-through geometry or a full rendered interior.
    emission+=vec3(.36,.245,.105)*dusk*(.24+.62*grime);
 }else if(m==178){
    float dirt=texture(variation,wall*.49).r;
    albedo=base*(.82+.28*dirt);
    rough=mix(.46,.29,wet*.55);metal=.28;
 }else if(m==179){
    rough=.54;metal=.02;emission=base*.035*dusk;
 }else if(m==180){
    albedo=base*(.72+.30*texture(grain,wall*3.8).r);
    metal=.0;rough=.92;
 }else if(m>=165&&m<=167){
    float layer=m==165?13.:(m==166?14.:15.);
    vec2 coord=wall/(m==165?1.80:2.06);
    vec3 stone=texture(scans,vec3(coord,layer)).rgb;
    vec3 bump=texture(normalMap,vec3(coord,layer)).rgb;
    float value=dot(stone,vec3(.22,.68,.10));
    albedo=mix(base*(.74+.39*value),stone,.68)*(.92+.14*texture(variation,wall*.11).r);
    if(m==167)albedo=stone*.83+base*.12;
    vec2 grad=(bump.xy*2.-1.)*.46;
    N=normalize(N+(up?vec3(grad.x,0.,grad.y):vec3(-N.z*grad.x,grad.y,N.x*grad.x)));
    rough=mix(clamp(bump.b,.43,.96),.55,wet*.32);
    ao=.94;
 }else if(m>=153&&m<=155){
    // Original artist-authored optical, trim, panel and wheel maps. UVs
    // are reconstructed at the vertices with 12-bit precision.
    vec4 texel=texture(trafficAtlas,vec3(vehicleUV,carPaint.w));
    float paint=m==153?texel.a:0.;
    float value=dot(texel.rgb,vec3(.22,.68,.10));
    float neutral=carPaint.w>.5?.85:.49;
    vec3 pigmented=carPaint.rgb*clamp(value/neutral,.45,1.36);
    albedo=mix(texel.rgb,pigmented,paint*.96);
    rough=m==154?mix(.88,.30,smoothstep(.14,.48,value)):mix(.72,.17,paint);
    metal=m==154?.35*smoothstep(.23,.53,value):.08*paint;
    if(m!=154){
        vec3 r=reflect(-V,N);vec3 coating=env(r,day,gold,over);
        float fres=pow(1.-abs(dot(N,V)),3.);
        coating=mix(coating,vec3(.10,.115,.13)*(.22+.78*day),smoothstep(.0,.57,-r.y));
        coatColor=coating;
        coatWeight=(.12+.42*fres)*paint;
        // Lamps are part of the original optical textures. Emission is
        // restricted to lens colours, bumper heights and actual car state.
        float front=step(1.66,vehicleLocal.z)*step(.37,vehicleLocal.y)*step(vehicleLocal.y,1.05);
        float rear=step(1.66,-vehicleLocal.z)*step(.36,vehicleLocal.y)*step(vehicleLocal.y,1.15);
        float white=smoothstep(.46,.79,value)*(1.-paint)*step(.30,abs(vehicleLocal.x));
        float red=smoothstep(.10,.28,texel.r-max(texel.g,texel.b))*smoothstep(.22,.58,texel.r);
        float running=vehicleSignal.z;
        emission+=texel.rgb*front*white*running*(.18+1.4*dusk);
        emission+=vec3(1.,.08,.025)*rear*red*running*(.15+.85*dusk+2.2*vehicleSignal.y);
        // The compact SUV's original lamp atlas contains the projector rings.
        // Make them visibly glass-coated even when parked, without replacing
        // the artist's optical artwork by flat paint.
        float opt=step(.595,vehicleUV.x)*step(vehicleUV.x,.770)*step(.163,vehicleUV.y)*step(vehicleUV.y,.25);
        if(carPaint.w>.5&&m==155&&front>.5&&opt>.5){
            float ring=smoothstep(.23,.67,value);
            albedo=texel.rgb*.71;
            emission+=texel.rgb*(.21+.28*ring+.75*ring*running*dusk);
            rough=.16;metal=.05;
            coatColor=coating;coatWeight=.07+.12*fres;
        }
    }
 }else if(m==156){
    // Clear optical element on the wagon's original lens surface.
    vec2 l=vec2(abs(vehicleLocal.x),vehicleLocal.y);
    vec2 p=(l-vec2(.565,.647))/vec2(.075,.042);
    vec2 q=(l-vec2(.724,.647))/vec2(.076,.042);
    float ring=max(1.-smoothstep(.12,.25,abs(length(p)-.82)),1.-smoothstep(.12,.25,abs(length(q)-.82)));
    float cup=max(1.-smoothstep(.48,.95,length(p)),1.-smoothstep(.48,.95,length(q)));
    float flutes=(.78+.22*sin(l.x*215.))*smoothstep(.60,.69,l.y);
    albedo=mix(vec3(.10,.14,.19),vec3(.64,.73,.80),clamp(ring*.84+cup*.23+flutes*.13,0.,1.));
    emission=albedo*(.12+.50*ring+vehicleSignal.z*(.24+1.7*dusk)*max(cup,ring));
    rough=.18;metal=.28;
 }else if(m==141){
    // Pigmented base plus smooth, view-dependent clearcoat. Mottled
    // road grime is restrained to rocker panels and lower bumpers.
    float dirt=(1.-smoothstep(6.22,6.68,xyz.y))*.13;
    albedo=carPaint.rgb*(.90-.27*dirt)+vec3(.11,.09,.064)*dirt;
    float fres=pow(1.-max(0.,dot(N,V)),4.);
    vec3 coating=env(reflect(-V,N),day,gold,over);
    vec3 R=reflect(-V,N);
    float reflectedGround=(1.-smoothstep(-.62,-.17,R.y));
    coating=mix(coating,vec3(.12,.133,.15)*(.28+.72*day),reflectedGround*.82);
    // Clearcoat reflects the skyline at grazing incidence as a continuous
    // environment response, rather than baking reflections into body colours.
    vec2 envq=vec2(atan(R.z,R.x)*6.2,xyz.y+max(-1.,R.y)*26.);
    float silhouette=7.+hash(vec2(floor(envq.x),13.))*15.;
    float tower=(1.-smoothstep(silhouette-1.8,silhouette+1.8,envq.y))*smoothstep(-.35,.02,R.y);
    coating=mix(coating,coating*vec3(.46,.51,.59),tower*.53);
    coatColor=coating;coatWeight=(.13+.46*fres)*(1.-dirt);
    rough=mix(.16,.10,wet);metal=.10;
 }else if(m>=225&&m<=236){
    // KurtisMedia source geometry, unchanged. Matte engineering plastics,
    // satin fleet enamel, source optics and glass each use a distinct finish.
    rough=.55;metal=.025;
    vec2 local=vec2(vehicleLocal.x+vehicleLocal.z*.79,vehicleLocal.y);
    float detail=1.-smoothstep(.045,.19,fp);
    float fine=mix(.5,texture(grain,local*31.).r,detail);
    float nvBus=clamp(abs(dot(N,V)),0.,1.);
    float fres=pow(1.-nvBus,5.);
    vec3 R=reflect(-V,N);
    if(m==225){
        // Warm-neutral pearl-white upper surfaces and a route-specific
        // understated lower belt. A narrow silver separation is a paint mask,
        // not added geometry. All lines antialias in object coordinates.
        float h=vehicleLocal.y;
        float lower=1.-smoothstep(1.02-fp*.35,1.02+fp*.35,h);
        float sill=1.-smoothstep(.34-fp*.30,.34+fp*.30,h);
        float trim=mark(h-1.055,.021,max(.003,fp*.34));
        vec3 pearl=vec3(.805,.816,.809);
        vec3 fleet=mix(carPaint.rgb,vec3(.16,.19,.20),.29);
        float flank=step(1.04,abs(vehicleLocal.x));
        float tail=flank*(1.-smoothstep(-3.52-fp*.4,-3.52+fp*.4,vehicleLocal.z-(h-.4)*1.18));
        albedo=mix(pearl,fleet,lower);
        albedo=mix(albedo,mix(fleet,vec3(.09,.11,.12),.35),tail*lower*.80);
        albedo=mix(albedo,vec3(.115,.126,.128),sill*.85);
        albedo=mix(albedo,vec3(.46,.48,.47),trim*.84);
        albedo=mix(albedo,vec3(.84,.85,.81),transitOperator(vehicleLocal,fp)*.91);
        // Only fine paint orange-peel and subtle lower panel weathering.
        float grime=(1.-smoothstep(.22,.63,h))*.065;
        albedo*=.975+.047*fine;
        albedo=mix(albedo,vec3(.16,.15,.13),grime);
        rough=mix(.24+.028*(fine-.5),.135,wet);metal=.065;
        coatColor=transitEnvironment(R,day,gold,over,rough);
        coatWeight=.20+.43*fres+.085*wet;
    }else if(m==226){
        albedo*=.90+.17*fine;
        rough=mix(.81,.57,wet*.55);
        coatColor=env(R,day,gold,over);
        coatWeight=.012+.065*fres;
    }else if(m==227||m==236){
        float brushed=mix(.5,texture(grain,local*vec2(10.,49.)).r,detail);
        albedo*=.77+.27*brushed;rough=m==236?.34:.29;metal=.56;
        coatColor=transitEnvironment(R,day,gold,over,rough);
        coatWeight=.27+.31*fres;
    }else if(m==235){
        albedo*=.63+.24*fine;rough=mix(.93,.76,wet);metal=.0;
    }else if(m==228){
        float on=transitSign(vehicleUV,int(clamp(carPaint.w-2.,0.,2.)),vehicleLocal.z< -4.8);
        albedo=mix(vec3(.009,.012,.013),vec3(.9,.53,.065),on);
        emission=vec3(1.,.53,.055)*on*(.43+1.0*dusk);rough=.25;
    }else if(m==229){
        // Subtle fabric grain; retain the artist's actual seats/rails/floor.
        float fabric=mix(.5,texture(grain,local*48.).r,detail);
        albedo*=.84+.25*fabric;rough=.79;emission+=albedo*.12*dusk;
    }else if(m==230||m==231||m==232){
        coatColor=transitEnvironment(R,day,gold,over,.115);
        coatWeight=.16+.34*fres;rough=.14;metal=.045;
        float run=min(1.,vehicleSignal.z);
        if(m==230){
            albedo=mix(base*.47,base*.89,smoothstep(.18,.80,nvBus));
            emission+=base*run*(.15+1.14*dusk)*step(4.5,vehicleLocal.z);
        }
        if(m==231)emission+=vec3(.82,.038,.016)*run*(.12+.57*dusk+1.12*vehicleSignal.y);
        if(m==232)emission+=base*run*.18*dusk;
    }else if(m==233){
        rough=.48;emission+=vec3(.44,.41,.31)*dusk*.46;
    }else if(m==234){
        albedo*=.25;coatColor=transitEnvironment(R,day,gold,over,.08);coatWeight=.84;rough=.08;metal=.38;
    }
 }else if(m==220){
    // Amber LED route matrix remains clearly legible under bright sun and
    // never blooms into unreadable white lettering at night.
    albedo=base*.75;emission=base*(.72+1.24*dusk);rough=.36;metal=0.;
 }else if(m==142){
    vec3 r=reflect(-V,N);
    float fres=pow(1.-abs(dot(N,V)),3.);
    vec3 glass=env(r,day,gold,over);
    glass=mix(glass,vec3(.095,.11,.13)*(.2+.8*day),smoothstep(.0,.55,-r.y));
    // Dark cabin remains behind smoked glazing; no building window grid.
    albedo=base*.17;
    emission=glass*(.32+.48*fres)+base*.075*day;
    rough=.12;metal=.035;
 }else if(m==143){
    albedo*=.78+.21*texture(grain,wall*4.1).r;rough=.78;metal=.01;
 }else if(m==144||m==146||m==147){
    float brushed=texture(grain,wall*5.7).r;
    albedo*=.83+.21*brushed;
    rough=m==147?.52:(m==146?.30:.20);metal=m==147?.47:.70;
 }else if(m==145){
    float grainValue=texture(grain,wall*7.7).r;
    albedo*=.73+.32*grainValue;rough=mix(.92,.66,wet);metal=0.;
 }else if(m==148){
    bool live=vehicleSignal.z>.5;
    float on=live?(.31+2.25*dusk):.0;
    albedo=base*.29;
    emission=base*(on+.21*day)+env(reflect(-V,N),day,gold,over)*.15;
    rough=.17;metal=.22;
 }else if(m==149){
    float on=vehicleSignal.z>.5?(.13+.9*dusk+2.1*vehicleSignal.y):.0;
    albedo=base*.59;emission=base*on;rough=.19;metal=.025;
 }else if(m==151){
    emission=base*(.10+.22*vehicleSignal.z*dusk);rough=.25;metal=.02;
 }else if(m==152){
    rough=.74;metal=.0;albedo*=.95;
 }else if(m==132){
    float id=floor(base.b*255.+.5);
    vec2 tile=vec2(mod(id,4.),floor(id/4.));
    vec2 texUV=(tile+vec2(mix(.012,.988,base.r),mix(.988,.012,base.g)))*.25;
    vec3 ink=texture(streetSigns,texUV).rgb;
    albedo=ink*.85;
    rough=.62;
    emission=ink*(id<12.?(.13+.54*dusk):(.055+.16*dusk));
 }else if(m==127&&up){
    vec2 coord=uv/1.8;
    vec3 stone=texture(scans,vec3(coord,10.)).rgb;
    vec3 pbr=texture(normalMap,vec3(coord,10.)).rgb;
    vec3 vnr=vnrMicro(coord,1.,dist,fp,1./1.8);
    vec2 relief=(pbr.xy*2.-1.)*.49;
    float slabTone=texture(variation,uv*.033).r;
    albedo=stone*mix(.94,1.11,slabTone)*vec3(1.13,1.14,1.17)*(1.+vnr.z);
    film=wet*.39*smoothstep(.18,.68,slabTone);
    rough=mix(clamp(pbr.b,.43,.97),.14,film);
    relief+=vnr.xy*(1.-.82*film);
    N=normalize(N+vec3(relief.x,0.,relief.y));
    ao=.87+.13*texture(variation,uv*.58).g;
    albedo*=1.-.17*film;
 }else if(m==131){
    // Individual chamfered concrete kerbstones and mortar expansion joints.
    vec2 tex=wall*.81;
    vec3 stone=texture(scans,vec3(tex,6.)).rgb;
    vec3 bump=texture(normalMap,vec3(tex,6.)).rgb;
    vec2 grid=abs((uv-vec2(100.,-2304.))/vec2(144.,128.)-round((uv-vec2(100.,-2304.))/vec2(144.,128.)));
    float along=grid.x*144.<grid.y*128.?uv.y:uv.x;
    float seam=1.-smoothstep(.012,.026+fp,abs(fract((up?along:wall.x)/.82)-.5));
    // At horizontal edges use dominant curb axis from projected tile seams.
    float variation=.90+.13*hash(floor(wall*1.21));
    albedo*=variation*(.73+.32*dot(stone,vec3(.22,.66,.12)))*(1.-.30*seam);
    N=normalize(N+vec3((bump.x-.5)*.23,(bump.z-.5)*.12,(bump.y-.5)*.23));
    rough=.87;ao=1.-seam*.21;
 }else if(m==133){
    // Tactile raised domes are represented by a filtered high-frequency
    // normal/height response entirely on the pedestrian surface.
    vec2 dotUV=fract(uv/.065)-.5;
    float dome=1.-smoothstep(.27,.44,length(dotUV));
    float fade=1.-smoothstep(.035,.12,fp);
    albedo*=.89+.12*dome*fade;
    N=normalize(N+vec3(dotUV.x,0.,dotUV.y)*dome*fade*.88);
    rough=.74;ao=1.-.13*dome*fade;
 }else if(m==134){
    albedo*=.84+.19*texture(grain,wall*3.6).r;
    rough=.79;metal=.015;
 }else if(m>=209&&m<=215){
    // Restaurant material families: real scanned limestone/cast finish,
    // timber, woven cloth microstructure, brushed metal and honed paving.
    float layer=m==209?13.:(m==210?9.:(m==212?8.:(m==215?10.:13.)));
    vec2 coord=wall*(m==209?.74:(m==210?1.3:(m==212?1.8:.82)));
    vec3 scan=texture(scans,vec3(coord,layer)).rgb;
    vec3 pbr=texture(normalMap,vec3(coord,layer)).rgb;
    float luminance=dot(scan,vec3(.22,.69,.09));
    float macro=texture(variation,uv*.035+xyz.y*.027).r;
    float relief=.35;
    if(m==209){
        float seam=1.-smoothstep(.005,.024+fp,min(abs(fract(wall.x/.95)-.5),abs(fract(wall.y/.55)-.5)));
        albedo=base*(.77+.39*luminance)*(.92+.14*macro)*(1.-.24*seam);
        rough=clamp(pbr.b,.53,.85);ao=.88+.12*macro;
    }else if(m==210){
        vec2 oak=vec2(coord.x*.42,coord.y*2.6);
        vec3 timber=texture(scans,vec3(oak,9.)).rgb;
        albedo=mix(base,base*(.57+1.14*dot(timber,vec3(.25,.65,.1))),.84);
        float join=1.-smoothstep(.006,.018+fp,abs(fract(wall.x/.17)-.5));
        albedo*=1.-join*.22;rough=.64;relief=.26;
    }else if(m==211){
        float weave=sin(wall.x*410.)*sin(wall.y*410.)*.5+.5;
        weave=mix(weave,.5,smoothstep(.008,.035,fp));
        albedo=base*(.9+.15*weave)*(.92+.13*macro);rough=.91;relief=.11;
    }else if(m==212){
        albedo=base*(.8+.27*luminance);metal=.64;rough=.32+.18*pbr.b;relief=.19;
    }else if(m==213){
        albedo=base*.16;rough=.58;
        emission=base*(.59+1.95*dusk);relief=0.;
    }else if(m==214){
        albedo=base*(.66+.35*luminance);rough=.79;ao=.82;
        emission=albedo*(.055+.61*dusk)*vec3(1.,.76,.49);relief=.14;
    }else{
        vec2 v=wall/vec2(.80,.62);float seam=1.-smoothstep(.009,.023+fp,min(abs(fract(v.x)-.5),abs(fract(v.y)-.5)));
        albedo=base*(.72+.50*luminance)*(.91+.15*macro)*(1.-.31*seam);
        film=wet*.29;rough=mix(clamp(pbr.b,.42,.88),.19,film);relief=.46;
    }
    vec2 nrm=(pbr.xy*2.-1.)*relief;
    N=normalize(N+(up?vec3(nrm.x,0.,nrm.y):vec3(-N.z*nrm.x,nrm.y,N.x*nrm.x)));
 }else if(m==218){
    // Wet concrete inside wash bays, damp independently of the weather.
    vec3 scan=texture(scans,vec3(uv*.57,6.)).rgb;
    vec3 bump=texture(normalMap,vec3(uv*.57,6.)).rgb;
    float patches=texture(variation,uv*.18).b;
    albedo=base*(.52+.67*dot(scan,vec3(.25,.65,.10)));
    film=.25+.33*smoothstep(.32,.68,patches);rough=.17;metal=.02;
    N=normalize(N+vec3((bump.x-.5)*.16,0.,(bump.y-.5)*.16));
 }else if(m==216||m==217){
    // Local fountain water: animated ripples, Fresnel reflections and
    // coherent moving streaks along the ballistic jet geometry.
    float t=eye.w;
    float waveX=sin(dot(uv,vec2(3.7,2.4))-t*2.15);
    float waveZ=cos(dot(uv,vec2(-2.1,4.3))+t*2.7);
    float nearFade=1.-smoothstep(.12,.65,fp);
    if(m==216){
        N=normalize(vec3(N.x+.095*waveX*nearFade,N.y,N.z+.083*waveZ*nearFade));
        float ripple=.5+.5*sin(dot(uv,vec2(7.8,-4.1))+t*3.4+waveX);
        albedo=base*(.62+.18*ripple);
        rough=.12+.10*(1.-nearFade);
        metal=.38;
        float fres=pow(1.-max(0.,dot(N,V)),4.);
        vec3 reflected=env(reflect(-V,N),day,gold,over);
        emission=reflected*(.055+.38*fres);
        film=.37;
    }else{
        float flow=.5+.5*sin(xyz.y*18.-t*14.+waveX*.8);
        albedo=base*(.62+.15*flow);
        rough=.17;metal=.28;
        emission=env(reflect(-V,N),day,gold,over)*(.19+.07*flow);
    }
 }else if(m==135){
    vec3 wood=texture(scans,vec3(wall*.51,9.)).rgb;
    vec3 bump=texture(normalMap,vec3(wall*.51,9.)).rgb;
    albedo=mix(base,wood,.46)*(.78+.27*texture(grain,wall*.54).r);
    N=normalize(N+vec3((bump.x-.5)*.22,(bump.y-.5)*.12,(bump.y-.5)*.22));
    rough=.66;metal=.005;
 }else if(m==110||m==111||m==114||m==129||m==136||m==5){
    bool home=m==111,shop=m==114||m==136;
    vec2 module=home?vec2(3.1,3.2):(shop?vec2(2.5,3.47):vec2(2.4,3.6));
    vec2 grid=wall/module;
    vec2 cell=floor(grid);
    vec2 r=fract(grid)-.5;
    float side=floor((abs(N.x)*xyz.x+abs(N.z)*xyz.z)*.59);
    float seed=hash(cell+side);
    float aa=clamp(fp*.27,.004,.17);
    vec2 wide=home?vec2(.307,.306):(shop?vec2(.481,.45):vec2(.479,.402));
    pane=mark(r.x,wide.x,aa)*mark(r.y,wide.y,aa);
    if(m==129||m==136||m==5)pane=1.;
    float post=mark(r.x,.009,aa)*step(1.,float(home||shop));
    pane*=1.-post*.82*float(m!=136);
    float band=mark(r.y+.445,.038,aa);
    albedo*=home?.94:(.39+.40*band);
    ao*=.75+.25*smoothstep(-.5,-.32,r.y);
    vec3 R=reflect(-V,N);
    R.y+=.011*(seed-.5);
    vec3 glass=env(R,day,gold,over)*(.43+.37*base);
    // Reflected skyline and recessed floors are view dependent.
    vec2 back=vec2(wall.x+(R.x+R.z)*51.,wall.y+R.y*51.);
    float skyline=14.+hash(vec2(floor(back.x/28.),side))*69.;
    float reflectedTower=1.-smoothstep(skyline-1.,skyline+1.,back.y);
    vec2 win=fract(back/vec2(2.85,3.55));
    float litWin=step(.72,hash(floor(back/vec2(2.85,3.55))))*step(.2,win.x)*step(.22,win.y);
    glass=mix(glass,glass*vec3(.49,.54,.6)+vec3(.29,.18,.088)*dusk*litWin,reflectedTower*.83);
    vec2 room=r+vec2(R.x+R.z,R.y)*.25;
    float blind=smoothstep(.014,.055,room.y+.42-seed*.55);
    float floorLight=mark(room.y-.287,.053,.036)*mark(room.x,.37,.032);
    float occupied=step(home?.67:.54,seed)*(1.-smoothstep(1.2,4.,fp));
    vec3 lampsColor=mix(vec3(1.,.628,.32),vec3(.63,.86,1.),hash(vec2(side,cell.y))*.83);
    float on=shop?(.12+.24*seed+.72*dusk):occupied*(.055+.79*dusk);
    vec3 roomLight=lampsColor*on*(.38+.42*blind+floorLight*.65)*(.62+.48*hash(cell.yx));
    if(shop&&dist<75.){
        vec2 depthRoom=r+vec2(R.x+R.z,R.y)*.19;
        float shelving=mark(fract((depthRoom.y+.52)*3.1)-.5,.06,aa);
        float stock=step(.42,hash(vec2(floor(depthRoom.x*11.),floor(depthRoom.y*3.1))+cell))*step(-.36,depthRoom.y)*step(depthRoom.y,.18);
        float shelfFade=1.-smoothstep(28.,75.,dist);
        roomLight*=1.-shelfFade*(.29*shelving+.13*stock);
        roomLight+=vec3(.12,.093,.055)*stock*shelfFade*(.22+.4*dusk);
    }
    float fres=pow(1.-abs(dot(N,V)),4.);
    vec3 tint=glass*(.76+.18*seed+.31*fres)+base*.088*day;
    emission=pane*(tint+roomLight);
    albedo*=1.-.92*pane;
    rough=.21;metal=.22;
 }else if(m==115||m==119||m>=120&&m<=125||m==7||m==8){
    float on=m==115?.54+1.53*dusk:(m==119?1.95*dusk:.76);
    if(m>=120&&m<=125){
        // Both directions see red for one second between phases.
        float t=mod(eye.w+(m>=123?16.:0.),32.);
        int activeLens=t<12.?2:(t<15.?1:0);
        float live=activeLens==((m-120)%3)?1.:0.;
        vec2 led=fract(wall*44.)-.5;
        float grid=1.-smoothstep(.25,.47,length(led));
        float detail=1.-smoothstep(.010,.045,fp);
        on=mix(.025,2.45+grid*.28*detail,live);
        albedo*=.11+.1*live;rough=.28;metal=.018;
    }
    emission=base*on;
 }else if(m==126){
    vec2 coord=uv/1.85;
    vec3 lawn=texture(scans,vec3(coord,11.)).rgb;
    vec3 pbr=texture(normalMap,vec3(coord,11.)).rgb;
    float field=texture(variation,uv*.037).r;
    float dry=texture(variation,uv*.12).b;
    float stripes=sin((uv.x+uv.y*.18)*1.52)*.029;
    // Varied organic colour, not a uniform synthetic bright green.
    vec3 grassColor=mix(lawn,lawn*vec3(1.16,.84,.68),smoothstep(.36,.76,dry)*.42);
    albedo=grassColor*vec3(.72,.73,.76)*(.71+.48*field+stripes);
    vec2 bump=(pbr.xy*2.-1.)*.63;
    N=normalize(N+vec3(bump.x,0.,bump.y));
    rough=mix(pbr.b,.69,wet*.35);ao=.83+.17*field;
    albedo*=1.-wet*.15;
 }else if(m==128){
    albedo*=.73+texture(pavement,uv*.19).b*.54;
    rough=.51;
 }else if(m==113||m==116||m==117||m==112||m==127||m==118){
    float layer=m==116?4.:(m==117?2.:(m==113?8.:6.));
    vec2 tex=wall*(m==116?.31:(m==113?.92:.18));
    vec3 sampleC=texture(scans,vec3(tex,layer)).rgb;
    vec3 bump=texture(normalMap,vec3(tex,layer)).rgb;
    float dirt=texture(masonry,wall*.076).r;
    float value=dot(sampleC,vec3(.22,.66,.12));
    albedo*=clamp(.54+value*.94+.18*(dirt-.5),.46,1.42);
    if(m==116)albedo=albedo*.42+sampleC*.58;
    vec2 grad=(bump.xy-.5)*.42;
    if(m==127){
        vec2 p=fract(uv*vec2(.77,1.54)+vec2(.5*mod(floor(uv.y*1.54),2.),0.));
        float seam=1.-smoothstep(.003,.023+fp,min(abs(p.x-.5)*.79,abs(p.y-.5)));
        albedo*=1.-seam*.29*(1.-smoothstep(.03,.16,fp));
        albedo*=.94+.12*hash(floor(uv*vec2(.77,1.54)));
        film=wet*.35;
    }
    N=normalize(N+(up?vec3(grad.x,0.,grad.y):vec3(-N.z*grad.x,grad.y,N.x*grad.x)));
    metal=(m==113||m==117)?.57:.012;
    rough=clamp(.63+.34*bump.b-.79*metal-film,.18,.91);
    if(!up)ao*=.59+.41*smoothstep(.1,1.46,xyz.y-6.);
 }else if(m==4||m==6){metal=.43;rough=.23;}
 float diffuse=max(0.,dot(L,N));
 float nv=max(.001,abs(dot(N,V)));
 float direct=day*(1.-over*.92)*shadeVal*(1.-tunnel)*(m==171?.35:1.);
 vec3 tint=mix(vec3(1.,.971,.891),vec3(1.,.61,.305),gold);
 vec3 ambient=mix(vec3(.169,.237,.381),vec3(.61,.696,.809),day)*(.77+.206*N.y);
 ambient=mix(ambient,vec3(.56,.615,.711)*(.25+.75*day),over*.72);
 ambient+=vec3(.19,.117,.066)*day*gold;
 ambient=mix(ambient,vec3(.26,.29,.326),tunnel*.94);
 vec3 c=albedo*(ambient*ao+diffuse*direct*tint*.81);
 vec3 H=normalize(V+L);
 float nh=max(0.,dot(N,H));
 float a=max(.045,rough*rough),a2=a*a;
 float denom=nh*nh*(a2-1.)+1.;
 float D=a2/(3.14159*denom*denom+.00001);
 float k=.125*(1.+rough)*(1.+rough);
 float G=nv/(nv*(1.-k)+k)*diffuse/(diffuse*(1.-k)+k);
 vec3 F0=mix(vec3(.038),base,metal);
 vec3 F=F0+(1.-F0)*pow(max(0.,1.-dot(V,H)),5.);
 c+=min(vec3(2.2),D*G*F/max(.056,4.*nv))*tint*direct;
 if(metal>.25)c+=env(reflect(-V,N),day,gold,over)*metal*.33;
 if((dusk>0.01||tunnel>.0)&&dist<117.){
    for(int i=0;i<4;i++){
        vec3 q=lamps[i].xyz-xyz;
        float rad=length(q);
        float fall=lamps[i].w*max(dusk,tunnel)*max(0.,1.-rad*.046);
        c+=vec3(1.,.679,.369)*fall*fall*(albedo*2.+.11)*max(0.,dot(N,q)/max(rad,.01));
    }
    vec2 rel=uv-car.xy;
    float along=dot(rel,car.zw),across=abs(dot(rel,vec2(-car.w,car.z)));
    float beams=smoothstep(1.,3.,along)*(1.-smoothstep(7.,38.,along))*(1.-smoothstep(1.+along*.21,2.9+along*.26,across));
    c+=max(tunnel,dusk)*beams*vec3(.51,.57,.65)*(.27+albedo)*step(xyz.y,18.);
 }
 if(m>=173&&m<=181&&dusk>.015&&dist<130.){
    for(int i=0;i<8;i++){
        vec3 q=dockLamps[i].xyz-xyz;
        float r2=dot(q,q),r=sqrt(max(.001,r2));
        float cone=smoothstep(.12,.62,q.y/r);
        float fall=(1.-smoothstep(8.,16.,r))*min(1.,10./(r2+1.5));
        float facing=max(0.,dot(N,q)/r);
        c+=vec3(1.,.82,.57)*albedo*(dockLamps[i].w*dusk*fall*cone*facing*4.8*(1.-smoothstep(105.,130.,dist)));
    }
 }
 // Floodlights share actual model fixture coordinates. Limit light
 // to crane materials and adjacent concrete quay; old world and buildings
 // never evaluate the new loop.
 if((m>=185&&m<=199||m==112)&&dusk>.02&&dist<132.){
    for(int i=0;i<4;i++){
        if(craneLamps[i].w<=0.)continue;
        vec3 q=craneLamps[i].xyz-xyz;
        float r2=dot(q,q),r=sqrt(max(.001,r2));
        float cone=smoothstep(.22,.71,q.y/r);
        float fall=(1.-smoothstep(12.,23.,r))*min(1.,35./(r2+2.));
        c+=vec3(1.,.87,.66)*albedo*(craneLamps[i].w*dusk*fall*cone*max(0.,dot(N,q)/r)*3.9);
    }
 }
 // Local warm restaurant lights, selected from the actual fixtures.
 // Only the nearby destination and surrounding asphalt see this loop.
 if(restaurantLamps[0].w>0.&&dusk>.01&&dist<108.&&(m==1||m==128||(m>=209&&m<=215))){
    for(int i=0;i<6;i++){
      if(restaurantLamps[i].w<=0.)continue;
      vec3 q=restaurantLamps[i].xyz-xyz;float r=length(q);
      float cone=smoothstep(-.09,.7,q.y/max(r,.01));
      float e=restaurantLamps[i].w*dusk*cone*(1.-smoothstep(6.,17.,r))*min(1.,22./(r*r+1.));
      c+=vec3(1.,.78,.51)*e*(albedo+.10)*max(.10,dot(N,q)/max(r,.01))*2.1;
    }
 }
 if(film>.002&&dyn.w<.5){
    vec3 r=reflect(-V,N);
    vec3 refl=env(r,day,gold,over);
    if(dyn.z>.5&&dist<58.){
        vec4 p=mirroredVP*vec4(xyz,1.);
        vec2 at=p.xy/p.w*.5+.5+N.xz*.094;
        float edge=max(abs(at.x-.5),abs(at.y-.5));
        refl=mix(refl,texture(mirror,clamp(at,.002,.998)).rgb,(1.-smoothstep(.428,.5,edge))*(1.-smoothstep(34.,58.,dist)));
    }
    c=mix(c,refl,film*(.22+.56*pow(1.-min(nv,1.),2.)));
 }
 c=mix(c,coatColor,coatWeight);
 c+=emission;
 if(dusk>.035 && xyz.y<21. && xyz.z< -1399. && dist<270. && abs(xyz.z+2496.)>54.){
    // Two short lamp arms per block. Evaluate only the nearest of each
    // orientation, even when hundreds of street lights are in view.
    vec2 grid=(uv-vec2(100.,-2304.))/vec2(144.,128.);
    vec2 lane=round(grid);
    vec2 width=vec2(roadWidth(lane.x),roadWidth(lane.y));
    vec2 arc=abs(grid-lane)*vec2(144.,128.);
    vec2 d=arc-width+1.16;
    vec2 pole=abs(arc-vec2(42.,34.));
    float warm=exp(-.0064*(d.x*d.x+pole.y*pole.y)) + exp(-.007*(d.y*d.y+pole.x*pole.x));
    float belt=1.-smoothstep(.0,10.,abs(xyz.y-6.));
    float street=1.-smoothstep(5.,17.,min(d.x,d.y));
    c+=vec3(1.,.647,.336)*dusk*warm*street*belt*(.09+albedo*.45)*(1.-smoothstep(160.,265.,dist));
    float spill=exp(-.048*min(pow(abs(d.x-6.),2.),pow(abs(d.y-6.),2.)));
    c+=vec3(.049,.098,.153)*dusk*belt*spill;
 }
 float air=1.-exp(-max(0.,dist-12.)*(.00089+.0017*over+.00055*gold+.0018*weather.w));
 c=mix(c,haze,air);
 // Filmic shoulder in high precision before writing the mobile color target.
 c=max(vec3(0.),c);vec3 hi=max(vec3(0.),c-.726);
 c=min(c,vec3(.726))+.274*(1.-exp(-hi*3.65));
 pixel=vec4(c,0.);
}
