#version 300 es
precision highp float;
precision highp sampler2DShadow;
in vec3 xyz,n;
in vec4 base;
in float lateral;
in vec2 panelUV;
uniform sampler2D masonry,biome,foliage;
// Window frame in local panel coordinates, independent of facade orientation.
float band(float x,float halfWidth,float aa){
 return 1.-smoothstep(halfWidth-aa,halfWidth+aa,abs(x));
}
float frame(vec2 p,vec2 size,float aa) {
 return 1.-smoothstep(-aa,aa,max(abs(p.x)-size.x,abs(p.y)-size.y));
}
uniform sampler2D pavement,variation,ground,panorama;
out vec4 pixel;
uniform vec4 eye,sun,car,dynamics,cockpitLight;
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
 vec2 st=vec2(.522+atan(r.x,-r.z)*.159155,.5-asin(clamp(r.y,-1.,1.))*.31831);
 // Use explicit LOD to keep the panorama seam out of the lacquer.
 vec3 c=textureLod(panorama,st,1.65).rgb;
 c*=mix(vec3(.5,.48,.48),vec3(1.,.99,1.),smoothstep(-.28,.13,r.y));
 c+=vec3(1.,.76,.49)*pow(max(dot(r,sun.xyz),0.),128.)*1.24;
 return c;
}
void main(){
 int m=int(base.a*255.+.5);
 bool wet=dynamics.y>.5;
 bool mirrored=dynamics.w>.5;
 if(dynamics.w>1.5){
    if(xyz.y<0.)discard;
 }else if(mirrored&&(m==1||m==13||m==2||dot(clipPlane,vec4(xyz,1.))<.003))discard;
 bool panel=m==18||m==22||m==23||m==25||(m>=27&&m<=29);
 vec3 N=normalize(panel?vec3(n.x,0.,n.z):n),V=eye.xyz-xyz;
 float dist=length(V);V/=max(dist,.01);
 if(dot(N,V)<0.) N=-N;
 vec3 L=sun.xyz;
 vec3 H=normalize(V+L);
 float sunward=max(0.,dot(-V,L));
 vec3 albedo=base.rgb;
 vec2 uv=xyz.xz;
 float shadeVal=1.;
 float stone=.35, rough=.76, film=0., track=0.;
 vec2 bump=vec2(0.);
 vec3 c=albedo;
 if(m==15){pixel=vec4(.027,.023,.026,base.r);return;}
 else if(m==16||m==41){
    float a=1.-smoothstep(.08,1.,length(n.xy));
    if(m==41){float fluff=.62+.38*tex(n.xy*2.4+xyz.xz*.49);pixel=vec4(.63,.49,.31,a*base.r*.36*fluff);}
    else pixel=vec4(.87,.81,.72,a*base.r*.24);
    return;
 }
 else if(m==7||m==8){
    c=(m==7?vec3(1.,.125,.05)+vec3(.31,.45,.31)*dynamics.x:albedo);
 }else{
    if(m>=32&&m<=35){
        vec2 st=(vec2(float(m-32)+.5,1.5)+n.xy*.49)*vec2(.25,.5);
        // Bound the LOD so neighbouring atlas cells cannot bleed into the silhouette.
        vec2 dx=dFdx(st),dy=dFdy(st);
        float mip=clamp(log2(max(length(dx*vec2(1024.,512.)),length(dy*vec2(1024.,512.))))-.42,0.,4.4);
        vec3 mask=textureLod(foliage,st,mip).rgb;
        if(mask.r<.46-.18*smoothstep(26.,142.,dist))discard;
        float lit=mask.g/mask.r;
        albedo=mix(albedo,vec3(.31,.21,.118),mask.b/mask.r)*(.16+lit*1.55)*(.96+.27*n.y);
        N=normalize(vec3(n.x,.53+n.y,.32)+vec3(.81,.65,-1.13)*(lit-.53));
    }else if(m==40){
        vec3 gravel=texture(ground,uv*.46,-.30).rgb;
        vec3 micro=texture(pavement,uv*.20,-.30).rgb;
        float mottling=texture(variation,uv*.085).b;
        float trail=1.-smoothstep(.055,.215,abs(abs(lateral+.018*sin(xyz.x*.21+xyz.z*.24))-.38));
        trail*=.72+.28*mottling;
        float pebbles=tex(uv*3.75);
        float fineGrain=smoothstep(.42,.71,pebbles);
        vec3 dust=vec3(.53,.42,.285)*(.58+gravel.g*.72+micro.b*.27);
        albedo=dust*(1.-.19*trail)*(.87+.22*fineGrain);
        if(wet) albedo*=.70+.21*mottling;
        rough=.94;
        N=normalize(N+vec3(micro.r-.5,0.,.5-micro.g)*.57);
    }else if(m==37){
        float band=fract(xyz.y*6.0);
        float joint=smoothstep(.0,.06,band)*smoothstep(.0,.06,1.-band);
        float fiber=tex(vec2(dot(uv,vec2(.67,.81))*2.9,xyz.y*.19));
        albedo*=(.73+.35*joint)*(.75+.45*fiber);
        N=normalize(N+vec3(0.,(band-.5)*.22,0.));
    }else if(m==38){
        vec2 st=vec2(dot(uv,vec2(.73,.58))*3.1,xyz.y*.91);
        float mark=tex(st*.58)*.46+tex(st*vec2(2.,.27))*.54;
        float scar=smoothstep(.54,.75,mark+sin(xyz.y*8.+uv.x*3.)*.12);
        albedo=mix(albedo*.92,vec3(.13,.12,.105),scar*.91);
    }else if(m==39){
        vec2 axis=abs(N.x)>abs(N.z)?vec2(0.,1.):vec2(1.,0.);
        float seam=abs(fract(dot(uv,axis)*3.2)-.5);
        albedo*=.74+.26*smoothstep(.04,.19,seam)+.12*tex(uv*.72);
        rough=.61;
    }else if(m==36){
        vec2 st=vec2(dot(uv,vec2(.81,.73))*.68,-xyz.y*.255);
        float bark=texture(biome,st,-.35).r;
        albedo*=.32+1.29*bark;
        N=normalize(N+vec3(bark-.5,.05,.5-bark)*.57);
    }else if(m==17){
        vec2 s=(xyz.xz+vec2(.59,1.31)*xyz.y)*.028;
        float patchy=tex(s), fine=tex(s*5.42),fine2=tex(s*11.5);
        float leaf=patchy*.5+fine*.34+fine2*.16;
        float border=dot(n.xy,n.xy);
        if(border>(.25+leaf*.97))discard;
        N=normalize(vec3(n.x*.82,n.y+.48,.51)+vec3(patchy-.5,fine-.5,fine2-.5)*1.85);
        albedo*=vec3(1.,1.08,.91)*(.18+1.43*leaf)*(.97+.44*n.y);
    }else if(m==1||m==13){
        // Tiled microrelief plus a much larger scan carrying repairs and tyre marks.
        vec2 t=mat2(.964,.266,-.266,.964)*uv;
        vec2 scan=t*.152+texture(variation,uv*.018).rb*.056;
        vec3 micro=texture(pavement,scan,-.52).rgb;
        vec3 field=texture(variation,uv*.049,-.42).rgb;
        float dust=field.r-.389;
        micro.b=mix(micro.b,.35,.48*smoothstep(.37,.66,field.b));
        float edge=smoothstep(.838,.998,abs(lateral));
        float lane=abs(abs(lateral)-.446);
        track=(1.-smoothstep(.023,.09,abs(lane-.129)))*smoothstep(.01,.04,abs(lateral));
        stone=micro.b;
        rough=clamp(.75+1.65*(texture(variation,scan).g-.77)+dust-.113*track,.27,.99);
        float pool=field.b+.33*dust-.055*track;
        film=wet?smoothstep(.345,.67,pool):0.;
        float grainLight=clamp(.98+1.65*(stone-.35)+1.19*dust,.31,1.67);
        vec3 tar=mix(vec3(.285,.291,.299),vec3(.429,.383,.318),edge*.81);
        tar*=grainLight*(1.-.125*track)*(.93+.145*field.b);
        if(m==13){
            float paint=smoothstep(.15,.36,stone+.51*dust);
            albedo=mix(tar,albedo*(.68+.36*stone),.915*paint);
        }else albedo=tar;
        bump=mat2(.964,-.266,.266,.964)*((micro.rg-vec2(.497))*vec2(1.,-1.));
        N=normalize(N+vec3(bump.x,0.,bump.y)*(.76-.64*film));
    }else if(m==2||m==10){
        float mountain=smoothstep(520.,600.,length(xyz.xz));
        if(xyz.x>420.&&xyz.x<890.&&abs(xyz.z-175.)<200.)mountain=0.;
        vec2 t=uv+xyz.y*vec2(.37,.91);
        vec2 side=vec2(dot(uv,vec2(.72,.68)),-xyz.y);
        float rock=texture(variation,side*mix(.115,.0065,mountain)).b;
        vec3 soil=texture(ground,t*mix(.207,.014,mountain)).rgb;
        float veg=texture(variation,uv*mix(.026,.005,mountain)).b;
        if(m==2) {
            float exposed=max(1.-smoothstep(.61,.875,N.y+.18*(veg-.5)),1.-smoothstep(1.4,4.8,xyz.y+1.7*veg));
            vec2 turf=texture(biome,uv*.235+xyz.y*.054,-.48).gb;
            float fresh=smoothstep(.03,.95,lateral+.54*(veg-.5)+.24*(turf.r-.5));
            vec3 earth=mix(vec3(.544,.421,.204)*(.33+turf.g),vec3(.253,.363,.129)*(.37+turf.r),fresh);
            earth*=.55+.91*soil.g;
            earth=mix(earth,soil*vec3(.83,.76,.55),smoothstep(.68,.89,veg));
            vec3 crag=mix(vec3(.24,.238,.226),vec3(.64,.568,.467),rock)*(.66+.69*soil.r);
            albedo=mix(earth,crag,exposed);
        }else{
            albedo*=mix(.48,1.48,rock)*(.53+.75*soil.g+.2*veg);
        }
        albedo*=.47+.53*smoothstep(.16,1.3,xyz.y+.32*rock);
        N=normalize(N+vec3(rock-.45,soil.r-.48,veg-.44)*.34);
    }else if(m==9){
        albedo*=.64+.67*tex((uv+xyz.y*vec2(.32,.81))*.16);
    }else if(m==19){
        vec2 roof=vec2(abs(N.z)>abs(N.x)?xyz.x:xyz.z,-xyz.y*2.1);
        float tile=texture(masonry,roof*vec2(.235,.405),-.45).b;
        albedo*=.38+.95*tile;
    }else if(m==21||m==24||(m>=27&&m<=29)){
        vec2 wall=vec2(abs(N.z)>abs(N.x)?xyz.x:xyz.z,-xyz.y);
        if(abs(N.y)>.5)wall=xyz.xz;
        vec3 detail=texture(masonry,wall*vec2(.209,.248),-.33).rgb;
        float weather=texture(masonry,wall*.071).r;
        albedo*=m==24?.43+.855*detail.g:.74+.29*detail.r+.135*weather;
        if(panel){
            float edge=abs(panelUV.y);
            albedo*=.74+.26*smoothstep(.0,.125,1.-edge);
            albedo*=.96+.04*detail.r;
        }
    }else if(m==23){
        vec2 p=abs(panelUV);
        float slat=sin(panelUV.y*68.);
        float mask=frame(p,vec2(.79,.91),.048)*(1.-band(p.y,.038,.02));
        albedo*=mix(1.09,.84+.21*slat*(1.-smoothstep(.02,.061,fwidth(panelUV.y))),mask);
        albedo*=.59+.41*frame(p,vec2(.94,.98),.028);
    }else if(m==22){
        vec2 p=panelUV;
        vec2 door=vec2(abs(p.x)-.465,abs(p.y+.11)-.388);
        float inset=frame(door,vec2(.348,.325),.021);
        albedo*=.58+.26*inset+.21*frame(door,vec2(.3,.286),.028)+.064*sin(93.*p.x);
        albedo=mix(albedo,vec3(.09,.077,.059),max(band(p.x,.018,.013),1.-frame(p,vec2(.93,.95),.01)));
        if(length((p-vec2(.126,-.122))*vec2(.59,1.))<.035)albedo=vec3(.98,.72,.34);
        if(p.y>.724)albedo=vec3(.21,.25,.253);
    }else if(m==25){
        vec2 p=vec2(dot(xyz.xz,vec2(1.)),xyz.y);
        float bar=abs(fract(p.x*6.5)-.5);
        if(bar>.103 && abs(panelUV.y)<.82)discard;
    }else if(m==26){
        float stripe=abs(fract((xyz.x+xyz.z)*2.46)-.5);
        albedo=mix(albedo,vec3(.94,.855,.722),smoothstep(.265,.285,stripe));
    }else if(m==12){
        vec2 wall=vec2(dot(uv,vec2(.89,.66)),xyz.y);
        vec3 age=texture(variation,wall*.113).rgb;
        albedo*=.79+.27*age.b+.19*age.r;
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
        float metalTone=max(max(albedo.r,albedo.g),albedo.b);
        float F=(m==4?.105:m==5?.43:m==6?(.28+.42*metalTone):.68);
        F+=(1.-F)*fres;
        float spec=pow(nh,m==5?210.:m==6?140.:420.)*shadeVal;
        if(m==6) env*=mix(vec3(.72),vec3(1.),metalTone);
        if(m==4){
            // Pigmented base coat, broad metallic lobe and a narrower clear coat.
            float up=smoothstep(-.48,.89,N.y);
            // Neutral metallic base lets the imported material retain its actual hue.
            // Highlights are warm sunlight, not a fixed red pigment tint.
            c=albedo*(skyLight*.52+vec3(1.0,.89,.77)*(.16+.38*nl*shadeVal));
            c+=mix(albedo,vec3(.44),.18)*vec3(.64,.59,.53)*pow(nh,28.)*shadeVal;
            F+=.09*up;
        }
        c=mix(c,env,min(F,1.))+vec3(1.,.91,.79)*spec*1.63;
        if(m==5){
            c=c*vec3(.43,.59,.72)+vec3(.009,.015,.023);
            c*=.77+.23*smoothstep(-.1,.62,R.y);
        }
        if(m==14)c*=vec3(.8,.065,.062);
    }else if(m==1||m==13){
        c+=vec3(1.,.802,.63)*pow(nh,mix(120.,24.,rough))*(.05+.16*(1.-rough)+.052*track)*shadeVal;
        vec2 d=xyz.xz-car.xy;
        vec2 ab=abs(vec2(dot(d,car.zw),dot(d,vec2(-car.w,car.z))));
        c*=.42+.58*smoothstep(.55,1.65,length(ab*vec2(.45,.89)));
    }else if(m==18){
        vec2 p=panelUV;
        float aa=clamp(max(fwidth(p.x),fwidth(p.y))*.52,.01,.15);
        vec3 R=reflect(-V,N);
        float bars=max(band(p.x,.039,aa),band(p.y-.412,.028,aa));
        float pane=frame(p,vec2(.914,.933),aa);
        float edge=frame(p,vec2(.857,.876),aa);
        vec2 parallax=vec2(dot(V,cross(vec3(0.,1.,0.),N)),V.y)*.31/max(.43,nv);
        vec2 room=p-parallax;
        float pleat=sin(41.*room.x+base.g*12.);
        float curtain=smoothstep(.21+.48*base.g,.48+.39*base.g,abs(room.x))*(.73+.16*pleat);
        float blind=smoothstep(.985-base.g*.49,1.-base.g*.49,room.y);
        vec3 glass=vec3(.041,.07,.085)+reflection(R)*(.142+.34*pow(1.-nv,3.));
        glass=mix(glass,vec3(.408,.398,.337),.59*curtain);
        glass=mix(glass,vec3(.24,.266,.24),blind);
        vec3 trim=vec3(.665,.613,.518)*(.66+.34*nl);
        if(wet){
            float lit=step(.67,base.r);
            vec3 inside=mix(vec3(.98,.472,.167),vec3(1.,.818,.49),base.g);
            inside*=.93-.42*curtain-.27*blind-.23*abs(room.y-.12);
            inside+=vec3(.33,.195,.097)*max(0.,1.-length(room-vec2(.0,.54)));
            glass=mix(glass*vec3(.31,.42,.73),inside,lit);
            trim*=vec3(.33,.36,.45);
        }
        glass*=.56+.44*edge;
        c=mix(vec3(.074,.066,.056),mix(glass,trim,bars),pane);
    }else if(m==11) c*=.71;
    else if(m==9||m==17||(m>=32&&m<=35))c+=albedo*vec3(.65,.54,.27)*pow(sunward,5.)*shadeVal;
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
    if(m==7||m==8){
        c=m==7?vec3(1.,.11,.027)+vec3(0.,.48,.29)*dynamics.x:albedo;
    }else if(m==27||m==28){
        vec2 v=vec2(abs(panelUV.x)*5.6-.93,(panelUV.y+1.)*(m==27?3.18:4.77)-1.89);
        float beam=exp(-abs(v.x)*3./(1.+abs(v.y))-.97*abs(v.y));
        c=c*vec3(.32,.37,.55)+albedo*vec3(1.19,.695,.263)*beam;
    }else if(m==30){
        c=vec3(1.,.844,.57);
    }else if(m==31){
        c=c*vec3(.33,.38,.53)+vec3(.24,.119,.042)*lateral;
    }else if(m==22){
        c=c*vec3(.91,.68,.41)+vec3(.71,.39,.13)*step(.73,panelUV.y);
    }else if(m==18){
        // Glazing already includes the room exposure and reflection above.
        c+=vec3(.022,.011,.005)*base.r;
    }else if(m==1||m==13){
        float grit=clamp(stone+.13,.12,.86);
        float wetness=.22+.62*film+.14*(1.-rough);
        vec3 r=reflect(-V,N);
        vec3 env=vec3(.145,.161,.29)+vec3(.871,.326,.19)*pow(max(0.,dot(r,L)),21.);
        if(dynamics.z>.5){
            vec4 q=mirroredVP*vec4(xyz,1.);
            vec2 coord=q.xy/max(q.w,.001)*.5+.5;
            vec2 sampleAt=coord+bump*(.111-.096*film);
            vec3 refl=texture(mirror,clamp(sampleAt,0.,1.)).rgb;
            float edge=max(abs(coord.x-.5),abs(coord.y-.5));
            float falloff=(1.-smoothstep(17.,49.,dist))*(1.-smoothstep(.46,.53,edge));
            env=mix(env,refl,falloff);
        }
        float fresnel=pow(1.-max(dot(N,V),.0),3.);
        float k=wetness*(.49+.45*fresnel);
        if(m==13) k*=.55;
        c=c*vec3(.33,.37,.48)+env*k*(.86+.24*grit);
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
    if(!mirrored && m!=8 && m!=7 && m!=5 && dist<76.){
        float road=(m==1||m==13)?1.:0.;
        if(along>2.05 && along<46. && abs(dot(clipPlane,vec4(xyz,1.)))<3.7){
            float spread=1.9+.27*along;
            float beam=1.-smoothstep(.17,1.,abs(abs(across)-.73)/spread);
            beam*=smoothstep(2.05,4.65,along)*(1.-smoothstep(6.,44.,along));
            c+=vec3(.36,.401,.43)*beam*mix(.34,clamp(dot(albedo,vec3(.9,1.66,.52)),.2,1.2),road);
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
 // Bounced daylight through the actual windshield lifts nearby black
 // upholstery without replacing the author's graphite material colors.
 if(cockpitLight.x>.5 && (m==0||m==11)) {
    float fill=1.-smoothstep(.45,1.65,dist);
    vec3 bounce=wet?vec3(.33,.37,.48):vec3(.64,.67,.72);
    c+=fill*(albedo*bounce+vec3(.012,.013,.017)*(wet?.5:1.));
 }
 c=mix(c,haze,air);
 c+=vec3(1.,.636,.268)*pow(sunward,15.)*min(.112,dist*.00118)*shadeVal*(wet?.27:1.);
 pixel=vec4(c,0.);
}
