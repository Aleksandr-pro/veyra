#version 300 es
precision highp float;
in vec2 uv;
out vec4 pixel;
uniform vec4 dash,head;
// Coordinates in screen heights, origin at bottom centre. The driver moves
// against the instrument binnacle as the chassis loads up.
float band(float d,float w){return 1.-smoothstep(w-.00085,w+.00085,abs(d));}
float rounded(vec2 p, vec2 size,float r){
 vec2 q=abs(p)-size+r;
 return length(max(q,0.))+min(max(q.x,q.y),0.)-r;
}
float grain(vec2 p){return fract(52.982*fract(dot(p,vec2(.06711,.00584))))-.5;}
void main(){
 vec2 p=vec2((uv.x-.5)*dash.x,uv.y);
 p+=vec2(.029*head.x+.54*head.z,.013*head.y+.38*head.w);
 float x=p.x,y=p.y;
 float light=1.-.65*dash.w;
 float arch=.252+.062*(1.-smoothstep(.13,.37,abs(x)))+.017*cos(x*7.);
 float pillar=abs(x-.136)-.99+.42*y;
 vec2 wheel=vec2(x,y+.117);
 float radius=length(wheel);
 float rim=radius-.437;
 if(y>arch && abs(pillar)>.045 && abs(rim)>=.036)discard;
 float speck=grain(gl_FragCoord.xy);
 vec3 c=vec3(.036,.041,.05);
 if(y>arch && abs(rim)>=.036){
    c+=light*vec3(.082,.087,.091)*smoothstep(-.042,.04,pillar);
    c+=vec3(.18,.155,.125)*light*band(pillar+.035,.0015);
    c+=speck*.026;
    pixel=vec4(c,1.);return;
 }
 // Stitched dashboard and brushed alloy below the leather.
 float top=arch-y;
 c+=light*vec3(.137,.146,.155)*exp(-top*19.);
 c+=light*vec3(.24,.196,.164)*band(top-.004,.0015);
 c+=vec3(.145,.087,.054)*band(top-.034,.0011)*step(.42,fract(x*122.));
 float seam=.111+.048*cos(x*4.);
 if(y<seam)c=vec3(.056,.06,.067)+vec3(.02)*sin(1200.*(x+y))*.57;
 vec3 orange=vec3(1.,.24,.062);
 c+=band(y-seam,.005)*vec3(.44,.47,.49)*light;
 c+=orange*(.84*band(y-seam+.008,.001)+.15*exp(-abs(y-seam+.008)*170.));
 // Machined turbine vents.
 vec2 v=vec2(abs(x)-.486,y-.139);
 float r=length(v);
 if(r<.088){
    float shine=.65+.32*sin(atan(v.y,v.x)*3.);
    c=vec3(.032)+vec3(.69,.73,.78)*shine*light*(band(r-.081,.004)+.6*band(r-.065,.001));
    if(r<.065){
       c+=vec3(.14,.15,.16)*light*band(sin(atan(v.y,v.x)*6.+r*8.),.21);
       c+=vec3(.38)*light*band(r-.016,.006);
    }
 }
 float bezel=rounded(p-vec2(0.,.142),vec2(.286,.143),.071);
 if(bezel<.01){
    c=vec3(.018,.024,.032)+vec3(.11)*light*band(bezel,.003);
    c+=vec3(.024,.041,.058)*smoothstep(.03,.32,y);
    // Tachometer and illuminated sweep in front of driver.
    vec2 g=vec2(x,y-.11);
    float theta=atan(g.x,g.y);
    float q=(theta+1.35)/2.7;
    float len=length(g);
    if(q>0. && q<1.){
       vec3 col=q>.81?orange:vec3(.83,.91,1.);
       float t=fract(q*40.+.5);
       float tick=band(t-.5,.075)*band(len-.137,.006);
       float mark=band(fract(q*8.+.5)-.5,.024)*band(len-.132,.012);
       c+=col*(max(tick,mark)+band(len-.152,.0035)*(q<dash.z?1.:.19));
       c+=orange*band(q-dash.z,.004)*band(len-.121,.025);
    }
    c+=vec3(.11,.132,.15)*band(abs(x)-.194,.001)*band(y-.14,.061);
    for(int i=0;i<8;i++){
       float k=float(i);
       c+=vec3(.52,.715,.81)*band(y-.094-.011*k,.0028)*band(abs(x)-.224,.012+k*.001);
    }
 }
 c+=speck*.025;
 // Rim, red centre index, stitch line and leather texture rotate together.
 float t=atan(wheel.x,wheel.y)-dash.y;
 if(abs(rim)<.036){
    float n=rim/.036;
    float shine=pow(max(0.,1.-abs(n-.47)),3.);
    c=vec3(.032,.037,.047)+(1.-n*n)*vec3(.079,.082,.086)*light;
    c+=vec3(.18,.16,.14)*shine*light;
    c+=.035*speck;
    c+=vec3(.49,.074,.027)*band(rim+.024,.0014)*step(.46,fract(t*48.));
    c+=vec3(.93,.101,.029)*band(sin(.5*t),.013)*(.92-.53*n*n);
 }
 pixel=vec4(c,1.);
}
