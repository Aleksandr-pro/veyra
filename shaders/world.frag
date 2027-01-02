#version 300 es
precision highp float;
precision highp sampler2DShadow;
in vec3 xyz,n,localPos;
in vec4 base;
flat in highp int materialId;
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
uniform sampler2D pavement,variation,ground,panorama,winterPanorama;
uniform highp sampler2DArray earthColor,earthNrm,earthRelief,ruralColor,ruralNrm;
uniform vec4 vehicleDirt,quarryInfo,winterWeather;
uniform int terrainQuality;
out vec4 pixel;
uniform vec4 eye,sun,car,dynamics,cockpitLight,garageInfo;
uniform mat4 light,mirroredVP;
uniform vec4 clipPlane, lamps[4],windowClip;
uniform sampler2D mirror;
uniform sampler2D grain;
uniform sampler2DShadow shade;
float tex(vec2 p){return texture(grain,p).r;}
float quarryMask(vec2 p){
 vec2 q=(p-vec2(1450.,210.))/vec2(167.,135.);
 float r=length(q)+.021*sin(p.x*.082+p.y*.049)+.018*cos(p.y*.087-p.x*.037);
 return 1.-smoothstep(.98,1.20,r);
}
// VEYRA terrain material engine: photo-scanned materials are combined at metre,
// patch and grain scale. Shared natural ground is used on both sides of the
// road boundary, rather than painting an opaque brown strip over the terrain.
struct GroundSample { vec3 color; vec2 slope; float roughness; float height; float ao; float sunVis; };
vec2 soilDx,soilDy;
vec3 geoDx,geoDy;
GroundSample mixGround(GroundSample a,GroundSample b,float w) {
    w=clamp(w,0.,1.);
    // Height-aware mixing retains stones/vegetation above the soil instead of
    // averaging two contrasting photographs into a blurry flat color.
    float t=clamp(w+(b.height-a.height)*min(w,1.-w)*1.75,0.,1.);
    return GroundSample(mix(a.color,b.color,t),mix(a.slope,b.slope,t),mix(a.roughness,b.roughness,t),mix(a.height,b.height,t),mix(a.ao,b.ao,t),mix(a.sunVis,b.sunVis,t));
}
float soilHash(vec2 p){vec3 p3=fract(vec3(p.xyx)*.1031);p3+=dot(p3,p3.yzx+33.33);return fract((p3.x+p3.y)*p3.z);}
float soilNoise(vec2 p){
    vec2 i=floor(p),f=fract(p);vec2 u=f*f*(3.-2.*f);
    return mix(mix(soilHash(i),soilHash(i+vec2(1.,0.)),u.x),mix(soilHash(i+vec2(0.,1.)),soilHash(i+1.),u.x),u.y);
}
vec2 terrainWarp(vec2 p){
    // Continuous world-scale noise, not a high-frequency image: bounded
    // derivatives retain correct mipmaps instead of blurring the scans.
    vec2 a=vec2(soilNoise(p*.21+vec2(17.,3.)),soilNoise(p*.21+vec2(91.,42.)))-.5;
    vec2 b=vec2(soilNoise(p*.071+vec2(73.,4.)),soilNoise(p*.071+vec2(9.,65.)))-.5;
    return p+a*.64+b*1.60;
}
GroundSample scanGround(vec2 p,float layer,float scale,float angle,vec3 V,vec3 N,float dist) {
    float cs=cos(angle),sn=sin(angle);mat2 rot=mat2(cs,sn,-sn,cs);
    // Changing the local phase over many metres prevents a visible tile grid.
    // Small warp at a second scale breaks straight diagonal repeat lines.
    vec2 st=rot*p*scale+vec2(.17,.43)*layer;
    vec2 dx=rot*soilDx*scale,dy=rot*soilDy*scale;
    vec2 detail=vec2(.5,1.);
    float sunVis=1.;
    if((layer>=5.9||abs(layer-1.)<.1) && dist<125.){
        float relLayer=abs(layer-1.)<.1?2.:layer>=8.?layer-5.:layer-6.;
        detail=mix(textureGrad(earthRelief,vec3(st,relLayer),dx,dy).rg,vec2(.5,1.),smoothstep(85.,125.,dist));
        // Bounded 2-sample micro-parallax from the *actual* height scan.
        // Fade gracefully at distance/grazing angles; collision geometry is
        // kept independent of sub-centimetre shading.
        float near=terrainQuality>0?(1.-smoothstep(terrainQuality==2?9.:5.,terrainQuality==2?25.:13.,dist))*smoothstep(.43,.86,N.y):0.;
        if(near>.005){
            if(abs(layer-8.)<.1){
                // Fine limestone stones: ray intersection through the
                // corrected, normal-derived heightfield. 5 bounded steps,
                // interpolated hit, two optional local sun-occlusion taps.
                // Fades by distance; Eco retains original normal/AO cost.
                vec2 origin=st;
                vec2 ray=rot*V.xz/max(.22,abs(dot(V,N)))*scale*.045*near;
                ray*=min(1.,.045/max(length(ray),.0001));
                float last=textureGrad(earthRelief,vec3(origin+ray*.5,relLayer),dx,dy).r-1.;
                float tHit=1.;
                for(int stepIndex=1;stepIndex<=5;stepIndex++){
                    float t=float(stepIndex)*.2;
                    vec2 q=origin+ray*(.5-t);
                    float delta=textureGrad(earthRelief,vec3(q,relLayer),dx,dy).r-(1.-t);
                    if(delta>=0.){
                        tHit=t-.2+.2*clamp(-last/max(delta-last,.0001),0.,1.);
                        break;
                    }
                    last=delta;
                }
                st=origin+ray*(.5-tHit);
                detail=textureGrad(earthRelief,vec3(st,relLayer),dx,dy).rg;
                if(dot(sun.xyz,N)>.10){
                    vec2 lightRay=rot*sun.xz/max(.22,dot(sun.xyz,N))*scale*.065;
                    lightRay*=min(1.,.06/max(length(lightRay),.0001));
                    float h1=textureGrad(earthRelief,vec3(st+lightRay*.12,relLayer),dx,dy).r;
                    float h2=textureGrad(earthRelief,vec3(st+lightRay*.28,relLayer),dx,dy).r;
                    float obstruction=max(h1-detail.r-.12,h2-detail.r-.28);
                    // Separate direct-light visibility from ambient
                    // occlusion. A nearby higher stone can block the sun,
                    // without modifying the approved RGB or global light.
                    sunVis=1.-near*min(.75,max(obstruction,0.)*3.2);
                }
            }else{
                vec2 view=rot*V.xz/max(.34,abs(dot(V,N)));
                vec2 shift=view*scale*.027*near;
                st+=shift*(detail.r-.5);
                vec2 second=textureGrad(earthRelief,vec3(st,relLayer),dx,dy).rg;
                st+=shift*(second.r-detail.r)*.6;
                detail=second;
            }
        }
    }
    vec3 color=textureGrad(earthColor,vec3(st,layer),dx,dy).rgb;
    vec3 nr=textureGrad(earthNrm,vec3(st,layer),dx,dy).rgb;
    vec2 slope=transpose(rot)*(nr.rg*2.-1.);
    // This particular approved scan encodes the height gradient rather
    // than the outward surface normal: both XY channels correlate +0.89
    // with the corrected rock height derivatives. The outward-facing
    // normal must oppose that gradient; only the fine limestone layer.
    if(abs(layer-8.)<.1)slope=-slope;
    // Neutral daylight material colors, not baked illumination; retain the
    // scan's pebble highlights and dark pores, with bounded mineral contrast.
    // Layer 0 is the user-approved gravel road base color.
    if(layer>.5 && abs(layer-7.)>.1 && (layer<7.9||layer>10.1) && abs(layer-2.)>.1 && abs(layer-3.)>.1 && abs(layer-4.)>.1)color*=mix(.91,1.14,detail.r);
    return GroundSample(color,slope,nr.b,detail.r,detail.g,sunVis);
}
vec3 terrainField(vec2 p){
    vec3 a=vec3(soilNoise(p*.063+vec2(11.,-8.)),soilNoise(p*.109+vec2(26.,57.)),soilNoise(p*.19+vec2(91.,19.)));
    vec3 b=texture(variation,p*.108).rgb;
    return mix(a,b,.15);
}
// Fictional limestone excavation: distinguish loose angular fragments,
// fine crushed carbonate dust and the freshly cut stratified bedrock.
float quarryRadius(vec2 p){
    vec2 q=(p-vec2(1450.,210.))/vec2(167.,135.);
    return length(q)+.021*sin(p.x*.082+p.y*.049)+.018*cos(p.y*.087-p.x*.037);
}
float quarryTalus(vec2 p){
    float r=quarryRadius(p),a=atan(p.y-210.,p.x-1450.);
    r+=.011*sin(a*11.+.8)+.006*sin(a*27.-.9)+.005*sin(p.x*.31-p.y*.16);
    float t=max(max(1.-smoothstep(0.,.065,abs(r-.436)),1.-smoothstep(0.,.065,abs(r-.655))),1.-smoothstep(0.,.065,abs(r-.85)));
    return t*(.49+.51*soilNoise(p*.098));
}
float quarryPile(vec2 p){
    float g=0.;
    g=max(g,1.-smoothstep(.22,1.05,length((p-vec2(1463.,174.))/vec2(8.8,6.2))));
    g=max(g,1.-smoothstep(.22,1.05,length((p-vec2(1490.,173.))/vec2(10.4,7.1))));
    g=max(g,1.-smoothstep(.22,1.05,length((p-vec2(1429.,237.))/vec2(6.5,4.8))));
    g=max(g,1.-smoothstep(.22,1.05,length((p-vec2(1544.,215.))/vec2(7.5,6.))));
    return g;
}
vec2 machineTracks(vec2 p){
    if(quarryInfo.z<.5)return vec2(0.);
    vec2 q=p-quarryInfo.xy;
    // Both crawler belts align with the actual excavator. A tapered 21 m
    // approach scar with irregular compressed ridges: no coplanar decals.
    float z=q.y;float offset=.10*sin(z*.39)*(1.-smoothstep(1.,6.,abs(z)));
    float side=abs(abs(q.x-offset)-1.17);
    float width=(1.-smoothstep(.35,.52,side))*smoothstep(-5.,-1.2,z)*(1.-smoothstep(15.,22.,z));
    float aa=max((abs(soilDx.y)+abs(soilDy.y))*2.8,.045);
    float pads=1.-smoothstep(.12,.12+min(.23,aa),abs(fract(z/.356)-.5));
    pads*=1.-smoothstep(.20,.31,aa);
    return vec2(width,width*pads);
}
// Same world-space source UV as the extracted visual stone geometry.
vec2 looseLimestoneUv(vec2 p){
    return p*.58+vec2(.12*sin(p.x*.11+p.y*.10),.16*sin(p.x*.08-p.y*.09));
}
float looseLimestonePatch(vec2 p){
    float a=.55+.30*sin((p.x-1450.)*.095+(p.y-210.)*.047)
        +.20*sin((p.x-1450.)*.047-(p.y-210.)*.082)
        +.10*sin((p.x+p.y)*.22);
    return smoothstep(.44,.63,a);
}
GroundSample looseLimestone(vec2 p,vec3 N,float dist){
    vec2 uv=looseLimestoneUv(p);
    vec2 dx=soilDx*.58,dy=soilDy*.58;
    vec3 color=textureGrad(earthColor,vec3(uv,18.),dx,dy).rgb;
    vec3 nr=textureGrad(earthNrm,vec3(uv,18.),dx,dy).rgb;
    // Source normal orientation measured against the actual derived height:
    // conventional X, reversed Y. No color or roughness manipulation.
    vec2 slope=(nr.rg*2.-1.)*vec2(1.,-1.);
    vec2 h=vec2(.5,1.);float sunVis=1.;
    if(dist<100.){
        h=mix(textureGrad(earthRelief,vec3(uv,13.),dx,dy).rg,vec2(.5,1.),smoothstep(75.,100.,dist));
        float near=terrainQuality>0?(1.-smoothstep(7.,19.,dist)):0.;
        if(near>.005&&dot(sun.xyz,N)>.10){
            vec2 ray=sun.xz/max(.24,dot(sun.xyz,N))*.58*.045;
            ray*=min(1.,.06/max(length(ray),.0001));
            float obstruction=textureGrad(earthRelief,vec3(uv+ray*.22,13.),dx,dy).r-h.r-.22;
            sunVis=1.-near*min(.65,max(obstruction,0.)*2.8);
        }
    }
    return GroundSample(color,slope,nr.b,h.r,h.g,sunVis);
}
GroundSample quarryFloor(vec2 p,vec2 st,vec3 field,vec3 V,vec3 N,float dist,float roadWear,float roadEdge){
    // Coarse debris is concentrated at the foot of the benches and in
    // stockpiles. Haul lanes expose fine stone dust, not organic brown mud.
    float talus=quarryTalus(p),pile=quarryPile(p);
    float naturalMix=clamp(.24+field.g*.44+talus*.50+pile*.64,.18,.96);
    float laneMix=clamp(.13+.44*field.r+.44*roadEdge-.25*roadWear,.07,.87);
    float coarse=roadWear>=0.?laneMix:naturalMix;
    float seam=soilNoise(p*.37+vec2(71.,13.));
    coarse=clamp(coarse+(seam-.5)*.30,0.,1.);
    // Preserve the two approved limestone photographs. Sharpen actual
    // deposition coverage instead of averaging light gravel into brown rock.
    // Keep mixed transitions and existing compacted tyre marks.
    coarse=smoothstep(.28,.72,coarse);
    GroundSample ground;
    if(coarse>=.999)ground=scanGround(st,9.,.43,-.71,V,N,dist);
    else{
        float alternate=looseLimestonePatch(p);
        GroundSample fine;
        if(alternate>=.999)fine=looseLimestone(p,N,dist);
        else if(alternate<=.001)fine=scanGround(st,8.,.50,.14,V,N,dist);
        else fine=mixGround(scanGround(st,8.,.50,.14,V,N,dist),looseLimestone(p,N,dist),alternate);
        if(coarse<=.001)ground=fine;
        else ground=mixGround(fine,scanGround(st,9.,.43,-.71,V,N,dist),coarse);
    }
    if(roadWear>=0.)ground.color*=1.-.12*roadWear;
    vec2 marks=machineTracks(p);
    ground.color*=1.-marks.x*.15-marks.y*.17;
    ground.roughness=mix(ground.roughness,.72,marks.x*.45);
    ground.ao=mix(ground.ao,.65,marks.y*.45);
    return ground;
}
struct CliffSample {vec3 c;vec2 nr;float ao;float roughness;};
CliffSample sampleCliff(vec2 st,vec2 dx,vec2 dy, vec2 view,float dist){
    vec2 detail=textureGrad(earthRelief,vec3(st,5.),dx,dy).rg;
    float clos=terrainQuality>0?(1.-smoothstep(8.,27.,dist)):0.;
    if(clos>.005){st+=clamp(view,vec2(-2.),vec2(2.))*(detail.r-.50)*.042*clos;detail=textureGrad(earthRelief,vec3(st,5.),dx,dy).rg;}
    vec3 color=textureGrad(earthColor,vec3(st,10.),dx,dy).rgb;
    vec3 nr=textureGrad(earthNrm,vec3(st,10.),dx,dy).rgb;
    // Exact supplied quarry-wall RGB; relief/lighting provide depth.
    return CliffSample(color,nr.rg*2.-1.,detail.g,nr.b);
}
// Moss remains in flatter/moister patches; exposed rock dominates steep cut
// faces. Selection is continuous in world-space, not tied to camera or LOD.
float exposedRock(vec3 N,float pit){
    float moisture=soilNoise(xyz.xz*.055+xyz.y*vec2(.021,.093));
    float cover=soilNoise(xyz.xz*.17+xyz.y*vec2(.067,-.081));
    float steep=1.-abs(N.y);
    return smoothstep(.39,.71,.38*steep+.43*moisture+.19*cover+.14*pit);
}
CliffSample approvedRockPlane(vec2 st,vec2 dx,vec2 dy,vec2 view,float dist,float layer,float rel){
    float close=terrainQuality>0?(1.-smoothstep(terrainQuality==2?10.:5.,terrainQuality==2?30.:17.,dist)):0.;
    vec2 hvec=vec2(.5,1.);
    if(dist<125.){
        vec2 v=clamp(view,vec2(-2.),vec2(2.));
        hvec=textureGrad(earthRelief,vec3(st,rel),dx,dy).rg;
        if(close>.005){
            vec2 shift=v*.045*close;
            st+=shift*(hvec.r-.5);
            vec2 h2=textureGrad(earthRelief,vec3(st,rel),dx,dy).rg;
            st+=shift*(h2.r-hvec.r)*.5;
            hvec=h2;
        }
        hvec=mix(hvec,vec2(.5,1.),smoothstep(85.,125.,dist));
    }
    vec3 c=textureGrad(earthColor,vec3(st,layer),dx,dy).rgb;
    vec3 nr=textureGrad(earthNrm,vec3(st,layer),dx,dy).rgb;
    return CliffSample(c,nr.rg*2.-1.,hvec.g,nr.b);
}
CliffSample rockPlane(vec2 st,vec2 dx,vec2 dy,vec2 view,float dist,float exposure){
    // Only sample both variants in the transition zone (no new samplers).
    if(exposure<=.002)return approvedRockPlane(st,dx,dy,view,dist,5.,11.);
    if(exposure>=.998)return approvedRockPlane(st,dx,dy,view,dist,17.,12.);
    CliffSample a=approvedRockPlane(st,dx,dy,view,dist,5.,11.);
    CliffSample b=approvedRockPlane(st,dx,dy,view,dist,17.,12.);
    return CliffSample(mix(a.c,b.c,exposure),mix(a.nr,b.nr,exposure),mix(a.ao,b.ao,exposure),mix(a.roughness,b.roughness,exposure));
}
void approvedRock(inout vec3 N,inout vec3 albedo,inout float ao,inout float rough,vec3 V,float dist,float amount,float pit){
    vec3 wt=pow(abs(N)+.001,vec3(6.));wt/=dot(wt,vec3(1.));
    vec3 c=vec3(0.),bump=vec3(0.);float occ=0.,r=0.,total=0.;
    float exposure=exposedRock(N,pit),sc=.50;
    if(wt.x>.015){
        CliffSample a=rockPlane(terrainWarp(xyz.zy)*sc+vec2(.18,.62),geoDx.zy*sc,geoDy.zy*sc,V.zy/max(.30,abs(N.x)),dist,exposure);
        c+=a.c*wt.x;bump+=vec3(0.,a.nr.y,a.nr.x*sign(N.x))*wt.x;occ+=a.ao*wt.x;r+=a.roughness*wt.x;total+=wt.x;
    }
    if(wt.y>.015){
        CliffSample a=rockPlane(terrainWarp(xyz.xz)*sc,geoDx.xz*sc,geoDy.xz*sc,V.xz/max(.30,abs(N.y)),dist,exposure);
        c+=a.c*wt.y;bump+=vec3(a.nr.x,0.,a.nr.y)*wt.y;occ+=a.ao*wt.y;r+=a.roughness*wt.y;total+=wt.y;
    }
    if(wt.z>.015){
        CliffSample a=rockPlane(terrainWarp(xyz.xy+vec2(43.,17.))*sc+vec2(.76,.21),geoDx.xy*sc,geoDy.xy*sc,V.xy/max(.30,abs(N.z)),dist,exposure);
        c+=a.c*wt.z;bump+=vec3(a.nr.x*sign(N.z),a.nr.y,0.)*wt.z;occ+=a.ao*wt.z;r+=a.roughness*wt.z;total+=wt.z;
    }
    total=max(total,.015);
    albedo=mix(albedo,c/total,amount);
    ao=mix(ao,occ/total,amount);
    rough=mix(rough,r/total,amount);
    N=normalize(N+bump/total*amount*.87);
}
void quarryCliff(inout vec3 N,inout vec3 albedo,inout float ao,inout float rough,vec3 V,float dist,float amount){
    float legacy=1.-smoothstep(.30,.45,soilNoise(xyz.xz*.043+xyz.y*vec2(.081,.066)));
    if(legacy<.998)approvedRock(N,albedo,ao,rough,V,dist,amount*(1.-legacy)/max(1.-amount*legacy,.002),1.);
    if(legacy<=.002)return;
    amount*=legacy;
    // The actual side scan has near-horizontal strata. Triplanar projection
    // follows physical world metres; a slow phase variation breaks the grid.
    vec3 wt=pow(abs(N)+.001,vec3(6.));wt/=dot(wt,vec3(1.));
    vec2 stx=vec2(xyz.z+soilNoise(xyz.xz*.13)*.67,xyz.y)*.56;
    vec2 stz=vec2(xyz.x+soilNoise(xyz.xz*.11+19.)*.67,xyz.y)*.56;
    vec2 sty=terrainWarp(xyz.xz)*.56;
    CliffSample a=sampleCliff(stx,geoDx.zy*.56,geoDy.zy*.56,V.zy/max(.28,abs(N.x)),dist);
    CliffSample b=sampleCliff(sty,geoDx.xz*.56,geoDy.xz*.56,V.xz/max(.28,abs(N.y)),dist);
    CliffSample c=sampleCliff(stz,geoDx.xy*.56,geoDy.xy*.56,V.xy/max(.28,abs(N.z)),dist);
    vec3 rock=a.c*wt.x+b.c*wt.y+c.c*wt.z;
    vec3 bump=(vec3(0.,a.nr.y,a.nr.x)*wt.x+vec3(b.nr.x,0.,b.nr.y)*wt.y+vec3(c.nr.x,c.nr.y,0.)*wt.z);
    albedo=mix(albedo,rock,amount);
    ao=mix(ao,mix(.43,1.,dot(vec3(a.ao,b.ao,c.ao),wt)),amount);
    rough=mix(rough,dot(vec3(a.roughness,b.roughness,c.roughness),wt),amount);
    N=normalize(N+bump*amount*.81);

}
// Ground explicitly marked as grass keeps the photographed grass/soil
// coverage on moderate slopes. Bare rock faces and quarry geometry stay
// on their existing material paths; no hue or lighting multiplier.
float grassSlopeRetention(vec2 p,vec3 N){
    return p.x<=1060.?smoothstep(.43,.83,abs(N.y)):0.;
}
GroundSample naturalGround(vec2 p,vec2 st,vec3 field,vec3 V,vec3 N,float dist){
    float pit=p.x>1060.?quarryMask(p):0.;
    if(pit>.999)return quarryFloor(p,st,field,V,N,dist,-1.,0.);
    float forest=p.x>1060.?1.:0.;
    float exposed=1.-smoothstep(.48,.93,abs(N.y));
    float patchiness=smoothstep(.29,.76,field.g);
    GroundSample litter=scanGround(st,3.,.56,.38,V,N,dist);
    GroundSample turf=scanGround(st,7.,1.,-.63,V,N,dist);
    if(forest>0.&&pit<.4&&field.r<.44)litter=mixGround(litter,scanGround(st,4.,.51,-.77,V,N,dist),1.-smoothstep(.18,.44,field.r));
    // Forest litter uses the approved source RGB, without green paint or gamma.
    // Previously grass was only 18–56% of even meadow surfaces, so the
    // much brighter beige litter dominated its green and brown regions.
    // A meadow is chiefly the supplied grass+soil photograph. In forest
    // keep leaf litter dominant except in already-grassy clearings.
    float turfCoverage=forest>0.?patchiness*.61+.30*smoothstep(.48,.95,patchiness):.84+.16*patchiness;
    GroundSample veg=mixGround(litter,turf,turfCoverage);
    GroundSample rocky=scanGround(st,6.,.54,.254,V,N,dist);
    rocky.color=mix(rocky.color,rocky.color*vec3(1.08,1.06,1.02),pit*.45);
    rocky.color=pow(max(rocky.color,vec3(.001)),vec3(.87))*mix(.92,1.12,field.b);
    float stones=max(pit*(.76+.24*patchiness),exposed*.68*(1.-.58*grassSlopeRetention(p,N)));
    GroundSample outp=mixGround(veg,rocky,stones);
    if(pit>.001)outp=mixGround(outp,quarryFloor(p,st,field,V,N,dist,-1.,0.),pit);
    return outp;
}
vec3 groundNormal(vec3 N,vec2 slope,float strength){
    vec3 T=normalize(vec3(1.,0.,0.)-N*N.x+vec3(0.,.0001,0.));
    vec3 B=normalize(cross(T,N));
    vec2 s=slope*strength;
    return normalize(N*sqrt(max(.13,1.-dot(s,s)))+T*s.x+B*s.y);
}
float shadow(vec3 N,float dist){
 if(dist>86.||sun.w<.5) return 1.;
 vec3 p=(light*vec4(xyz+N*.063,1.)).xyz*.5+.5;
 float f=max(abs(p.x-.5),abs(p.y-.5));
 if(f>.499) return 1.;
 p.z-=mix(.00142,.0018+.0017*(1.-max(dot(N,sun.xyz),0.)),winterWeather.x);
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
 if(winterWeather.x>.001){
    // Captured overcast environment brings snowy tree reflections, broad
    // skylight highlights and neutral grey-blue paint, not a warm blue dome.
    vec3 frost=textureLod(winterPanorama,st,.50+winterWeather.y*.75).rgb;
    frost*=mix(.72,1.13,smoothstep(-.35,.10,r.y));
    frost=mix(frost,vec3(.82,.87,.93)*(.80+.18*r.y),smoothstep(.23,.79,r.y)*.72);
    c=mix(c,mix(frost,vec3(.80,.86,.94),.08+.08*(1.-smoothstep(-.35,.10,r.y))),winterWeather.x);
 }
 return c;
}

