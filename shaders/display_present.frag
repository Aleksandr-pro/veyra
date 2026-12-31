// Final composed image is display-referred UNORM. Undo the sRGB transfer
// function only when the swapchain attachment itself performs that encode.
// Raw offscreen rows follow the original GL convention (bottom up).
#version 300 es
precision highp float;
in vec2 uv;
out vec4 pixel;
uniform sampler2D scene;
uniform vec4 displayInfo;
void main(){
 vec2 p=uv-.5;
 // Inverse sample mapping for clockwise pre-rotation in the natural buffer.
 // The compositor restores the logical orientation. Only this last sample
 // is rotated; aspect correction and HUD remain in display coordinates.
 if(displayInfo.w==1.)p=vec2(p.y,-p.x);
 else if(displayInfo.w==2.)p=-p;
 else if(displayInfo.w==3.)p=vec2(-p.y,p.x);
 float scaleX=min(1.,displayInfo.x/displayInfo.y);
 float scaleY=min(1.,displayInfo.y/displayInfo.x);
 p/=vec2(scaleX,scaleY);
 if(any(greaterThan(abs(p),vec2(.5)))){pixel=vec4(0.,0.,0.,1.);return;}
 vec3 c=texture(scene,vec2(p.x+.5,.5-p.y)).rgb;
 if(displayInfo.z>.5)c=mix(c/12.92,pow((c+.055)/1.055,vec3(2.4)),step(vec3(.04045),c));
 pixel=vec4(c,1.);
}
