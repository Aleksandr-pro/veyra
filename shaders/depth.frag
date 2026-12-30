#version 300 es
precision highp float;
in vec3 leaf;
in vec2 canopyUV;
flat in highp int materialId;
uniform sampler2D foliage,canopyAtlas;
void main(){
 int m=materialId;
 if(m==138 && textureLod(canopyAtlas,canopyUV,1.4).a<.30)discard;
 if(m==17 && dot(leaf.xy,leaf.xy)>.62) discard;
 if((m>=32&&m<=35)||m==106){
    vec2 uv=(vec2(m==106?1.5:float(m-32)+.5,1.5)+leaf.xy*.49)*vec2(.25,.5);
    if(textureLod(foliage,uv,2.).r<.43)discard;
 }
}