// Coastal scan sampler in metric units; gradients remain valid even inside
// height/slope branches, and parallax is limited to close, non-grazing views.
struct CoastPbr {vec3 color;vec2 normal;float roughness;float ao;};
CoastPbr coastPlane(vec2 p,vec2 dx,vec2 dy,vec2 view,vec3 N,vec3 V,float dist,float layer,float relLayer,float scale){
    vec2 uv=p*scale;dx*=scale;dy*=scale;
    vec2 heightAo=vec2(.5,1.);
    float near=terrainQuality>0?(1.-smoothstep(terrainQuality==2?10.:5.,terrainQuality==2?29.:17.,dist)):0.;
    if(dist<100.){
        heightAo=textureGrad(earthRelief,vec3(uv,relLayer),dx,dy).rg;
        if(near>.002){
            vec2 shift=view*scale*.036*near/max(.42,abs(dot(N,V)));
            uv+=shift*(heightAo.r-.5);
            vec2 extra=textureGrad(earthRelief,vec3(uv,relLayer),dx,dy).rg;
            uv+=shift*(extra.r-heightAo.r)*.57;
            heightAo=extra;
        }
        heightAo=mix(heightAo,vec2(.5,1.),smoothstep(75.,100.,dist));
    }
    vec3 col=textureGrad(earthColor,vec3(uv,layer),dx,dy).rgb;
    vec3 nrm=textureGrad(earthNrm,vec3(uv,layer),dx,dy).rgb;

    // The two supplied coast normal maps use the same height-gradient
    // convention (matching derived height derivatives). Decode outward normals.
    return CoastPbr(col,-(nrm.rg*2.-1.),nrm.b,heightAo.g);
}
struct CoastStone {vec3 color;vec3 normal;float roughness;float ao;};
CoastStone coastRock(vec3 N,vec3 V,float dist){
    vec3 weights=pow(abs(N)+.0001,vec3(5.));weights/=dot(weights,vec3(1.));
    vec3 color=vec3(0.),d=vec3(0.);float rough=0.,ao=0.,total=0.;
    // True normal-weighted triplanar projections: vertical cliffs never
    // inherit stretched horizontal texture coordinates.
    float scale=.50;
    if(weights.x>.02){
        CoastPbr r=coastPlane(xyz.zy+vec2(.37,.21),geoDx.zy,geoDy.zy,V.zy,N,V,dist,15.,9.,scale);
        color+=r.color*weights.x;d+=vec3(0.,r.normal.y,r.normal.x*sign(N.x))*weights.x;
        rough+=r.roughness*weights.x;ao+=r.ao*weights.x;total+=weights.x;
    }
    if(weights.y>.02){
        CoastPbr r=coastPlane(xyz.xz+vec2(.16,.81),geoDx.xz,geoDy.xz,V.xz,N,V,dist,15.,9.,scale);
        color+=r.color*weights.y;d+=vec3(r.normal.x,0.,r.normal.y)*weights.y;
        rough+=r.roughness*weights.y;ao+=r.ao*weights.y;total+=weights.y;
    }
    if(weights.z>.02){
        CoastPbr r=coastPlane(xyz.xy+vec2(.73,.41),geoDx.xy,geoDy.xy,V.xy,N,V,dist,15.,9.,scale);
        color+=r.color*weights.z;d+=vec3(r.normal.x*sign(N.z),r.normal.y,0.)*weights.z;
        rough+=r.roughness*weights.z;ao+=r.ao*weights.z;total+=weights.z;
    }
    color/=max(total,.02);d/=max(total,.02);rough/=max(total,.02);ao/=max(total,.02);
    // Independent broad mineral variation and angled strata; the actual
    // scanned color supplies cracks and mineral grain at close distances.
    float broad=texture(variation,xyz.xz*.047+xyz.y*vec2(.024,.019)).r;
    // Existing scanned fractured rock provides broad weathered faces;
    // new seaside scan retains its coarse mineral pores at physical scale.
    vec3 rockN=N;
    approvedRock(rockN,color,ao,rough,V,dist,dist<75.?(.16+.20*broad):.28,0.);
    d+=rockN-N;
    return CoastStone(color,normalize(N+d*.57),rough,ao);
}

