#version 300 es
precision highp float;
in vec3 leaf;
uniform sampler2D foliage;
void main(){
 int m=int(leaf.z*255.+.5);
 if(m==17 && dot(leaf.xy,leaf.xy)>.62) discard;
 if(m>=32&&m<=35){
    vec2 uv=(vec2(float(m-32)+.5,1.5)+leaf.xy*.49)*vec2(.25,.5);
    if(textureLod(foliage,uv,2.).r<.43)discard;
 }
}
