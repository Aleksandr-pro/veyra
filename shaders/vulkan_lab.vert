#version 450
// Diagnostic pipeline only: exact clip-space geometry, no gameplay materials.
layout(location=0) in vec3 pos;
layout(location=1) in vec3 color;
layout(location=0) out vec3 tint;
void main() { gl_Position=vec4(pos,1.0); tint=color; }
