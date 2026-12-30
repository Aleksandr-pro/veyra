#version 300 es
precision highp float;
in vec3 xyz,n,localPos;
in vec4 base;
in float lateral;
in vec2 panelUV;
out vec4 pixel;
uniform vec4 eye,sun,glassInfo; // plane z, side sign, has local reflection, wet
uniform mat4 glassVP;
uniform vec4 garageRoom;
uniform sampler2D panorama,windowMirror,grain;
vec3 environment(vec3 r){
    vec2 st=vec2(.522+atan(r.x,-r.z)*.159155,.5-asin(clamp(r.y,-1.,1.))*.31831);
    vec3 c=textureLod(panorama,st,.8).rgb;
    c*=mix(vec3(.42,.46,.45),vec3(1.,.99,.96),smoothstep(-.30,.21,r.y));
    c+=vec3(1.,.88,.68)*pow(max(dot(r,sun.xyz),0.),420.)*.75;
    return c;
}
void main(){
    vec3 V=normalize(eye.xyz-xyz);
    vec3 outward=vec3(0.,0.,glassInfo.y);
    bool exterior=dot(V,outward)>0.;
    vec3 N=exterior?outward:-outward;
    float cosI=clamp(dot(V,N),0.,1.);
    // Two air/glass interfaces with Schlick Fresnel. Outside reflections
    // strengthen at oblique angles; a clear view remains near perpendicular.
    float f0=exterior?.135:.065;
    float F=f0+(1.-f0)*pow(1.-cosI,exterior?3.7:5.);
    vec3 R=reflect(-V,N);
    vec3 reflected=environment(R);
    if(!exterior){
        // Approximate interior reflection of actual ceiling LED strips.
        // Exterior panorama stays out of room-side reflections.
        float t=(garageRoom.x+3.856-xyz.y)/max(R.y,.002);
        vec2 p=xyz.xz+R.xz*t;
        float dz=abs(p.y-(198.4+4.4*clamp(floor((p.y-196.2)/4.4),0.,3.)));
        float dx=min(abs(p.x-534.5),abs(p.x-541.1));
        float strip=step(.001,R.y)*(1.-smoothstep(1.68,1.88,dx))*(1.-smoothstep(.060,.12,dz));
        reflected=vec3(.12,.15,.17)+vec3(.79,.85,.91)*strip;
    }
    if(exterior&&glassInfo.z>.5){
        vec4 q=glassVP*vec4(xyz,1.);
        vec2 uv=q.xy/max(.0001,q.w)*.5+.5;
        float ok=step(.001,q.w)*smoothstep(.0,.025,uv.x)*smoothstep(.0,.025,uv.y)*(1.-smoothstep(.975,1.,uv.x))*(1.-smoothstep(.975,1.,uv.y));
        reflected=mix(reflected,texture(windowMirror,clamp(uv,0.,1.)).rgb,ok);
    }
    // Very subtle glass surface contamination, not a solid blue tint.
    float fine=texture(grain,vec2(xyz.x*.91,xyz.y*.69)).r;
    float streak=pow(max(0.,texture(grain,vec2(xyz.x*4.3,xyz.y*.095)).r-.49)*1.95,3.);
    float dust=.018+.030*streak+.008*fine;
    if(glassInfo.w>.5&&exterior)dust+=.028*streak;
    float tint=exterior?.047:.029;
    float alpha=clamp(F+tint+dust,.105,.955);
    vec3 neutral=exterior?vec3(.38,.46,.46):vec3(.48,.55,.55);
    vec3 color=(reflected*F+neutral*(alpha-F))/alpha;
    pixel=vec4(color,alpha);
}