void main(){
 int m=materialId;
 bool wet=dynamics.y>.5;
 bool mirrored=dynamics.w>.5;
 if(dynamics.w>2.5){
    if(dot(windowClip,vec4(xyz,1.))<.012) discard;
 }else if(dynamics.w>1.5){
    if(xyz.y<0.)discard;
 }else if(mirrored&&(m==1||m==13||m==2||m==40||m==90||m==91||m==206||m==100||dot(clipPlane,vec4(xyz,1.))<.003))discard;
 bool panel=m==18||m==22||m==23||m==25||(m>=27&&m<=29);
 vec3 N=normalize(panel?vec3(n.x,0.,n.z):n),V=eye.xyz-xyz;
 float dist=length(V);V/=max(dist,.01);
 if(dot(N,V)<0.) N=-N;
 vec3 L=sun.xyz;
 vec3 H=normalize(V+L);
 float sunward=max(0.,dot(-V,L));
 vec3 albedo=base.rgb;
 vec2 uv=xyz.xz;
 // Capture gradients before any conditional material sampling. This avoids
 // undefined derivatives at height-dependent blends or parallax branches.
 soilDx=dFdx(uv);soilDy=dFdy(uv);geoDx=dFdx(xyz);geoDy=dFdy(xyz);
 float shadeVal=1.,localStoneSun=1.;
 float stone=.35, rough=.76, film=0., track=0., soilAO=1.;
 vec2 bump=vec2(0.);
 vec3 c=albedo;
 if(m==15){pixel=vec4(.027,.023,.026,base.r);return;}
 else if(m==42){float a=1.-smoothstep(.02,1.,length(n.xy));vec3 wetColor=mix(vec3(.66,.76,.80),vec3(.42,.30,.20),base.g);pixel=vec4(wetColor,a*base.r*.68);return;}
 else if(m==102||m==103||m==104){
    float d=length(n.xy);float a=1.-smoothstep(m==102?.18:.12,1.,d);
    float fluff=m==102?.68+.32*tex(n.xy*2.8+xyz.xz*.7):1.;
    pixel=vec4(mix(vec3(.78,.85,.91),vec3(.98,.99,1.),fluff),a*base.r*(m==102?.72:.98));return;
 }
 else if(m==105){
    float edge=1.-smoothstep(.77,1.02,abs(n.x));
    float lug=1.-smoothstep(.09,.23,abs(fract(n.y*2.80+abs(n.x)*.85)-.5));
    float flute=1.-smoothstep(.08,.20,abs(fract(n.x*3.25)-.5));
    vec3 packedSnow=mix(vec3(.55,.61,.66),vec3(.69,.74,.78),base.g);
    pixel=vec4(packedSnow*(1.-.18*lug-.10*flute),base.r*edge*(.42+.23*lug));return;
 }
 else if(m==43){pixel=vec4(vec3(.44,.34,.24),base.r);return;}
 else if(m==44){vec3 dirt=mix(vec3(.30,.22,.14),vec3(.135,.091,.064),base.g);if(xyz.x>1060.)dirt=mix(dirt,mix(vec3(.55,.52,.44),vec3(.30,.29,.26),base.g),quarryMask(xyz.xz));pixel=vec4(dirt,base.r);return;}
 else if(m==16||m==41){
    float a=1.-smoothstep(.08,1.,length(n.xy));
    if(m==41){float fluff=.62+.38*tex(n.xy*2.4+xyz.xz*.49);vec3 dustColor=mix(vec3(.71,.59,.45),vec3(.91,.78,.60),pow(sunward,2.));if(xyz.x>1060.)dustColor=mix(dustColor,mix(vec3(.74,.72,.66),vec3(.94,.89,.78),pow(sunward,2.)),quarryMask(xyz.xz));pixel=vec4(dustColor,a*base.r*.54*fluff);}
    else pixel=vec4(.87,.81,.72,a*base.r*.24);
    return;
 }
 else if(m==7||m==8){
    c=(m==7?vec3(1.,.125,.05)+vec3(.31,.45,.31)*dynamics.x:albedo);
 }else{
    if((m>=32&&m<=35)||m==106){
        vec2 st=(vec2(m==106?1.5:float(m-32)+.5,1.5)+n.xy*.49)*vec2(.25,.5);
        // Bound the LOD so neighbouring atlas cells cannot bleed into the silhouette.
        vec2 dx=dFdx(st),dy=dFdy(st);
        float mip=clamp(log2(max(length(dx*vec2(1024.,512.)),length(dy*vec2(1024.,512.))))-.42,0.,4.4);
        vec3 mask=textureLod(foliage,st,mip).rgb;
        if(mask.r<.46-.18*smoothstep(26.,142.,dist))discard;
        float lit=mask.g/mask.r;
        albedo=mix(albedo,vec3(.31,.21,.118),mask.b/mask.r)*(.16+lit*1.55)*(.96+.27*n.y);
        N=normalize(vec3(n.x,.53+n.y,.32)+vec3(.81,.65,-1.13)*(lit-.53));
        if(m==106){
            float snowMask=smoothstep(.46,.78,lit*.83+n.y*.23+tex(xyz.xz*1.7+xyz.y*.82)*.19);
            snowMask*=1.-.58*clamp(mask.b/mask.r,0.,1.);
            vec3 frost=mix(vec3(.71,.79,.84),vec3(.94,.97,.99),clamp(lit,0.,1.));
            albedo=mix(albedo*vec3(.48,.77,.63),frost,snowMask*.91);
            soilAO=mix(.62,1.,smoothstep(.23,.76,lit));
            rough=.84;
        }
    }else if(m>=200&&m<=205){
        float grain=tex(xyz.xz*5.7+xyz.y*3.2);
        if(m==200){
            float band=(1.-smoothstep(.10,.19,xyz.y))*smoothstep(.035,.085,xyz.y);
            float under=1.-smoothstep(-.03,.065,xyz.y);
            albedo=mix(albedo*(.94+.10*grain),vec3(.10,.16,.20),band*.85);
            albedo=mix(albedo,vec3(.14,.23,.25),under*.82);rough=.25;
        }else if(m==201){albedo*=.38;rough=.13;}
        else if(m==202){albedo*=.91+.14*grain;rough=.88;}
        else if(m==203){
            vec3 wood=texture(ruralColor,vec3(uv*.95,0.)).rgb;
            albedo=wood;rough=.81;
        }else if(m==204){albedo*=.9+.15*grain;rough=.37;}
        else{rough=.91;}
    }else if(m==40){
        vec3 fld=terrainField(uv);
        vec2 st=terrainWarp(uv);
        float pit=uv.x>1060.?quarryMask(uv):0.;
        float moisture=base.b;
        float edgeNoise=texture(variation,uv*.61).r;
        float d=abs(lateral);
        float edge=smoothstep(.59,.98,d+(fld.r-.5)*.19+(edgeNoise-.5)*.15);
        float wearWidth=.064+.045*fld.g;
        float trackShift=.023*(fld.r-.5);
        float wheelTrack=(1.-smoothstep(wearWidth,wearWidth+.061,abs(d+trackShift-.204)))*(.58+.42*fld.b);
        // Wider industrial haul tyre lanes appear intermittently inside the
        // quarry only, alongside the ordinary car tracks.
        float truckTrack=(1.-smoothstep(.039,.095,abs(d-.346)))*smoothstep(.30,.76,soilNoise(uv*.18+vec2(37.,17.)));
        wheelTrack=max(wheelTrack,truckTrack*pit*.87);
        float centerGrowth=(1.-smoothstep(.015,.104,d))*smoothstep(.50,.82,fld.g)*smoothstep(.39,.76,soilNoise(uv*.47))*.81*(1.-pit);
        float loose=clamp(base.r+(fld.r-.5)*.66+.09*(1.-wheelTrack),0.,1.);
        GroundSample dirt;
        float muddy=wet?clamp((.23+.74*moisture)*(1.-loose*.50),0.,1.):.025*moisture;
        if(pit>.999){
            dirt=quarryFloor(uv,st,fld,V,N,dist,wheelTrack,edge);
            if(wet)dirt.color*=mix(.98,.84,muddy);
        }else{
        GroundSample pack=scanGround(st,0.,.50,.34,V,N,dist);
        GroundSample grit=scanGround(st,1.,.36,-.22,V,N,dist);
        grit.color=clamp((pow(max(grit.color,vec3(.001)),vec3(.86))-.32)*1.23+.36,0.,1.);
        float rockBank=smoothstep(.32,.77,fld.r)*smoothstep(.26,.73,fld.b)*(.70+.24*pit);
        if(rockBank>.018){
            GroundSample shards=scanGround(st,6.,.72,.82,V,N,dist);
            grit=mixGround(grit,shards,rockBank);
        }
        // Actual stones interrupt the packed tracks; soil between stones
        // remains lighter and drier. Macro changes have no repeating stripe.
        float aggregate=clamp(.62+.55*loose+.17*pit-.19*wheelTrack,.35,.99);
        dirt=mixGround(pack,grit,aggregate);
        // Keep the original normal/roughness blend, but take the road's
        // color from the approved layer 0. Only real exposed stone banks
        // add a bounded contribution from the other scanned aggregate.
        dirt.color=mix(pack.color,grit.color,rockBank*.50);
        float fineMask=smoothstep(.31,.72,fld.b)*(.17+.37*(1.-wheelTrack))*(1.-.70*pit);
        if(fineMask>.01)dirt=mixGround(dirt,scanGround(st,7.,1.,.91,V,N,dist),fineMask);
        if(wet){
            GroundSample mud=scanGround(st,2.,.6667,-.48,V,N,dist);
            // Actual wet clay dominates the most saturated soil, without
            // greying its red/brown source or painting dry ground red.
            float clayCoverage=max(muddy*.78,.92*smoothstep(.20,.68,muddy));
            dirt=mixGround(dirt,mud,clayCoverage);
        }
        // Preserve actual wheel-wear darkening, but not a global gamma
        // adjustment or random multiplier over the approved scan RGB.
        dirt.color*=1.-.105*wheelTrack;
        if(pit>.001)dirt=mixGround(dirt,quarryFloor(uv,st,fld,V,N,dist,wheelTrack,edge),pit);
        }
        GroundSample verge=dirt;
        if(max(edge,centerGrowth)>.001)verge=naturalGround(uv,st,fld,V,N,dist);
        GroundSample g=mixGround(dirt,verge,max(edge,centerGrowth));
        albedo=g.color;rough=clamp(g.roughness,.24,.98);soilAO=mix(.57,1.,g.ao);
        // Puddles fill depressions irregularly, not the whole double track.
        film=wet?smoothstep(.38,.76,base.g+(fld.b-.5)*.19)*(1.-edge)*(1.-centerGrowth):0.;
        localStoneSun=mix(g.sunVis,1.,film);
        bump=g.slope;N=groundNormal(N,bump,mix(1.30,.15,film));
        if(wet){albedo*=mix(.94,.65,muddy);rough=mix(rough,.085,film);}
    }else if(m>=61&&m<=63){
        // Distinct workshop PBR scans: paper fibres, brushed steel, plywood.
        // World-space dominant-axis mapping gives consistent physical scale
        // on thin boards, box sides and rounded/chamfered solid edges.
        bool top=abs(N.y)>.65;
        vec3 U=top?vec3(1.,0.,0.):(abs(N.x)>abs(N.z)?vec3(0.,0.,1.):vec3(1.,0.,0.));
        vec3 T=normalize(U-N*dot(U,N));vec3 B=normalize(cross(N,T));
        vec2 st=top?xyz.xz:vec2(dot(xyz,U),xyz.y);
        float layer=m==61?7.:m==62?9.:8.;
        float scale=m==62?2.:m==61?1.8:2.7;
        vec3 scan=texture(ruralColor,vec3(st*scale,layer)).rgb;
        vec3 detail=texture(ruralNrm,vec3(st*scale,layer)).rgb;
        float g=dot(scan,vec3(.299,.587,.114));
        if(m==61){
            // Neutral kraft paper, soft folds and surface fibers; avoid
            // repeating bright coloured albedo on individual labeled boxes.
            albedo=mix(albedo*clamp(g/.48,.66,1.32),scan*.68,.32);
            rough=clamp(detail.b,.69,.98);
        }else if(m==62){
            albedo=mix(albedo*clamp(g/.59,.66,1.31),scan*.80,.50);
            rough=clamp(detail.b,.52,.95);
        }else{
            albedo=mix(albedo*clamp(g/.57,.57,1.33),scan*.68,.31);
            rough=clamp(detail.b*.79+.12,.21,.74);
        }
        vec2 xy=detail.rg*2.-1.;
        N=normalize(N+(T*xy.x+B*xy.y)*(m==61?.17:m==62?.24:.32));
    }else if(m==64){
        // Powder-coated tool cabinetry: fine orange-peel and soft clearcoat.
        float speck=tex(xyz.xz*3.7+xyz.y*vec2(1.8,2.2));
        albedo*=.91+.15*speck;rough=.47+.14*speck;
    }else if(m==65){
        float grain=tex(xyz.xz*5.4+xyz.y*vec2(1.2,2.8));
        albedo*=.93+.11*grain;rough=.36+.18*grain;
    }else if(m==66){
        float grain=tex(xyz.xz*8.9+xyz.y*vec2(4.,3.));
        albedo*=.83+.23*grain;rough=.89;
    }else if(m==67){
        albedo*=.93+.09*tex(xyz.xz*6.1+xyz.y*1.7);rough=.77;
    }else if(m==68){
        // Accurate repeating circular pegboard apertures, as micro detail
        // on the real 45-mm panel; anti-aliased at a grazing angle.
        vec2 grid=vec2(xyz.z,xyz.y)*25.;
        vec2 f=fract(grid)-.5;
        float aa=clamp(max(fwidth(grid.x),fwidth(grid.y))*.48,.014,.28);
        float bore=1.-smoothstep(.128-aa,.128+aa,length(f));
        float rim=1.-smoothstep(.178-aa,.178+aa,length(f));
        albedo=mix(albedo*.92,albedo*1.24,rim*.18);
        albedo=mix(albedo,vec3(.018,.024,.027),bore*.88);rough=.90;
    }else if(m==56){
        // Real garage concrete photograph: surface scuffs, stains and normal
        // detail. The same material is used on the graded outdoor apron.
        vec2 st=(abs(N.y)>.6?xyz.xz:vec2(abs(N.x)>abs(N.z)?xyz.z:xyz.x,xyz.y))*.5301;
        vec3 scan=texture(ruralColor,vec3(st,6.)).rgb;
        vec3 norm=texture(ruralNrm,vec3(st,6.)).rgb;
        albedo=scan; // approved concrete RGB; physical contact shadow is retained below
        vec3 T=normalize(abs(N.x)<.65?vec3(1.,0.,0.)-N*N.x:vec3(0.,0.,1.)-N*N.z);
        N=normalize(N+(T*(norm.r*2.-1.)+cross(N,T)*(norm.g*2.-1.))*.28);
        rough=clamp(norm.b,.48,.96);
    }else if(m==57){
        albedo*=.89+.11*tex(xyz.xz*2.8);rough=.84;
    }else if((m>=45&&m<=50)||m==54||m==60){
        float layer=m==54?1.:m==60?4.:float(m-45);
        // For walls use tangent along the wall and vertical physical scale.
        // Roof sheets run from ridge to eave, and soil is mapped from X/Z.
        bool horizontal=abs(N.y)>.66||m==50;
        bool alongX=abs(N.z)>abs(N.x);
        vec3 U=horizontal?vec3(1.,0.,0.):(alongX?vec3(1.,0.,0.):vec3(0.,0.,1.));
        vec3 tangent=U-N*dot(U,N);
        if(dot(tangent,tangent)<.0001)tangent=vec3(0.,0.,1.)-N*N.z;
        vec3 T=normalize(tangent);
        vec3 B=normalize(cross(N,T));
        vec2 st=horizontal?xyz.xz:vec2(dot(xyz,U),xyz.y);
        if(m==45||m==54){st=vec2(st.y,st.x);}
        if(m==47){
            // The supplied corrugations run along texture V. On sloped
            // sheets choose U across the ridge and V down the actual roof
            // plane, with matching normal-map tangent orientation.
            vec3 across=horizontal?(abs(N.x)>abs(N.z)?vec3(0.,0.,1.):vec3(1.,0.,0.)):U;
            vec3 down=horizontal?(abs(N.x)>abs(N.z)?vec3(1.,0.,0.):vec3(0.,0.,1.)):vec3(0.,1.,0.);
            T=normalize(across-N*dot(across,N));
            B=normalize(cross(N,T));if(dot(B,down)<0.)B=-B;
            st=vec2(dot(xyz,T),dot(xyz,B));
        }
        if(m==50&&lateral>0.)st=st.yx;
        if(m==46 && horizontal)st=st.yx;
        float scale=m==45?.5:(m==46||m==54)?.625:m==47?.91:m==48?.6667:(m==49||m==60)?.5:.476;
        vec3 photo=texture(ruralColor,vec3(st*scale,layer)).rgb;
        vec3 detail=texture(ruralNrm,vec3(st*scale,layer)).rgb;
        float luminance=dot(photo,vec3(.299,.587,.114));
        float grain=clamp(luminance/(m==45?.34:(m==46||m==54)?.425:m==47?.48:m==48?.34:(m==49||m==60)?.43:.31),.27,1.55);
        // User-approved weathered and painted plank scans define their own
        // base RGB; leave the original brick, rust and dirt branches intact.
        if(m==45)albedo=photo;
        // Preserve the old paint palette even though the approved new scan has
        // lower average luminance; compensate only this source material.
        else if(m==46||m==54)albedo=mix(albedo*grain,photo*1.04,.22);
        else if(m==47)albedo=photo;
        else if(m==48){
            // Exposed steel uses the approved rust photo. The excavator's
            // deliberately yellow protective paint is a separate finish,
            // not a tint applied to rust; retain it with minor real corrosion.
            bool paintedMachine=base.r>.70&&base.g>.48&&base.b<.36;
            float corrosion=smoothstep(.15,.54,photo.r-photo.b);
            albedo=paintedMachine?mix(base.rgb,photo,corrosion*.16):photo;
        }
        else if(m==49)albedo=mix(albedo*grain,photo,.55);
        else if(m==60){
            // Garage-specific muted masonry, with dark damp-proof base
            // and faint run-off below the real window sills. Retain scan.
            albedo=mix(albedo*grain,photo,.58)*.78;
            albedo=mix(albedo,vec3(dot(albedo,vec3(.299,.587,.114))),.075);
            float height=xyz.y-garageInfo.y;
            float wick=smoothstep(.35,1.17,height);
            float streak=0.;
            if(abs(N.z)>.6&&height<2.08){
                float a=min(abs(abs(xyz.x-533.8)-.78),min(abs(abs(xyz.x-538.5)-.78),abs(abs(xyz.x-542.0)-.78)));
                streak=.10*exp(-a*a*40.)*smoothstep(.60,2.02,height);
            }
            albedo*=mix(.76,1.,wick)*(1.-streak);
        }
        else albedo=photo;
        vec2 perturb=detail.rg*2.-1.;
        if(m==45||m==54)perturb=perturb.yx;
        N=normalize(N+(T*perturb.x+B*perturb.y)*(m==45?.31:(m==46||m==54)?.43:m==47?.65:(m==49||m==60)?.60:.48));
        rough=clamp(detail.b,.16,.98);
    }else if(m==51){
        // Diffuse weathered, slightly transparent-looking greenhouse film.
        float ripples=.5+.5*sin(xyz.y*32.+uv.x*3.9+uv.y*.9);
        albedo=mix(albedo,vec3(.66,.76,.67),.39)*(.83+.17*ripples);
        rough=.38;
    }else if(m==53){
        // End-grain rings on the sawn log ends, UV encoded in spare vertex
        // normal.w and base blue? Use world-position grain on rounded end.
        float rings=tex(vec2(xyz.y*.8,dot(uv,vec2(.52,.77))*.6));
        albedo*=.81+.34*rings;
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
        // Recessed expansion seals and steel edges on the Taiga bridge.
        // Analytic anti-aliased texture inside the asphalt/paint draw avoids
        // depth fighting from separate narrow coplanar strips.
        if(uv.x>855.&&uv.x<1055.&&abs(uv.y-175.)<6.40){
            float dx=min(min(abs(uv.x-856.2),abs(uv.x-871.)),min(abs(uv.x-1039.),abs(uv.x-1053.8)));
            float aa=clamp(fwidth(uv.x)*.65,.004,.16);
            float groove=1.-smoothstep(max(.02,.083-aa),.083+aa,dx);
            float metalBand=1.-smoothstep(max(.006,.022-aa),.022+aa,abs(dx-.114));
            albedo=mix(albedo,vec3(.075,.086,.087),groove);
            albedo=mix(albedo,vec3(.45,.48,.47),metalBand*.76);
            rough=mix(rough,.5,metalBand*.72);
        }
        bump=mat2(.964,-.266,.266,.964)*((micro.rg-vec2(.497))*vec2(1.,-1.));
        N=normalize(N+vec3(bump.x,0.,bump.y)*(.76-.64*film));
    }else if(m==92){
        // Outdoor concrete: world-scale photo grain with cast form seams,
        // elevation-dependent seepage and waterline deposit.
        vec2 faceUV=abs(N.y)>.62?uv:vec2(abs(N.x)>abs(N.z)?xyz.z:xyz.x,xyz.y);
        vec3 photo=texture(ruralColor,vec3(faceUV*.53,6.)).rgb;
        vec3 details=texture(ruralNrm,vec3(faceUV*.53,6.)).rgb;
        float runoff=texture(variation,faceUV*vec2(.17,.046)).g;
        float grain=clamp(dot(photo,vec3(.299,.587,.114))/.40,.4,1.35);
        float seam=(1.-smoothstep(.015,.036,abs(fract(faceUV.y/1.65)-.5)))*(.45+.55*runoff);
        float tide=1.-smoothstep(.05,1.4,abs(xyz.y));
        albedo=photo*(1.-.20*seam-.19*tide); // actual concrete color, physical joints and wet deposit only
        if(wet)albedo*=.75;
        vec3 T=normalize(abs(N.x)<.65?vec3(1.,0.,0.)-N*N.x:vec3(0.,0.,1.)-N*N.z);
        N=normalize(N+(T*(details.r*2.-1.)+cross(N,T)*(details.g*2.-1.))*.31);
        rough=.82;
    }else if(m==93){
        // Coated structural steel: brushed photographic normal map under a
        // pigmented weather-resistant finish, slightly matte weld collars.
        vec2 st=(abs(N.y)>.65?uv:vec2(abs(N.x)>abs(N.z)?xyz.z:xyz.x,xyz.y));
        vec3 metal=texture(ruralColor,vec3(st*vec2(2.0,.88),8.)).rgb;
        vec3 micro=texture(ruralNrm,vec3(st*vec2(2.0,.88),8.)).rgb;
        float grain=clamp(dot(metal,vec3(.299,.587,.114))/.42,.68,1.31);
        float wear=texture(variation,st*.11).r;
        albedo*=grain*(.89+.21*wear);rough=wet?.39:.57;
        vec3 T=normalize(abs(N.x)<.65?vec3(1.,0.,0.)-N*N.x:vec3(0.,0.,1.)-N*N.z);
        N=normalize(N+(T*(micro.r*2.-1.)+cross(N,T)*(micro.g*2.-1.))*.16);
    }else if(m==100){
        // A surveyed road cross-section supplies distance to its center in
        // metres independently from world-space snow scans. A geometric rut
        // is therefore also a continuous track in the material on curves.
        float powder=base.r,compacted=base.g,ice=base.b;
        powder=min(1.-ice,powder+smoothstep(.20,.90,winterWeather.y)*.10*(1.-ice));
        compacted=min(compacted,max(0.,1.-ice-powder));
        float coverSum=powder+compacted+ice;
        // On the permanent island the road is snow-covered even where the
        // physics blend contains asphalt; compressed white crust is visible.
        float fullCover=smoothstep(2950.,3000.,xyz.x)*.88;
        float visualScale=mix(1.,1./max(coverSum,.001),fullCover);
        powder*=visualScale;compacted*=visualScale;ice*=visualScale;
        float snowCoverage=clamp(powder+compacted+ice,0.,1.);
        float laneDistance=abs(lateral)*12.;
        float wheel=abs(laneDistance-1.15)<abs(laneDistance-3.05)?1.15:3.05;
        if(abs(laneDistance-4.75)<abs(laneDistance-wheel))wheel=4.75;
        float rel=laneDistance-wheel+.07*(texture(variation,uv*.21).r-.5);
        float road=smoothstep(.09,.50,compacted)*(1.-ice);
        float rut=(1.-smoothstep(.09,.32,abs(rel)))*road*(wheel>4.5?.64:1.);
        float shoulder=smoothstep(.30,.87,powder)*smoothstep(3.5,5.1,laneDistance)*(1.-smoothstep(8.5,11.7,laneDistance));
        vec2 st=uv*.48+vec2(.14*sin(uv.y*.12),.16*cos(uv.x*.095));
        vec3 soft=texture(earthColor,vec3(st,11.)).rgb;
        vec3 compact=texture(earthColor,vec3(st*.91,12.)).rgb;
        vec3 ns=texture(earthNrm,vec3(st,11.)).rgb;
        vec3 np=texture(earthNrm,vec3(st*.91,12.)).rgb;
        float weathering=.91+.09*texture(variation,uv*.067).g;
        // Reference: naturally white powder and blue-grey compressed lanes,
        // not an asphalt road with an opaque white strip.
        vec3 fresh=mix(vec3(.94,.965,.98),soft*vec3(1.26,1.28,1.30),.80)*weathering;
        vec3 hard=mix(vec3(.90,.92,.94),mix(soft,compact,.28)*vec3(1.30,1.31,1.33),.53);
        vec2 slope=(mix(ns.xy,np.xy,compacted/(compacted+powder+.001))*2.-1.)*(1.-ice)*snowCoverage;
        float ao=1.;
        // Wind-packed snow has macro ripples, granular highlights and
        // photographed pockets of relief on every off-road slope.
        if(powder>.03&&dist<105.){
            vec2 snowUV=uv*.83+vec2(.19*sin(uv.y*.43),.22*cos(uv.x*.32));
            vec3 detailN=textureGrad(earthNrm,vec3(snowUV,13.),soilDx*.83,soilDy*.83).rgb;
            vec3 detailH=textureGrad(earthRelief,vec3(snowUV,6.),soilDx*.83,soilDy*.83).rgb;
            vec3 detailC=textureGrad(earthColor,vec3(snowUV,13.),soilDx*.83,soilDy*.83).rgb;
            float k=powder*(1.-smoothstep(45.,105.,dist));
            fresh=mix(fresh,detailC*vec3(1.26,1.29,1.31),k*.60);
            slope=mix(slope,detailN.xy*2.-1.,k*.66);
            ao=mix(ao,.37+.63*detailH.b,k*.83);
        }
        if(compacted>.06&&dist<65.){
            // Small-scale broken snow crystals beneath the broad surveyed
            // rut; independent from the road direction and tread phase.
            vec2 microUV=uv*1.52;
            vec3 crystal=textureGrad(earthNrm,vec3(microUV,13.),soilDx*1.52,soilDy*1.52).rgb;
            vec3 snowGrain=textureGrad(earthColor,vec3(microUV,13.),soilDx*1.52,soilDy*1.52).rgb;
            float detail=(1.-smoothstep(30.,65.,dist))*compacted;
            slope+=(crystal.xy*2.-1.)*detail*.44;
            hard*=mix(1.,.84+.22*dot(snowGrain,vec3(.299,.587,.114)),detail*.75);
        }
        if(shoulder>.03&&dist<120.){
            vec2 churn=st*.82+vec2(.13,.27)+vec2(.14*sin(uv.y*.71),.13*cos(uv.x*.67));
            vec3 c=textureGrad(earthColor,vec3(churn,14.),soilDx*.3936,soilDy*.3936).rgb;
            vec3 nrm=textureGrad(earthNrm,vec3(churn,14.),soilDx*.3936,soilDy*.3936).rgb;
            vec3 relief=textureGrad(earthRelief,vec3(churn,8.),soilDx*.3936,soilDy*.3936).rgb;
            float k=shoulder*(1.-smoothstep(65.,120.,dist));
            float pockets=smoothstep(.12,.60,relief.r);
            vec3 lumps=mix(vec3(.77,.80,.82),vec3(.98,.99,1.0),pockets);
            lumps*=.80+.24*dot(c,vec3(.299,.587,.114));
            fresh=mix(fresh,lumps*1.12,k*.56);
            slope=mix(slope,nrm.xy*2.-1.,k*.73);
            ao=mix(ao,.57+.43*relief.b,k);
        }
        float rime=texture(variation,uv*.115).r;
        float crackA=1.-smoothstep(.018,.072,abs(sin(uv.x*.27+uv.y*.19+texture(variation,uv*.055).g*6.)));
        float crackB=1.-smoothstep(.014,.050,abs(sin(uv.x*.11-uv.y*.31+texture(variation,uv*.077).b*4.)));
        float fractured=clamp(crackA*.72+crackB*.46,0.,1.);
        vec3 frozen=mix(vec3(.36,.49,.58),vec3(.72,.82,.88),rime*.40+fractured*.48);
        frozen=mix(frozen,soft*vec3(.96,1.02,1.10),smoothstep(.68,.91,texture(variation,uv*.034).r)*.34);
        vec3 bare=mix(texture(pavement,uv*.21).rgb*vec3(.62,.69,.77),hard*.78,road*.77);
        albedo=bare*(1.-snowCoverage)+fresh*powder+hard*compacted+frozen*ice;
        float outcrop=powder*smoothstep(.33,.69,1.-N.y)*smoothstep(.55,.78,texture(variation,uv*.093).g)*(1.-shoulder);
        if(outcrop>.01){
            vec2 rockUV=vec2(xyz.x*.37+xyz.z*.31,xyz.y*.47);
            vec3 rock=texture(earthColor,vec3(rockUV,10.)).rgb;
            albedo=mix(albedo,rock,outcrop*.87);
        }
        // Longitudinal prior wheel passages are visible before the player
        // drives here. Anti-alias fine passenger-car grooves against distance.
        float groove=0.,line=0.,treadAO=0.;
        if(rut>.015&&dist<95.){
            float dx=dFdx(laneDistance),dy=dFdy(laneDistance);
            float det=soilDx.x*soilDy.y-soilDx.y*soilDy.x;
            vec2 grad=vec2(dx*soilDy.y-dy*soilDx.y,soilDx.x*dy-soilDy.x*dx)/max(abs(det),1e-7)*sign(det);
            vec2 crossRoad=length(grad)>.01?normalize(grad):vec2(1.,0.);
            vec2 forwardRoad=vec2(-crossRoad.y,crossRoad.x);
            float y=dot(uv,forwardRoad);
            float irregular=texture(grain,uv*.94).r;
            float wear=0.56+0.44*texture(variation,uv*.71).g;
            float fade=(1.-smoothstep(30.,95.,dist))*wear*rut;
            float pitch=y*15.7+abs(rel)*8.6+.19*sin(rel*21.)+.13*irregular;
            float stripe=abs(fract(pitch)-.5);
            float aa=clamp(max(.055,(length(soilDx)+length(soilDy))*12.8),.055,.34);
            groove=(1.-smoothstep(.065,.065+aa,stripe))*fade;
            float longPitch=rel*18.4+.10*irregular;
            line=(1.-smoothstep(.075,.15+aa*.55,abs(fract(longPitch)-.5)))*fade;
            float flank=(1.-smoothstep(.035,.16,abs(abs(rel)-.36)))*road;
            slope+=crossRoad*(sign(rel)*flank*.10)+forwardRoad*(groove-.35*fade)*.13;
            // Actual photographed compacted snow microrelief, sampled as
            // a narrow, neutral-colored imprint. Passenger-car pitch and
            // widths are independent of the source's large tire spacing.
            if(dist<60.){
                vec2 imprint=vec2(.13+rel*.52,y*1.85);
                vec2 gx=vec2(dx*.52,dot(soilDx,forwardRoad)*1.85);
                vec2 gy=vec2(dy*.52,dot(soilDy,forwardRoad)*1.85);
                vec3 scan=textureGrad(earthRelief,vec3(imprint,7.),gx,gy).rgb;
                float imprintStrength=fade*(1.-smoothstep(24.,60.,dist));
                vec2 relief=scan.xy*2.-1.;
                slope+=(crossRoad*relief.x+forwardRoad*relief.y)*imprintStrength*.34;
                treadAO=(1.-scan.b)*imprintStrength;
            }
        }
        float wear=0.65+.35*texture(variation,uv*.46).g;
        albedo*=1.-rut*(.035*wear)-.10*groove-.055*line-.27*treadAO;
        albedo+=vec3(.031,.035,.039)*(1.-smoothstep(.03,.14,abs(abs(rel)-.39)))*road;
        N=groundNormal(N,slope,1.22);
        rough=mix(.90,.14,ice);
        soilAO=ao*(1.-.07*rut-.035*groove-.09*treadAO);
    }else if(m==101){
        vec3 capN=texture(earthNrm,vec3(uv*1.05,14.)).rgb;
        vec3 capD=texture(earthRelief,vec3(uv*1.05,8.)).rgb;
        albedo*=.81+.21*capD.r;
        N=groundNormal(N,capN.xy*2.-1.,.67);
        soilAO=mix(.65,1.,capD.b);rough=.88;
    }else if(m==90||m==91||m==2){
        vec3 fld=terrainField(uv);
        vec2 st=terrainWarp(uv);
        GroundSample g=naturalGround(uv,st,fld,V,N,dist);
        float pit=uv.x>1060.?quarryMask(uv):0.;
        float face=1.-smoothstep(.31,.89,abs(N.y));
        float cliff=face*mix(.45,1.55,pit);
        if(m==2)cliff*=1.-.65*grassSlopeRetention(uv,N);
        cliff=clamp(cliff,0.,1.);
        albedo=g.color;rough=g.roughness;soilAO=mix(.57,1.,g.ao);
        localStoneSun=mix(g.sunVis,1.,cliff);
        if(pit>.001&&cliff>.045){quarryCliff(N,albedo,soilAO,rough,V,dist,cliff*pit);}
        if(cliff>.045&&pit<.999)approvedRock(N,albedo,soilAO,rough,V,dist,cliff*(1.-pit),0.);
        N=groundNormal(N,g.slope,1.0-cliff*.73);
        if(wet){albedo*=mix(.83,.72,pit);rough*=.85;}
        albedo*=.58+.42*smoothstep(.12,2.1,xyz.y);

    }else if(m==206||m==207){
        float edge=m==206?clamp(lateral,0.,1.):1.;
        float field=texture(variation,uv*.094).r;
        CoastStone rock=coastRock(N,V,dist);
        vec3 shoreColor=rock.color;vec3 shoreN=rock.normal;float shoreR=rock.roughness,shoreAO=rock.ao;
        if(m==206){
            // New source shows centimetre-scale pebbles, not metre rocks.
            // 1.67m tile; 2m rock scan remains on ledges and slopes.
            CoastPbr sand=coastPlane(uv,geoDx.xz,geoDy.xz,V.xz,N,V,dist,16.,10.,.60);
            float rocky=clamp((1.-smoothstep(.33,.86,abs(N.y)))*.85+smoothstep(.52,.82,field)*.34,0.,1.);
            shoreColor=mix(sand.color,rock.color,rocky);
            shoreN=normalize(mix(normalize(N+vec3(sand.normal.x,0.,sand.normal.y)*.48),rock.normal,rocky));
            shoreR=mix(sand.roughness,rock.roughness,rocky);shoreAO=mix(sand.ao,rock.ao,rocky);
        }
        // Wet sand, barnacle/algae patina in the splash band, darker pores
        // in the scanned displacement. Existing ocean height never changes.
        float tide=1.-smoothstep(.13,1.85,xyz.y+(.5-field)*.55);
        // Source rock/sand carries its own mineral color; tide changes wetness, not hue.
        shoreColor*=1.-.25*tide;
        if(wet)shoreColor*=.84;
        shoreR=mix(clamp(shoreR,.41,.97),.40,clamp(tide*.72+(wet?.35:0.),0.,1.));
        if(m==206&&edge<.999){
            // Exact existing nearby soil material at the zero-weight end:
            // no border decal, geometry overlap or abrupt inland color change.
            vec3 fld=terrainField(uv);vec2 st=terrainWarp(uv);
            GroundSample g=naturalGround(uv,st,fld,V,N,dist);
            vec3 old=g.color;
            vec3 oldN=N;
            float face=(1.-smoothstep(.31,.89,abs(N.y)))*(1.-.65*grassSlopeRetention(uv,N));
            float oldAO=mix(.57,1.,g.ao),oldR=g.roughness;
            if(face>.045)approvedRock(oldN,old,oldAO,oldR,V,dist,face,0.);
            oldN=groundNormal(oldN,g.slope,1.0-face*.73);
            if(wet)old*=.83;
            old*=.58+.42*smoothstep(.12,2.1,xyz.y);
            albedo=mix(old,shoreColor,edge);N=normalize(mix(oldN,shoreN,edge));
            rough=mix(oldR*(wet?.85:1.),shoreR,edge);
            soilAO=mix(oldAO,mix(.67,1.,shoreAO),edge);
        }else{
           albedo=shoreColor;N=shoreN;rough=shoreR;soilAO=mix(.65,1.,shoreAO);
        }
    }else if(m==208){
        // Distant closed mountain volumes: low-frequency real coastal scan
        // colors, exposed strata on slopes and muted green on gentler ground.
        // No high-frequency normal sampling or mesh cards at the horizon.
        vec2 q=uv*.022;
        vec3 w=pow(abs(N)+.001,vec3(4.));w/=dot(w,vec3(1.));
        vec3 rock=w.x*texture(earthColor,vec3(xyz.zy*.031,15.)).rgb+
                   w.y*texture(earthColor,vec3(q,15.)).rgb+
                   w.z*texture(earthColor,vec3(xyz.xy*.031,15.)).rgb;
        vec3 groundScan=texture(earthColor,vec3(q*.78,16.)).rgb;
        float macro=texture(variation,uv*.0086).r;
        float cliff=(1.-smoothstep(.25,.78,abs(N.y)));
        float bare=clamp(cliff*.92+smoothstep(74.,162.,xyz.y)*.29+smoothstep(.60,.84,macro)*.25,0.,1.);
        // Keep the existing terrain distribution, but use the real new
        // sandstone/rock source colors without arbitrary tint/strata paint.
        albedo=mix(groundScan,rock,bare);rough=.89;soilAO=.92;
    }else if(m==95){
        albedo=base.rgb;rough=.87;soilAO=.9;
        quarryCliff(N,albedo,soilAO,rough,V,dist,.88);
        if(wet)albedo*=.76;
    }else if(m==10){
        float mountain=smoothstep(520.,600.,length(xyz.xz));
        if(xyz.x>420.&&xyz.x<890.&&abs(xyz.z-175.)<200.)mountain=0.;
        vec2 t=uv+xyz.y*vec2(.37,.91);
        vec2 side=vec2(dot(uv,vec2(.72,.68)),-xyz.y);
        float rock=texture(variation,side*mix(.115,.0065,mountain)).b;
        vec3 soil=texture(ground,t*mix(.207,.014,mountain)).rgb;
        float veg=texture(variation,uv*mix(.026,.005,mountain)).b;
        albedo*=mix(.48,1.48,rock)*(.53+.75*soil.g+.2*veg);
        albedo*=.47+.53*smoothstep(.16,1.3,xyz.y+.32*rock);
        N=normalize(N+vec3(rock-.45,soil.r-.48,veg-.44)*.34);
    }else if(m==96){
        // Real source-contour stone geometry. Same UV as the floor, not
        // colored random rocks; the actual beveled mesh defines its normal.
        vec2 st=looseLimestoneUv(uv);
        albedo=textureGrad(earthColor,vec3(st,18.),soilDx*.58,soilDy*.58).rgb;
        rough=textureGrad(earthNrm,vec3(st,18.),soilDx*.58,soilDy*.58).b;
        soilAO=mix(.65,1.,textureGrad(earthRelief,vec3(st,13.),soilDx*.58,soilDy*.58).g);
        if(wet)albedo*=.84;
    }else if(m==94){
        // Small partially buried real geometry; variation between stone faces
        // comes from vertex mineral tint and the fine photographed aggregate.
        vec3 scan=texture(earthColor,vec3(uv*1.9,1.)).rgb;
        albedo*=.75+.49*dot(scan,vec3(.299,.587,.114));rough=.87;
        if(wet)albedo*=.74;
    }else if(m==9||m==55){
        albedo*=.64+.67*tex((uv+xyz.y*vec2(.32,.81))*.16);
        if(m==55){albedo*=.89+.18*tex(uv*5.1+xyz.y*4.0);rough=.58;}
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
    shadeVal=shadow(m==100?normalize(n):N,dist);
    vec3 skyLight=mix(vec3(.42,.375,.35),vec3(.62,.734,.86),N.y*.5+.5);
    bool terrainMat=m==40||m==2||m==90||m==91||m==95||m==96||m==206||m==100||m==101;
    float quarryLight=terrainMat&&uv.x>1060.?quarryMask(uv):0.;
    skyLight=mix(skyLight,vec3(.70,.70,.67),quarryLight*.82);
    float ambient=terrainMat?.98+.10*quarryLight:.84;
    c=albedo*(skyLight*ambient*soilAO+vec3(1.095,.872,.621)*sqrt(nl)*shadeVal);
    if(winterWeather.x>.001){
        float storm=winterWeather.y;
        vec3 hemi=mix(vec3(.47,.51,.57),vec3(.81,.85,.90),clamp(N.y*.5+.5,0.,1.));
        vec3 diffuse=vec3(1.02,1.00,.97)*nl*mix(shadeVal,.92,.22+.49*storm)*(.52-.30*storm);
        vec3 cool=albedo*(hemi*ambient*soilAO*(.82+.16*storm)+diffuse);
        // Snow preserves volumes through warm diffuse light and blue sky fill.
        cool+=albedo*vec3(.08,.10,.13)*pow(1.-nv,3.)*max(0.,N.y)*soilAO;
        c=mix(c,cool,winterWeather.x);
    }
    if(m==100){
        float icy=base.b;
        c+=vec3(.018,.023,.029)*(1.-icy)*soilAO;
        c+=vec3(.64,.81,.93)*pow(nh,mix(28.,115.,icy))*icy*.31*shadeVal;
        float crystals=pow(max(nh,0.),24.)*(1.-icy)*(.04+.04*tex(uv*5.8));
        c+=vec3(.86,.93,1.)*crystals;
        c=mix(c,vec3(.56,.68,.78),icy*pow(1.-nv,4.)*.32);
        vec2 rel=xyz.xz-car.xy;
        vec2 ab=abs(vec2(dot(rel,car.zw),dot(rel,vec2(-car.w,car.z))));
        float contact=smoothstep(.45,1.40,length(ab*vec2(.40,.91)));
        vec2 shift=xyz.xz-car.xy+sun.xz*.86;
        vec2 extent=abs(vec2(dot(shift,car.zw),dot(shift,vec2(-car.w,car.z))));
        float bodyShadow=1.-smoothstep(.65,1.38,length(extent*vec2(.40,.98)));
        c*=mix(.42,1.,contact)*(1.-bodyShadow*.21);
    }
    if(m==200||m==201||m==204){
        vec3 R=reflect(-V,N);float fres=pow(1.-nv,4.);
        vec3 env=reflection(R);
        env=mix(env,vec3(.12,.24,.27),smoothstep(.03,.65,-R.y));
        float amount=(m==201?.38:m==204?.30:.085)+fres*(m==201?.46:.27);
        c=mix(c,env,amount)+vec3(.95,.95,.91)*pow(nh,m==201?130.:65.)*.39*shadeVal;
    }else if(m==206||m==207){
        // Dielectric specular on genuinely wet stone rather than metal gloss.
        c+=vec3(.94,.97,1.)*pow(nh,mix(68.,19.,rough))*(.035+.15*(1.-rough))*shadeVal;
    }else if(m==4||m==5||m==6||m==14){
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
            c=albedo*(skyLight*.52+mix(vec3(1.0,.89,.77),vec3(.97,1.,1.04),winterWeather.x)*(.16+.38*nl*shadeVal));
            c+=vec3(.031,.046,.064)*winterWeather.x*(.38+.62*up);
            c+=mix(albedo,vec3(.44),.18)*vec3(.64,.59,.53)*pow(nh,28.)*shadeVal;
            F+=.09*up+winterWeather.x*.11*up;
        }
        c=mix(c,env,min(F,1.))+vec3(1.,.91,.79)*spec*1.63;
        if(m==5){
            c=c*vec3(.43,.59,.72)+vec3(.009,.015,.023);
            c*=.77+.23*smoothstep(-.1,.62,R.y);
        }
        if(m==14)c*=vec3(.8,.065,.062);
    }else if(m==63){
        vec3 R=reflect(-V,N);
        c=mix(c,reflection(R)*albedo,.34+.25*pow(1.-nv,3.))+vec3(.92,.98,1.)*pow(nh,mix(86.,16.,rough))*.43*shadeVal;
    }else if(m==64||m==65){
        c+=vec3(.94,.98,1.)*pow(nh,mix(100.,18.,rough))*.19*shadeVal;
    }else if(m==56){
        vec2 dr=xyz.xz-car.xy;
        vec2 ab=abs(vec2(dot(dr,car.zw),dot(dr,vec2(-car.w,car.z))));
        if(N.y>.65)c*=.43+.57*smoothstep(.55,1.52,length(ab*vec2(.48,.91)));
        c+=vec3(.7,.74,.77)*pow(nh,19.)*(1.-rough)*.10*shadeVal;
    }else if(m==47||m==48||m==51){
        c+=vec3(.98,.90,.79)*pow(nh,mix(115.,19.,rough))*(.08+.20*(1.-rough))*shadeVal;
        if(m==51)c+=reflection(reflect(-V,N))*.19*pow(1.-nv,2.);
    }else if(m==40){
        // Dielectric GGX highlight, not the metallic lobe used on paint.
        float a=max(.08,rough*rough),a2=a*a;
        float D=a2/(3.14159*pow(max(.025,nh*nh*(a2-1.)+1.),2.));
        float k=pow(rough+1.,2.)*.125;
        float G=(nl/(nl*(1.-k)+k))*(nv/(nv*(1.-k)+k));
        float F=.04+.96*pow(1.-max(dot(V,H),0.),5.);
        c+=vec3(1.,.91,.78)*min(.48,D*G*F/max(.025,4.*nv*nl))*nl*shadeVal*.65;
        vec2 dr=xyz.xz-car.xy;vec2 ab=abs(vec2(dot(dr,car.zw),dot(dr,vec2(-car.w,car.z))));
        c*=.42+.58*smoothstep(.55,1.65,length(ab*vec2(.45,.89)));
    }else if(m==1||m==13){
        c+=vec3(1.,.802,.63)*pow(nh,mix(120.,24.,rough))*(.05+.16*(1.-rough)+.052*track)*shadeVal;
        vec2 d=xyz.xz-car.xy;
        vec2 ab=abs(vec2(dot(d,car.zw),dot(d,vec2(-car.w,car.z))));
        c*=.42+.58*smoothstep(.55,1.65,length(ab*vec2(.45,.89)));
    }else if(m==52){
        vec3 R=reflect(-V,N);
        float fresnel=pow(1.-nv,3.1);
        float curtain=.54+.46*sin((abs(N.z)>abs(N.x)?xyz.x:xyz.z)*37.);
        c=vec3(.075,.099,.109)+reflection(R)*(.24+.45*fresnel);
        c=mix(c,vec3(.40,.35,.25)*(0.63+curtain*.38),.19+base.r*.17);
        if(wet){float glow=smoothstep(.56,.76,base.r);c=mix(c*vec3(.46,.54,.70),vec3(.83,.48,.18)*(.75+.25*curtain),glow);}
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
    }else if(m==93){c+=reflection(reflect(-V,N))*.13*pow(1.-nv,2.0);}
    else if(m==11) c*=.71;
    else if(m==9||m==55||m==17||m==106||(m>=32&&m<=35))c+=albedo*vec3(.65,.54,.27)*pow(sunward,5.)*shadeVal;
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
    }else if(m==40&&film>.001){
        // Water collects in sampled low ruts and potholes. A flat watery
        // micro-normal, local planar reflection when available, sky fallback.
        vec3 flatN=normalize(mix(N,vec3(bump.x*.023,1.,bump.y*.023),film*.93));
        vec3 refl=reflection(reflect(-V,flatN));
        if(dynamics.z>.5){
            vec4 q=mirroredVP*vec4(xyz,1.);
            vec2 st=q.xy/max(q.w,.001)*.5+.5;
            float falloff=(1.-smoothstep(16.,44.,dist))*(1.-smoothstep(.44,.51,max(abs(st.x-.5),abs(st.y-.5))));
            refl=mix(refl,texture(mirror,clamp(st+bump*.006,0.,1.)).rgb,falloff*.78);
        }
        float fresnel=pow(1.-max(dot(flatN,V),0.),3.4);
        c=mix(c*vec3(.53,.49,.56),refl*(.37+.63*fresnel),film*.94);
    }else if(m==40){
        c*=vec3(.80,.82,.91);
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
 // Interior light is spatially localized: no sun panorama reflection
 // under the roof. Two linear fixtures per bay, diffuse/bounce and elongated
 // specular highlights on polished car paint and tools.
 vec3 gp=xyz-garageInfo.xyz;
 bool garageRoom=abs(gp.x)<6.87&&abs(gp.z)<8.65&&gp.y>-.02&&gp.y<5.63;
 if(garageRoom){
    float bay=clamp(floor((gp.z+8.8)/4.4),0.,3.);
    float rowZ=-6.6+bay*4.4;
    vec3 fill=vec3(.16,.178,.195);
    vec3 highlight=vec3(0.);
    for(int k=0;k<2;k++){
        float fx=k==0?-3.:3.6;
        vec3 offset=vec3(clamp(gp.x,fx-1.78,fx+1.78),3.84,rowZ)-gp;
        float ds=dot(offset,offset);
        vec3 ld=offset*inversesqrt(max(ds,.015));
        float spread=1./(1.+.145*ds);
        float lambert=max(dot(N,ld),.09);
        fill+=vec3(.91,.96,1.)*spread*(.28+.93*lambert);
        highlight+=vec3(.91,.95,1.)*pow(max(dot(normalize(ld+V),N),0.),m==4?42.:m==6?74.:m==56?12.:27.)*spread;
    }
    // Actual localized under-cabinet task bars at the four workstations.
    // Downward-oriented soft flux brightens the board/bench without making
    // the parking hall uniformly overexposed.
    vec3 task=vec3(garageInfo.x-6.53,garageInfo.y+2.415,rowZ+garageInfo.z)-xyz;
    task.z=clamp(rowZ+garageInfo.z-xyz.z,-1.22,1.22);
    task.z=(rowZ+garageInfo.z-xyz.z)-task.z;
    float tds=dot(task,task);
    if(gp.x< -3.6&&tds<12.0&&task.y>-.12){
        vec3 tl=task*inversesqrt(max(tds,.025));
        float down=smoothstep(-.08,.22,task.y);
        float power=down/(1.+.58*tds);
        fill+=vec3(1.,.93,.80)*(.20+1.18*max(dot(N,tl),.08))*power;
        highlight+=vec3(1.,.90,.76)*pow(max(dot(normalize(tl+V),N),0.),m==63?48.:23.)*power*.72;
    }
    float spill=garageInfo.w*exp(-(6.93-gp.x)*.23);
    fill+=vec3(1.,.85,.68)*spill*.53;
    // Light transmitted through the six true openings. Shadow map now
    // sees the holes rather than an opaque brick slab behind blue panels.
    float winX=min(abs(xyz.x-533.8),min(abs(xyz.x-538.5),abs(xyz.x-542.0)));
    float win=exp(-winX*winX*.38- max(0.,8.8-abs(gp.z))*.30);
    fill+=vec3(.56,.70,.85)*win*(wet?.24:.44);
    if(!wet)fill+=vec3(1.,.86,.65)*shadeVal*max(dot(N,L),0.)*.32;
    // Concrete remains tactile; chrome and car clearcoat reflect the strips.
    vec3 interior=albedo*fill;
    if(m==4||m==5||m==6||m==14){
        float fres=pow(1.-abs(dot(N,V)),3.);
        interior=albedo*(fill*.67+vec3(.14,.17,.19))+highlight*(m==6?.9:.57)+vec3(.09,.11,.13)*fres;
        if(m==5)interior=interior*.58+highlight*.35;
        if(m==14)interior*=vec3(.8,.065,.062);
    }else if(m==63){
        // Brushed metal tools and extrusions catch linear ceiling fixtures,
        // unlike the diffuse paper or rubber sitting beside them.
        float fres=pow(1.-abs(dot(N,V)),3.);
        interior=albedo*(fill*.58+vec3(.15,.18,.20))+highlight*.62+vec3(.095,.12,.13)*fres;
    }else if(m==64)interior+=highlight*.21;
    else if(m==65)interior+=highlight*.15;
    else if(m==61||m==62||m==67||m==68||m==66)interior+=highlight*.018;
    else if(m==56) interior+=highlight*.065*(1.-rough*.5);
    else if(m==7||m==8)interior=c;
    else interior+=highlight*.055;
    // Contact shadows under the parked car and beside the wall. This replaces
    // the broad outdoor fake shadow with a tighter low-altitude floor term.
    if(m==56&&N.y>.65){
        vec2 rel=xyz.xz-car.xy;
        vec2 ab=abs(vec2(dot(rel,car.zw),dot(rel,vec2(-car.w,car.z))));
        float under=length(ab*vec2(.47,.97));
        interior*=.39+.61*smoothstep(.56,1.48,under);
        float wall=min(7.-abs(gp.x),8.8-abs(gp.z));
        interior*=.73+.27*smoothstep(.02,1.10,wall);
        float rowZ=198.4+4.4*clamp(floor((xyz.z-196.2)/4.4),0.,3.);
        float furniture=1.-smoothstep(.03,.70,length(vec2((xyz.x-531.15)*.95,(xyz.z-rowZ)*.44)));
        float scuff=exp(-pow((xyz.x-532.22)*1.8,2.)-pow((xyz.z-rowZ-.28)*1.4,2.));
        interior*=1.-.18*furniture-.12*scuff*texture(variation,xyz.xz*.77).r;
    }
    c=mix(interior,c,clamp(spill*.13,0.,.13));
    air*=.16;
 }
 if(m==58)c=albedo*1.75;
 // Each axle / side accumulates its own dirt from wheel contacts.
 if((m==4||m==6||m==11)&&dot(vehicleDirt,vec4(1.))>.001){
    float axle=smoothstep(-.6,.6,localPos.z);
    float side=smoothstep(-.22,.22,localPos.x);
    float amount=mix(mix(vehicleDirt.x,vehicleDirt.y,side),mix(vehicleDirt.z,vehicleDirt.w,side),axle);
    vec2 local=vec2(localPos.x*.71+localPos.z*.84,localPos.y);
    float blot=texture(variation,local*vec2(3.3,2.8)).b*.56+tex(local*12.2)*.44;
    float droplets=smoothstep(.51-amount*.17,.71-amount*.16,blot);
    float low=1.-smoothstep(.32,.90,localPos.y);
    float stain=clamp(amount*(.22+.78*droplets)*low*1.52,0.,.91);
    vec3 brown=mix(wet?vec3(.24,.17,.115):vec3(.53,.416,.28),vec3(.81,.87,.91),winterWeather.x);
    brown*=.55+.45*max(.15,dot(N,L));
    c=mix(c,brown,stain);
 }
 // Bounced daylight through the actual windshield lifts nearby black
 // upholstery without replacing the author's graphite material colors.
 if(cockpitLight.x>.5 && (m==0||m==11)) {
    float fill=1.-smoothstep(.45,1.65,dist);
    vec3 bounce=wet?vec3(.33,.37,.48):vec3(.64,.67,.72);
    c+=fill*(albedo*bounce+vec3(.012,.013,.017)*(wet?.5:1.));
 }
 if(winterWeather.x>.001){
    float mist=exp(-max(0.,(xyz.y+eye.y)*.5-10.)*.035);
    haze=mix(haze,mix(vec3(.79,.84,.89),vec3(.77,.81,.85),winterWeather.y),winterWeather.x);
    float density=.00090+.00070*mist+.014*winterWeather.y*winterWeather.y;
    float localFog=1.-exp(-dist*density);
    air=mix(air,localFog,winterWeather.x);
 }
 c=mix(c,haze,air);
 c+=vec3(1.,.636,.268)*pow(sunward,15.)*min(.112,dist*.00118)*shadeVal*(wet?.27:1.)*(1.-winterWeather.x*.86);
 pixel=vec4(c,0.);
}
