#version 300 es
precision highp float;
precision highp sampler2DShadow;
in vec3 xyz,n;
in vec4 base;
out vec4 pixel;
uniform vec4 eye,sun,car,dynamics;
uniform mat4 light,mirroredVP;
uniform vec4 clipPlane, lamps[4];
uniform sampler2D mirror;
uniform sampler2D grain;
uniform sampler2DShadow shade;
float tex(vec2 p){return texture(grain,p).r;}
float shadow(vec3 N,float dist){
 if(dist>86.||sun.w<.5) return 1.;
 vec3 p=(light*vec4(xyz+N*.063,1.)).xyz*.5+.5;
 float f=max(abs(p.x-.5),abs(p.y-.5));
 if(f>.499) return 1.;
 p.z-=.00142;
 float s=texture(shade,p);
 if(sun.w>1.5){
  vec2 d=vec2(.00067,.0003);
  s=(s+texture(shade,p+vec3(d,0))+texture(shade,p-vec3(d,0))+texture(shade,p+vec3(d.y,-d.x,0))+texture(shade,p+vec3(-d.y,d.x,0)))*.2;
 }
 return mix(s,1.,smoothstep(.39,.498,f));
}
vec3 reflection(vec3 r){
 float k=smoothstep(-.12,.13,r.y);
 float land=.08+.046*sin(r.x*17.)+.023*sin(r.z*55.);
 vec3 ground=mix(vec3(.041,.047,.059),vec3(.156,.146,.124),k);
 vec3 c=mix(ground,mix(vec3(1.,.866,.685),vec3(.105,.32,.59),sqrt(max(0.,r.y))),smoothstep(land-.027,land+.01,r.y));
 c+=vec3(1.,.66,.38)*pow(max(dot(r,sun.xyz),0.),64.)*1.9;
 c+=vec3(.315,.31,.29)*smoothstep(.995,1.,cos(r.x*16.+r.z*7.))*k;
 return c;
}
void main(){
 int m=int(base.a*255.+.5);
 bool wet=dynamics.y>.5;
 bool mirrored=dynamics.w>.5;
 if(mirrored&&(m==1||m==13||m==2||m==3||dot(clipPlane,vec4(xyz,1.))<.003))discard;
 vec3 N=normalize(n),V=eye.xyz-xyz;
 float dist=length(V);V/=max(dist,.01);
 if(dot(N,V)<0.) N=-N;
 vec3 L=sun.xyz;
 vec3 H=normalize(V+L);
 float sunward=max(0.,dot(-V,L));
 vec3 albedo=base.rgb;
 vec2 uv=xyz.xz;
 float shadeVal=1.;
 vec3 c=albedo;
 if(m==3){
    vec2 t=vec2(eye.w*.008,eye.w*.019);
    float a=tex(uv*vec2(.017,.073)+t)-.5;
    float b=tex(uv*vec2(.003,.032)-t)-.5;
    N=normalize(vec3(a*.56,1.,b*.78+a*.54));
    float glitter=max(0.,dot(N,H));
    c=mix(vec3(.043,.394,.405),vec3(.35,.58,.74),pow(1.-abs(dot(V,N)),4.));
    c+=vec3(1.,.738,.416)*(pow(glitter,340.)*2.48+pow(glitter,29.)*.135);
    c+=vec3(.023,.095,.096)*(a+b);
 }else if(m==15){pixel=vec4(.027,.023,.026,base.r);return;}
 else if(m==16){float a=1.-smoothstep(.08,1.,length(n.xy));pixel=vec4(.87,.81,.72,a*base.r*.24);return;}
 else if(m==7||m==8){
    c=(m==7?vec3(1.,.125,.05)+vec3(.31,.45,.31)*dynamics.x:albedo);
 }else{
    if(m==17){
        vec2 s=(xyz.xz+vec2(.59,1.31)*xyz.y)*.028;
        float patchy=tex(s), fine=tex(s*5.42),fine2=tex(s*11.5);
        float leaf=patchy*.5+fine*.34+fine2*.16;
        float border=dot(n.xy,n.xy);
        if(border>(.25+leaf*.97))discard;
        N=normalize(vec3(n.x*.82,n.y+.48,.51)+vec3(patchy-.5,fine-.5,fine2-.5)*1.85);
        albedo*=vec3(1.,1.08,.91)*(.18+1.43*leaf)*(.97+.44*n.y);
    }else if(m==1||m==13){
        float broad=tex(uv*.023);
        float grit=tex(uv*.279+vec2(-uv.y,uv.x)*.16);
        float fine=tex(uv*.89);
        albedo*=.56+broad*.34+grit*.29+fine*.25;
        if(m==13) albedo*=.86+.22*grit;
        N=normalize(N+vec3(grit-.5,0.,fine-.5)*.12);
    }else if(m==2||m==10||m==9){
        vec2 p=uv+xyz.y*vec2(.32,.81);
        float clump=tex(p*.013);
        float b=tex(p*.083);
        float a=tex(p*.358);
        if(m==2)albedo=mix(vec3(.192,.259,.101),vec3(.775,.615,.327),clump);
        if(m==9)albedo*=.56+.82*b+.37*a;
        albedo*=.57+.45*b+.27*a+.18*clump;
        N=normalize(N+vec3(a-.5,b-.5,clump-.5)*.49);
    }else if(m==12){
        albedo*=.925+.15*tex((uv+xyz.y*.63)*.29);
    }
    float nl=max(0.,dot(N,L));
    float nv=clamp(dot(N,V),.001,1.);
    float nh=max(0.,dot(N,H));
    shadeVal=shadow(N,dist);
    vec3 skyLight=mix(vec3(.42,.375,.35),vec3(.62,.734,.86),N.y*.5+.5);
    c=albedo*(skyLight*.84+vec3(1.095,.872,.621)*sqrt(nl)*shadeVal);
    if(m==4||m==5||m==6||m==14){
        vec3 R=reflect(-V,N);
        vec3 env=reflection(R);
        float fres=pow(1.-nv,4.);
        float F=(m==4?.075:m==5?.34:.58);
        F+=(1.-F)*fres;
        float gloss=m==5?146.:315.;
        float spec=pow(nh,gloss)*shadeVal;
        if(m==4){
            c*=vec3(1.06,.80,.73)*(.97+.11*smoothstep(.0,.86,N.y));
            c+=albedo*vec3(.84,.28,.22)*pow(nh,29.)*shadeVal;
            c+=vec3(.11,.02,.012)*smoothstep(.25,.94,N.y);
        }
        c=mix(c,env,F)+vec3(1.,.85,.72)*spec*1.87;
        if(m==5){
            float u=clamp(R.y,0.,1.);
            c*=vec3(.75,.87,.92);
            c+=vec3(.27,.241,.214)*pow(1.-u,3.);
            c+=vec3(.21,.17,.139)*smoothstep(.83,.99,tex(R.xz*.012));
        }
        if(m==14)c*=vec3(.8,.065,.062);
    }else if(m==1||m==13){
        c+=vec3(1.,.802,.63)*pow(nh,47.)*.25*shadeVal;
        vec2 d=xyz.xz-car.xy;
        vec2 ab=abs(vec2(dot(d,car.zw),dot(d,vec2(-car.w,car.z))));
        c*=.42+.58*smoothstep(.55,1.65,length(ab*vec2(.45,.89)));
    }else if(m==11) c*=.71;
    else if(m==9||m==17)c+=albedo*vec3(.65,.54,.27)*pow(sunward,5.)*shadeVal;
 }
 vec3 haze=mix(vec3(.694,.772,.836),vec3(1.,.794,.58),pow(sunward,6.));
 float air=1.-exp(-dist*(.00097+.00063*sunward*sunward));
 if(wet){
    haze=mix(vec3(.221,.273,.453),vec3(.796,.354,.37),pow(sunward,5.));
    float fog=1.-exp(-dist*.0023);
    air=mix(air,fog,.46);
    vec2 rel=xyz.xz-car.xy;
    float along=dot(rel,car.zw);
    float across=dot(rel,vec2(-car.w,car.z));
    if(m==3){
        c=c*vec3(.29,.39,.64)+vec3(.44,.058,.036)*pow(sunward,23.);
    }else if(m==7||m==8){
        c=m==7?vec3(1.,.11,.027)+vec3(0.,.48,.29)*dynamics.x:albedo;
    }else if(m==18){
        float room=fract(sin(dot(floor(xyz.xz*.47)+floor(xyz.yy*.33),vec2(13.13,31.16)))*187.47);
        c=mix(vec3(.057,.088,.16),vec3(.98,.620,.311),smoothstep(.27,.54,room));
    }else if(m==1||m==13){
        float grit=tex(uv*.46);
        float wetness=.47+.49*smoothstep(.35,.64,tex(uv*.057));
        vec3 r=reflect(-V,N);
        vec3 env=vec3(.145,.161,.29)+vec3(.871,.326,.19)*pow(max(0.,dot(r,L)),21.);
        if(dynamics.z>.5){
            vec4 q=mirroredVP*vec4(xyz,1.);
            vec2 coord=q.xy/max(q.w,.001)*.5+.5;
            float var=(grit-.5)*.023+(tex(uv*.13)-.5)*.015;
            vec2 sampleAt=coord+vec2(.47,1.)*var;
            vec3 refl=texture(mirror,clamp(sampleAt,0.,1.)).rgb;
            float edge=max(abs(coord.x-.5),abs(coord.y-.5));
            float falloff=(1.-smoothstep(17.,49.,dist))*(1.-smoothstep(.46,.53,edge));
            env=mix(env,refl,falloff);
        }
        float fresnel=pow(1.-max(dot(N,V),.0),3.);
        float k=wetness*(.49+.45*fresnel);
        if(m==13) k*=.55;
        c=c*vec3(.33,.37,.48)+env*k*(.68+.51*grit);
        float under=smoothstep(.68,1.37,length(vec2(along*.435,across*.85)));
        c*=.39+.61*under;
        float red=1.-smoothstep(.04,.61+abs(along+2.)*.12,abs(abs(across)-.57));
        red*=smoothstep(1.91,2.44,-along)*(1.-smoothstep(2.5,5.6,-along));
        c+=vec3(1.,.035,.012)*red*(.14+.57*dynamics.x)*(.21+grit);
    }else if(m==4||m==6||m==14){
        c=c*vec3(.94,.65,.76)+vec3(.08,.065,.15)*pow(1.-abs(dot(N,V)),3.);
    }else if(m==5){
        c=c*vec3(.46,.41,.78)+vec3(.318,.125,.09)*pow(max(dot(reflect(-V,N),L),0.),3.);
    }else{
        c*=vec3(.331,.376,.592);
    }
    if(!mirrored && m!=3 && m!=8 && m!=7 && m!=5 && dist<76.){
        float road=(m==1||m==13)?1.:0.;
        if(along>2.05 && along<46. && abs(dot(clipPlane,vec4(xyz,1.)))<3.7){
            float spread=1.9+.27*along;
            float beam=1.-smoothstep(.17,1.,abs(abs(across)-.73)/spread);
            beam*=smoothstep(2.05,4.65,along)*(1.-smoothstep(6.,44.,along));
            c+=vec3(.35,.405,.448)*beam*(.32+.68*road);
        }
        for(int i=0;i<4;i++){
            vec3 v=lamps[i].xyz-xyz;
            float ds=dot(v,v);
            if(ds>485.||lamps[i].w<.5)continue;
            vec3 ld=v*inversesqrt(max(.001,ds));
            float light=max(dot(ld,N),0.);
            float spec=pow(max(0.,dot(normalize(ld+V),N)),mix(104.,35.,road));
            vec3 warm=vec3(1.,.536,.207);
            c+=warm*(.195*light+spec*1.27)*(1.-smoothstep(38.,485.,ds));
        }
    }
 }
 c=mix(c,haze,air);
 c+=vec3(1.,.636,.268)*pow(sunward,15.)*min(.112,dist*.00118)*shadeVal*(wet?.27:1.);
 pixel=vec4(c,0.);
}
