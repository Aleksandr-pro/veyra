#version 300 es
precision highp float;
in vec2 uv;
out vec4 pixel;
uniform sampler2D scene,ambientOcclusion,sceneDepth;
uniform vec4 aoParams,rainFX;
float drops(vec2 p,float speed,float t){
 p.x+=p.y*.081;
 p.y+=t*speed;
 vec2 id=floor(p);
 vec2 f=fract(p)-.5;
 float h=fract(sin(dot(id,vec2(13.17,94.1)))*712.41);
 return step(.73,h)*(1.-smoothstep(.0,.115,abs(f.x-.51*(h-.86))))*(1.-smoothstep(.0,.39,abs(f.y)));
}
uniform vec4 viewport,glow,speedFX;
const vec3 lum=vec3(.299,.587,.114);
vec3 antialias(vec3 mid,vec2 p){
 vec3 a=texture(scene,uv+vec2(-p.x,-p.y)).rgb;
 vec3 b=texture(scene,uv+vec2( p.x,-p.y)).rgb;
 vec3 c=texture(scene,uv+vec2(-p.x, p.y)).rgb;
 vec3 d=texture(scene,uv+p).rgb;
 vec4 l=vec4(dot(a,lum),dot(b,lum),dot(c,lum),dot(d,lum));
 float lo=min(min(l.x,l.y),min(l.z,l.w)), hi=max(max(l.x,l.y),max(l.z,l.w));
 float lm=dot(mid,lum);
 lo=min(lo,lm);hi=max(hi,lm);
 if(hi-lo<max(.037,hi*.104)) return mid;
 vec2 dir=vec2(l.z+l.w-l.x-l.y,l.x+l.z-l.y-l.w);
 vec2 stepUV=p*clamp(dir/(min(abs(dir.x),abs(dir.y))+.024*dot(l,vec4(1.))+.007),vec2(-6.),vec2(6.));
 vec3 small=.5*(texture(scene,uv+stepUV*.167).rgb+texture(scene,uv-stepUV*.167).rgb);
 vec3 large=.5*small+.25*(texture(scene,uv+stepUV*.5).rgb+texture(scene,uv-stepUV*.5).rgb);
 float v=dot(large,lum);
 return mix(mid,(v<lo||v>hi)?small:large,.86);
}
void main(){
 vec4 sample0=texture(scene,uv);
 vec3 c=antialias(sample0.rgb,viewport.xy);
 // Short peripheral shutter streaks. Keep the car, road centre and UI sharp.
 if(speedFX.x>.08 && viewport.w>.5){
    vec2 ray=uv-vec2(.5+.07*speedFX.y,.56+.19*speedFX.z);
    float edge=smoothstep(.245,.54,abs(uv.x-.5)+.14*abs(uv.y-.5));
    vec2 offset=ray*(.018*speedFX.x*edge);
    if(edge>.01) c=mix(c,(texture(scene,uv-offset).rgb+texture(scene,uv-offset*.48).rgb)*.5,.54*edge*speedFX.x);
 }
 vec2 delta=glow.xy-uv;
 float distanceToSun=length(delta*vec2(viewport.z,1.));
 if(glow.z>0.&&distanceToSun<1.03) {
    float occ=0.;
    float jitter=fract(52.982*fract(dot(gl_FragCoord.xy,vec2(.06711,.00584))));
    if(viewport.w>0.5) {
        for(int i=0;i<10;i++) {
            vec2 p=uv+delta*(float(i)+jitter)*.095;
            occ+=texture(scene,p).a;
        }
    }
    c+=vec3(1.,.684,.374)*glow.z*(occ*.019+.039)*max(0.,1.-distanceToSun);
 }
 if(glow.w>.5){
    vec3 bloom=vec3(0.);
    if(viewport.w>.5)for(int i=0;i<8;i++){
        float a=float(i)*2.4;
        vec3 tap=texture(scene,uv+vec2(cos(a),sin(a))*viewport.xy*(2.3+float(i)*1.24)).rgb;
        bloom+=max(tap-.67,vec3(0.));
    }
    c+=bloom*.113;
    c+=vec3(.039,.009,.005)*glow.z*max(0.,1.-distanceToSun);
 }
 // Depth-aware resolve prevents dark fringes on car/forest silhouettes.
 float raw=texture(sceneDepth,uv).r;
 float z=aoParams.x*2400./max(.0001,2400.-raw*(2400.-aoParams.x));
 if(z<75.){
   float total=0.,weights=0.;
   for(int i=0;i<4;i++){
     vec2 off=vec2((i%2==0?-.5:.5),(i<2?-.5:.5))*aoParams.zw;
     vec2 a=texture(ambientOcclusion,uv+off).rg;
     float weight=1.-smoothstep(.40,1.5+z*.035,abs(a.g*75.-z));
     total+=a.r*weight;weights+=weight;
   }
   float ao=weights>.001?total/weights:1.;
   c*=mix(vec3(.49,.55,.63),vec3(1.),ao);
 }
 vec3 grade=c;
 // Neutral snow whites, cool shaded snow, deeper darks. A soft shoulder
 // protects snow texture instead of clipping it to featureless white.
 grade=max(vec3(0.),grade);
 grade=grade*(1.09+.025*grade)/(1.+.12*grade);
 grade=mix(vec3(dot(grade,lum)),grade,1.02);
 c=mix(c,grade,aoParams.y);
 c=(c-.41)*1.05+.416;
 c=mix(vec3(dot(c,lum)),c,.98);
 c+=vec3(.011,.008,.023)*(1.-c);
 vec2 off=uv-.5;
 c*=1.04-.46*dot(off,off);
 if(rainFX.x>.001){
    if(rainFX.y>.01){
        vec2 p=uv*vec2(viewport.z,1.);
        float streak=drops(p*vec2(158.,17.),18.,rainFX.z);
        if(viewport.w>.5)streak+=drops(p*vec2(86.,10.),10.,rainFX.z);
        c+=vec3(.151,.171,.191)*streak*rainFX.y*smoothstep(2.,12.,z);
    }
    c*=1.+.037*rainFX.w;
 }
 pixel=vec4(c,1.);
}
