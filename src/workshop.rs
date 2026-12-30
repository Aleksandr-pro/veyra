// Original garage equipment, built as individual solid/hollow parts at
// plausible human scale. Coordinates local to each rack or workstation.
use crate::{garage,mesh::*,road::{World,Material}};
use glam::{vec2,vec3,Vec3};
use std::f32::consts::TAU;
const Y:Vec3=Vec3::Y;
pub const CARDBOARD:u32=61<<24;
pub const PLYWOOD:u32=62<<24;
pub const STEEL:u32=63<<24;
pub const COAT:u32=64<<24;
pub const PLASTIC:u32=65<<24;
pub const TIRE:u32=66<<24;
pub const LABEL:u32=67<<24;
pub const PEG:u32=68<<24;
const DARK:u32=COAT|0x343c43;
const BLACK:u32=PLASTIC|0x22292d;
const SILVER:u32=STEEL|0xa0adb3;
const RED:u32=COAT|0xa52c28;
const BLUE:u32=COAT|0x3b6071;
const PAPER:u32=LABEL|0xe6e1ce;

#[derive(Clone,Copy)]
struct Pose {o:Vec3,u:Vec3,f:Vec3}
impl Pose {
    fn new(x:f32,y:f32,z:f32,f:Vec3)->Self{Self{o:vec3(x,garage::floor()+y,z),u:Y.cross(f).normalize(),f}}
    fn at(self,x:f32,y:f32,z:f32)->Vec3{self.o+self.u*x+Y*y+self.f*z}
    fn offset(self,x:f32,y:f32,z:f32)->Self{Self{o:self.at(x,y,z),..self}}
    fn rot(self,a:f32)->Self{let (s,c)=a.sin_cos();Self{u:self.u*c-self.f*s,f:self.f*c+self.u*s,..self}}
    fn b(self,m:&mut Mesh,x:f32,y:f32,z:f32,w:f32,h:f32,d:f32,c:u32){m.obb(self.at(x,y,z),self.u*w,Y*h,self.f*d,c)}
    fn pipe(self,m:&mut Mesh,a:Vec3,b:Vec3,r1:f32,r2:f32,c:u32,n:u32){m.pipe(self.at(a.x,a.y,a.z),self.at(b.x,b.y,b.z),r1,r2,c,n)}
    fn rect(self,m:&mut Mesh,x:f32,y:f32,z:f32,w:f32,h:f32,c:u32){
        m.quad(self.at(x-w/2.,y-h/2.,z),self.at(x+w/2.,y-h/2.,z),self.at(x+w/2.,y+h/2.,z),self.at(x-w/2.,y+h/2.,z),c)
    }
    // Chamfer-edged octagon body with slight corner wear. Top and bottom
    // faces close the volume; actual angled faces produce edge highlights.
    fn bevel(self,m:&mut Mesh,w:f32,h:f32,d:f32,b:f32,c:u32) {
        let b=b.min(w*0.17).min(d*0.17).min(h*0.23);
        let ring=|y:f32,s:f32| {
            let x=w*0.5-s;let z=d*0.5-s;
            [(-x+b,-z),(x-b,-z),(x,-z+b),(x,z-b),(x-b,z),(-x+b,z),(-x,z-b),(-x,-z+b)].map(|(x,z)|self.at(x,y,z))
        };
        let r=[ring(0.,b*0.58),ring(b,0.),ring(h-b,0.),ring(h,b*0.58)];
        for k in 0..8{
            let j=(k+1)%8;
            for h in 0..3{m.quad(r[h][k],r[h][j],r[h+1][j],r[h+1][k],if h==1{c}else{tint(c,1.06)});}
            m.tri(self.at(0.,0.,0.),r[0][j],r[0][k],tint(c,0.89));
            m.tri(self.at(0.,h,0.),r[3][k],r[3][j],tint(c,1.03));
        }
    }
}
fn glyph(ch:char)->[u8;7] {
    match ch {
        'A'=>[14,17,17,31,17,17,17],'B'=>[30,17,17,30,17,17,30],
        'C'=>[15,16,16,16,16,16,15],'D'=>[30,17,17,17,17,17,30],
        'E'=>[31,16,16,30,16,16,31],'F'=>[31,16,16,30,16,16,16],
        'G'=>[15,16,16,23,17,17,15],'H'=>[17,17,17,31,17,17,17],
        'I'=>[31,4,4,4,4,4,31],'J'=>[7,2,2,2,18,18,12],
        'K'=>[17,18,20,24,20,18,17],'L'=>[16,16,16,16,16,16,31],
        'M'=>[17,27,21,21,17,17,17],'N'=>[17,25,21,19,17,17,17],
        'O'=>[14,17,17,17,17,17,14],'P'=>[30,17,17,30,16,16,16],
        'Q'=>[14,17,17,17,21,18,13],'R'=>[30,17,17,30,20,18,17],
        'S'=>[15,16,16,14,1,1,30],'T'=>[31,4,4,4,4,4,4],
        'U'=>[17,17,17,17,17,17,14],'V'=>[17,17,17,17,10,10,4],
        'W'=>[17,17,17,21,21,27,17],'X'=>[17,10,4,4,4,10,17],
        'Y'=>[17,17,10,4,4,4,4],'Z'=>[31,1,2,4,8,16,31],
        '0'=>[14,17,19,21,25,17,14],'1'=>[4,12,4,4,4,4,14],
        '2'=>[14,17,1,2,4,8,31],'3'=>[30,1,1,14,1,1,30],
        '4'=>[2,6,10,18,31,2,2],'5'=>[31,16,16,30,1,1,30],
        '6'=>[14,16,16,30,17,17,14],'7'=>[31,1,2,4,8,8,8],
        '8'=>[14,17,17,14,17,17,14],'9'=>[14,17,17,15,1,1,14],
        '-'=>[0,0,0,31,0,0,0],_=>[0;7]
    }
}
fn text(m:&mut Mesh,p:Pose,t:&str,y:f32,z:f32,pix:f32,c:u32) {
    let base=-((t.chars().count()*6-1) as f32)*pix*0.5;
    for(i,ch)in t.chars().enumerate(){for(j,row)in glyph(ch).into_iter().enumerate(){for k in 0..5{
        if row&(1<<(4-k))!=0 {p.rect(m,base+(i*6+k)as f32*pix,y+(3.-j as f32)*pix,z,pix*0.94,pix*0.94,c);}
    }}}
}
fn tag(m:&mut Mesh,p:Pose,w:f32,h:f32,y:f32,z:f32,name:&str,serial:usize) {
    p.rect(m,0.,y,z,w,h,PAPER);
    p.rect(m,0.,y+h*0.37,z+0.001,w*0.90,h*0.11,LABEL|0x596666);
    let pix=(w/(name.chars().count() as f32*6.+2.)).min(h*0.043);
    text(m,p,name,y+h*0.16,z+0.0014,pix,LABEL|0x303635);
    for k in 0..19{let bar=if (k+serial)%4==0{0.50}else if k%3==0{0.86}else{0.32};p.rect(m,(k as f32-9.)*w*0.04,y-h*0.18,z+0.0015,w*0.018*bar,h*0.28,LABEL|0x232826);}
    p.rect(m,0.,y-h*0.39,z+0.001,w*0.62,h*0.025,LABEL|0x777a70);
}
fn carton(m:&mut Mesh,p:Pose,w:f32,h:f32,d:f32,id:usize,open:bool,name:&str){
    let color=CARDBOARD|[0xb18b60,0xc3a27b,0x9f7951,0xbd9968][id%4];
    let t=0.008;
    if open{
        p.b(m,0.,t*0.5,0.,w,t,d,color);
        for s in [-1.,1.]{
            p.b(m,s*(w*0.5-t*0.5),h*0.5,0.,t,h,d,color);
            p.b(m,0.,h*0.5,s*(d*0.5-t*0.5),w,h,t,tint(color,0.96));
            let slope=0.22+0.10*(id%3) as f32;
            m.obb(p.at(s*(w*0.5+w*0.18),h+w*0.11,0.),p.u*(s*w*0.40)+Y*(w*slope),Y*t,p.f*(d-0.01),color);
            m.obb(p.at(0.,h+d*0.10,s*(d*0.5+d*0.20)),p.u*(w-0.012),Y*t,p.f*(s*d*0.43)+Y*(d*0.20),tint(color,1.06));
        }
        // Loose packaging and a smaller parts packet inside, not a solid lid.
        p.b(m,-w*0.12,h*0.26,0.,w*0.34,h*0.49,d*0.66,PLASTIC|0x6e7775);
        p.b(m,w*0.16,h*0.18,d*0.05,w*0.29,h*0.30,d*0.36,PAPER);
        for j in 0..5{let x=(j as f32-2.)*w*0.065;m.tri(p.at(x-w*0.05,h*0.35,-d*0.18),p.at(x+w*0.06,h*0.43,-d*0.06),p.at(x+w*0.09,h*0.25,d*0.2),tint(CARDBOARD|0xc3a785,0.86+0.08*(j%3)as f32));}
    }else{
        p.bevel(m,w,h,d,0.010,color);
        // Two folded lid flaps separated by a recessed seam, packing tape
        // follows the actual seam over the top and down the side.
        p.b(m,0.,h+0.001,0.,w*0.96,0.003,0.006,LABEL|0x745735);
        p.b(m,0.,h+0.004,0.,w*0.19,0.005,d*0.99,LABEL|0xad7840);
        p.b(m,0.,h-0.031,d*0.5+0.002,w*0.19,0.066,0.004,LABEL|0xad7840);
        p.b(m,0.,h-0.031,-d*0.5-0.002,w*0.19,0.066,0.004,LABEL|0xad7840);
    }
    // Corrugated fold seams and bruised bottom corners.
    for s in [-1.,1.]{
        p.rect(m,s*(w*0.5-0.014),h*0.5,d*0.5+0.001,0.006,h*0.90,LABEL|0x8e6a44);
        p.rect(m,s*(w*0.5-0.027),0.052,d*0.5+0.001,0.040,0.070,LABEL|0x9a7953);
    }
    let label=p.offset(-w*0.16,0.,0.);
    tag(m,label,w*0.47,h*0.38,h*0.48,d*0.5+0.003,name,id);
    // Standard up arrows, printed not luminous.
    let q=p.offset(w*0.31,h*0.22,d*0.5+0.004);
    for x in [-0.022,0.022]{q.rect(m,x,0.,0.,0.008,0.035,LABEL|0x49443b);m.tri(q.at(x-0.014,0.016,0.),q.at(x+0.014,0.016,0.),q.at(x,0.040,0.),LABEL|0x49443b);}
}
fn tote(m:&mut Mesh,p:Pose,w:f32,h:f32,d:f32,c:u32,open:bool,id:usize) {
    let c=PLASTIC|c;
    if open {
        p.b(m,0.,0.014,0.,w*0.92,0.028,d*0.90,c);
        for s in [-1.,1.]{
            p.b(m,s*(w*0.5-0.014),h*0.5,0.,0.028,h,d,c);
            p.b(m,0.,h*0.5,s*(d*0.5-0.014),w,h,0.028,c);
            p.b(m,s*(w*0.5-0.005),h-0.014,0.,0.045,0.033,d+0.018,tint(c,1.16));
            p.b(m,0.,h-0.014,s*(d*0.5-0.005),w+0.018,0.033,0.045,tint(c,1.16));
        }
        for j in 0..3{p.b(m,(j as f32-1.)*w*0.27,h*0.17,0.,w*0.19,h*0.29,d*0.65,STEEL|0x666b6e);}
    }else{
        p.bevel(m,w,h,d,0.017,c);
        p.offset(0.,h,0.).bevel(m,w+0.026,0.036,d+0.025,0.012,tint(c,1.12));
        for s in [-1.,1.]{p.b(m,s*w*0.32,h-0.025,d*0.5+0.014,0.075,0.061,0.035,BLACK);}
    }
    for i in 0..6{
        let x=(i as f32-2.5)*w*0.15;
        p.b(m,x,h*0.47,d*0.5+0.007,0.022,h*0.74,0.014,tint(c,0.78));
    }
    p.rect(m,0.,h*0.62,d*0.5+0.015,w*0.34,0.047,BLACK);
    p.b(m,0.,h*0.66,d*0.5+0.025,w*0.34,0.012,0.029,tint(c,1.24));
    tag(m,p.offset(0.,0.,0.),w*0.30,h*0.23,h*0.26,d*0.5+0.017,["M8","BOLTS","CLIPS"][id%3],id);
}
fn bottle(m:&mut Mesh,p:Pose,w:f32,h:f32,d:f32,col:u32,name:&str,id:usize){
    let c=PLASTIC|col;
    p.bevel(m,w,h*0.72,d,0.018,c);
    // Rounded shoulder with a real hollow molded grip.
    p.offset(0.,h*0.70,0.).bevel(m,w*0.92,h*0.12,d*0.91,0.015,c);
    let hx=w*0.17;let capx=-w*0.27;
    p.b(m,hx-w*0.17,h*0.87,0.,w*0.09,h*0.17,d*0.51,c);
    p.b(m,hx+w*0.17,h*0.87,0.,w*0.09,h*0.17,d*0.51,c);
    p.b(m,hx,h*0.96,0.,w*0.43,h*0.07,d*0.51,c);
    p.pipe(m,vec3(capx,h*0.77,0.),vec3(capx,h*0.90,0.),w*0.12,w*0.12,c,10);
    p.pipe(m,vec3(capx,h*0.88,0.),vec3(capx,h*0.99,0.),w*0.16,w*0.16,BLACK,14);
    for k in 0..12{let a=k as f32*TAU/12.;p.pipe(m,vec3(capx+a.cos()*w*0.159,h*0.887,a.sin()*w*0.159),vec3(capx+a.cos()*w*0.159,h*0.981,a.sin()*w*0.159),w*0.008,w*0.008,PLASTIC|0x545e62,4);}
    // Commercial-looking but original unbranded packaging.
    p.rect(m,0.,h*0.39,d*0.5+0.003,w*0.74,h*0.43,[LABEL|0xdfded3,LABEL|0x526c82,LABEL|0x9c703d][id%3]);
    p.rect(m,0.,h*0.50,d*0.5+0.004,w*0.65,h*0.092,LABEL|0x242c30);
    text(m,p,name,h*0.499,d*0.5+0.005,(w*0.65/(name.len()as f32*6.)).min(h*0.012),PAPER);
    p.rect(m,0.,h*0.34,d*0.5+0.005,w*0.48,h*0.040,PAPER);
    p.rect(m,0.,h*0.285,d*0.5+0.005,w*0.36,h*0.026,LABEL|0x2e353a);
}
fn aerosol(m:&mut Mesh,p:Pose,r:f32,h:f32,col:u32){
    p.pipe(m,vec3(0.,0.012,0.),vec3(0.,h*0.81,0.),r,r,COAT|col,14);
    p.pipe(m,vec3(0.,0.005,0.),vec3(0.,0.022,0.),r*1.03,r*1.03,SILVER,14);
    p.pipe(m,vec3(0.,h*0.80,0.),vec3(0.,h*0.86,0.),r,r*0.70,SILVER,14);
    p.pipe(m,vec3(0.,h*0.86,0.),vec3(0.,h,0.),r*0.72,r*0.72,PLASTIC|0x24292e,12);
    p.pipe(m,vec3(0.,h*0.30,0.),vec3(0.,h*0.48,0.),r*1.004,r*1.004,LABEL|0xe2d8bf,14);
    p.rect(m,0.,h*0.39,r+0.001,r*1.15,h*0.045,LABEL|0x52616b);
}
fn box_tray(m:&mut Mesh,p:Pose,w:f32,d:f32){
    p.b(m,0.,0.012,0.,w,0.024,d,BLACK);
    for s in [-1.,1.]{p.b(m,s*w*0.49,0.043,0.,0.025,0.085,d,BLUE);p.b(m,0.,0.043,s*d*0.49,w,0.085,0.025,BLUE);}
    for i in 0..5{
        let x=(i as f32-2.)*w*0.16;
        p.pipe(m,vec3(x,0.026,0.),vec3(x,0.075+0.012*i as f32,0.),0.021+0.003*i as f32,0.021+0.003*i as f32,SILVER,10);
        p.pipe(m,vec3(x,0.077+0.012*i as f32,0.),vec3(x,0.080+0.012*i as f32,0.),0.012,0.012,BLACK,8);
    }
}
fn ring_face(m:&mut Mesh,p:Pose,x:f32,y:f32,z:f32,r:f32,inner:f32,th:f32,start:f32,span:f32,n:u32,c:u32){
    let pt=|a:f32,rr:f32,zz:f32|p.at(x+a.cos()*rr,y+a.sin()*rr,zz);
    for i in 0..n{
        let a=start+span*i as f32/n as f32;let b=start+span*(i+1)as f32/n as f32;
        let (f,g)=(z+th*0.5,z-th*0.5);
        m.quad(pt(a,r,f),pt(b,r,f),pt(b,inner,f),pt(a,inner,f),c);
        m.quad(pt(a,r,g),pt(a,inner,g),pt(b,inner,g),pt(b,r,g),c);
        m.quad(pt(a,r,g),pt(b,r,g),pt(b,r,f),pt(a,r,f),tint(c,0.85));
        m.quad(pt(a,inner,f),pt(b,inner,f),pt(b,inner,g),pt(a,inner,g),tint(c,0.77));
    }
    if span<TAU-0.01{
        for a in [start,start+span]{m.quad(pt(a,inner,z-th*0.5),pt(a,r,z-th*0.5),pt(a,r,z+th*0.5),pt(a,inner,z+th*0.5),c);}
    }
}
fn wrench(m:&mut Mesh,p:Pose,x:f32,y:f32,z:f32,len:f32,s:f32){
    let r=0.023*s;let thickness=0.010*s;
    p.b(m,x,y-len*0.48,z,0.020*s,len*0.75,thickness,SILVER);
    ring_face(m,p,x,y,z,r,r*0.52,thickness,0.,TAU,12,SILVER);
    // Full open-ended wrench jaws, with real mouth gap in the lower ring.
    ring_face(m,p,x,y-len,z,r*1.17,r*0.65,thickness,4.72+0.60,TAU-1.20,14,SILVER);
    p.b(m,x,y-len*0.49,z+thickness*0.5,0.011*s,len*0.48,0.002,STEEL|0x7b858a);
}
fn screwdriver(m:&mut Mesh,p:Pose,x:f32,y:f32,z:f32,len:f32,id:usize){
    let handle=[0xb93f32,0x405b8c,0xd4a64e,0x3e585a][id%4];
    p.pipe(m,vec3(x,y,z),vec3(x,y-len*0.36,z),0.018,0.019,PLASTIC|handle,9);
    p.pipe(m,vec3(x,y-len*0.36,z),vec3(x,y-len,z),0.0065,0.005,SILVER,7);
    for s in [-1.,1.]{p.b(m,x+s*0.017,y-len*0.17,z,0.005,len*0.28,0.012,BLACK);}
    p.b(m,x,y-len,z,0.016,0.015,0.007,SILVER);
}
fn pliers(m:&mut Mesh,p:Pose,x:f32,y:f32,z:f32,col:u32){
    for s in [-1.,1.]{
        p.pipe(m,vec3(x+s*0.064,y-0.16,z),vec3(x+s*0.019,y-0.035,z),0.017,0.014,PLASTIC|col,8);
        p.pipe(m,vec3(x+s*0.019,y-0.035,z),vec3(x,y+0.014,z),0.015,0.014,SILVER,8);
        p.pipe(m,vec3(x,y+0.014,z),vec3(x+s*0.036,y+0.078,z),0.015,0.009,SILVER,8);
        p.b(m,x+s*0.024,y+0.084,z,0.026,0.030,0.022,SILVER);
    }
    ring_face(m,p,x,y,z+0.013,0.015,0.005,0.006,0.,TAU,10,STEEL|0x76828a);
}
fn hammer(m:&mut Mesh,p:Pose,x:f32,y:f32,z:f32){
    p.pipe(m,vec3(x,y-0.28,z),vec3(x,y,z),0.015,0.012,PLYWOOD|0xa88158,8);
    p.b(m,x,y,z,0.145,0.065,0.058,STEEL|0x646c71);
    p.b(m,x-0.077,y,z,0.044,0.052,0.052,SILVER);
    for s in [-1.,1.]{p.b(m,x+0.079,y,z+s*0.014,0.034,0.044,0.016,SILVER);}
}
fn ratchet(m:&mut Mesh,p:Pose,x:f32,y:f32,z:f32,len:f32){
    p.pipe(m,vec3(x,y-0.034,z),vec3(x,y-len,z),0.013,0.011,SILVER,9);
    p.pipe(m,vec3(x,y-len*0.59,z),vec3(x,y-len,z),0.020,0.020,BLACK,10);
    ring_face(m,p,x,y,z,0.036,0.018,0.018,0.,TAU,16,SILVER);
    p.b(m,x,y,z+0.016,0.024,0.022,0.032,STEEL|0x7d888d);
}
fn pegboard(m:&mut Mesh,p:Pose,kind:usize){
    p.b(m,0.,1.70,0.,2.61,1.23,0.045,PEG|0x3c474b);
    for x in [-1.31,1.31]{p.b(m,x,1.70,0.006,0.045,1.30,0.074,DARK);}
    for y in [1.065,2.335]{p.b(m,0.,y,0.009,2.65,0.04,0.075,DARK);}
    // Peg hooks themselves have vertical legs and short bent ends.
    for k in 0..7{let x=-1.08+k as f32*0.32;p.pipe(m,vec3(x,2.06,0.026),vec3(x,2.06,0.072),0.006,0.006,SILVER,5);p.pipe(m,vec3(x,2.06,0.072),vec3(x,2.03,0.082),0.006,0.006,SILVER,5);}
    match kind {
        0=>{
            for k in 0..7 {wrench(m,p,-1.08+k as f32*0.27,2.025,0.090,0.22+k as f32*0.017,0.78+k as f32*0.075);}
            ratchet(m,p,0.91,1.99,0.091,0.31);pliers(m,p,-0.86,1.41,0.088,0xa3342a);hammer(m,p,0.57,1.36,0.085);
            for k in 0..5{screwdriver(m,p,-0.50+0.17*k as f32,1.50,0.088,0.19+0.024*(k%3)as f32,k);}
        }
        1=>{
            for k in 0..6{screwdriver(m,p,-1.03+0.17*k as f32,2.025,0.089,0.18+0.025*k as f32,k);}
            for k in 0..3{pliers(m,p,-0.86+0.33*k as f32,1.57,0.088,[0xb84132,0xdbb34f,0x3b7292][k]);}
            ratchet(m,p,0.75,2.00,0.091,0.33);wrench(m,p,1.02,2.00,0.09,0.28,1.);
            p.offset(0.74,1.15,0.073).bevel(m,0.26,0.38,0.13,0.024,PLASTIC|0xd0a23d);
            p.rect(m,0.74,1.405,0.145,0.18,0.093,PLASTIC|0x626d5a);
            text(m,p.offset(0.74,0.,0.),"12",1.405,0.147,0.009,LABEL|0x242c25);
            ring_face(m,p,0.74,1.27,0.156,0.047,0.012,0.021,0.,TAU,12,BLACK);
        }
        2=>{
            for k in 0..4{wrench(m,p,-1.03+k as f32*0.30,2.03,0.09,0.26+k as f32*0.014,1.1);}
            hammer(m,p,0.51,1.99,0.09);ratchet(m,p,0.93,2.04,0.09,0.39);
            for k in 0..4{screwdriver(m,p,-0.95+0.22*k as f32,1.51,0.09,0.22,k);}
            pliers(m,p,0.38,1.44,0.09,0x475e78);
            p.b(m,0.95,1.28,0.076,0.42,0.07,0.06,STEEL|0x66737b);
            for k in 0..5{p.pipe(m,vec3(0.81+0.067*k as f32,1.31,0.089),vec3(0.81+0.067*k as f32,1.38,0.089),0.024,0.024,SILVER,8);}
        }
        _=>{
            ratchet(m,p,-1.02,2.06,0.09,0.57);ratchet(m,p,-0.71,2.06,0.09,0.39);
            for k in 0..5{wrench(m,p,-0.28+0.29*k as f32,2.04,0.09,0.27+0.02*k as f32,0.95+0.07*k as f32);}
            pliers(m,p,-0.62,1.44,0.09,0xcb963d);hammer(m,p,0.92,1.51,0.09);screwdriver(m,p,0.35,1.52,0.089,0.31,1);
            for k in 0..5{p.pipe(m,vec3(-0.27+0.10*k as f32,1.16,0.089),vec3(-0.27+0.10*k as f32,1.24,0.089),0.032,0.032,SILVER,10);}
        }
    }
}
fn wheels(m:&mut Mesh,p:Pose,w:f32,d:f32){
    for s in [-1.,1.]{for t in [-1.,1.]{
        let q=p.offset(s*w*0.40,0.,t*d*0.38);
        q.b(m,0.,0.12,0.,0.065,0.10,0.062,SILVER);
        q.pipe(m,vec3(-0.028,0.058,0.),vec3(0.028,0.058,0.),0.052,0.052,TIRE|0x30353a,12);
        q.pipe(m,vec3(-0.031,0.058,0.),vec3(0.031,0.058,0.),0.018,0.018,SILVER,9);
    }}
}
fn tool_chest(m:&mut Mesh,p:Pose,w:f32,h:f32,d:f32,col:u32,n:usize){
    wheels(m,p,w,d);
    p.offset(0.,0.14,0.).bevel(m,w,h-0.14,d,0.019,COAT|col);
    p.b(m,0.,h,0.,w+0.028,0.043,d+0.026,BLACK);
    p.rect(m,0.,(h+0.14)*0.5,d*0.5+0.002,w*0.94,(h-0.14)*0.94,DARK);
    let height=(h-0.205)/n as f32;
    for k in 0..n{
        let y=0.17+(k as f32+0.5)*height;
        p.b(m,0.,y,d*0.5+0.025,w*0.91,height-0.012,0.042,tint(COAT|col,0.92+0.025*(k%4) as f32));
        // Gapped U-shaped extruded pull, retaining bolts and small drawer label.
        for s in [-1.,1.]{p.b(m,s*w*0.32,y+height*0.19,d*0.5+0.062,0.045,0.035,0.055,SILVER);}
        p.b(m,0.,y+height*0.19,d*0.5+0.091,w*0.66,0.027,0.024,SILVER);
        p.rect(m,-w*0.36,y-height*0.27,d*0.5+0.048,w*0.11,0.026,PAPER);
    }
    ring_face(m,p,w*0.36,h-0.085,d*0.5+0.054,0.016,0.006,0.011,0.,TAU,10,SILVER);
    p.b(m,0.,h+0.018,-d*0.31,w*0.94,0.029,0.035,BLACK);
}
fn vise(m:&mut Mesh,p:Pose) {
    p.pipe(m,vec3(0.,0.012,0.),vec3(0.,0.039,0.),0.12,0.12,COAT|0x536571,16);
    p.offset(0.,0.037,0.).bevel(m,0.23,0.13,0.28,0.032,BLUE);
    for z in [-0.075,0.095]{p.b(m,0.,0.19,z,0.23,0.082,0.09,COAT|0x49697b);p.b(m,0.,0.229,z,0.235,0.022,0.087,SILVER);}
    for k in 0..11{let x=(k as f32-5.)*0.019;p.b(m,x,0.242,0.093,0.008,0.004,0.08,STEEL|0x76848c);}
    p.pipe(m,vec3(0.,0.12,0.08),vec3(0.,0.12,0.25),0.021,0.021,SILVER,10);
    p.pipe(m,vec3(-0.11,0.12,0.24),vec3(0.11,0.12,0.24),0.009,0.009,SILVER,8);
    for s in [-1.,1.]{p.pipe(m,vec3(s*0.115,0.12,0.240),vec3(s*0.135,0.12,0.240),0.014,0.014,SILVER,10);}
}
fn drill(m:&mut Mesh,p:Pose){
    p.offset(0.,0.0,0.).bevel(m,0.18,0.065,0.12,0.015,BLACK);
    m.obb(p.at(0.,0.133,-0.027),p.u*0.074,Y*0.16-p.f*0.035,p.f*0.073,PLASTIC|0x346a83);
    p.offset(0.,0.198,0.02).bevel(m,0.124,0.12,0.23,0.029,PLASTIC|0x3c7a91);
    p.pipe(m,vec3(0.,0.254,0.13),vec3(0.,0.254,0.195),0.043,0.038,BLACK,12);
    p.pipe(m,vec3(0.,0.254,0.190),vec3(0.,0.254,0.221),0.031,0.016,SILVER,12);
    for s in [-1.,1.]{for j in 0..4{p.b(m,s*0.063,0.251-j as f32*0.016,-0.045,0.005,0.008,0.048,BLACK);}}
    p.b(m,0.,0.166,0.014,0.034,0.035,0.032,PLASTIC|0xe3ab49);
}
fn tire(m:&mut Mesh,p:Pose,r:f32,t:f32,id:usize){
    // Closed revolved rubber profile, with ACTUAL hollow centre rather
    // than a dark disc. Inner sidewall and curved shoulder share vertices.
    let rs=[(r*0.57,0.018),(r*0.79,0.004),(r*0.94,0.022),(r,t*0.17),(r,t*0.50),(r,t*0.83),(r*0.94,t-0.022),(r*0.79,t-0.004),(r*0.57,t-0.018),(r*0.55,t*0.50)];
    for k in 0..32{
        let a=k as f32*TAU/32.;let b=(k+1)as f32*TAU/32.;
        let at=|i:usize,a:f32|p.at(rs[i].0*a.cos(),rs[i].1,rs[i].0*a.sin());
        for j in 0..rs.len(){let l=(j+1)%rs.len();
            m.quad(at(j,a),at(j,b),at(l,b),at(l,a),TIRE|if j==3||j==4{0x323538}else{0x282e32});
        }
        for s in [-1.,1.]{
            let a=a+0.016*s;let b=a+0.045;let rr=r+0.0015;
            let (y0,y1)=(t*(0.18+0.17*s.max(0.)),t*(0.53+0.18*s.max(0.)));
            m.quad(p.at(rr*a.cos(),y0,rr*a.sin()),p.at(rr*b.cos(),y0,rr*b.sin()),
                p.at(rr*(b+0.075*s).cos(),y1,rr*(b+0.075*s).sin()),p.at(rr*(a+0.075*s).cos(),y1,rr*(a+0.075*s).sin()),TIRE|0x14181b);
        }
    }
    if id%2==0{let q=p.offset(0.,t-0.001,0.);for k in 0..8{
        let a=k as f32*TAU/8.;q.b(m,a.cos()*r*0.78,0.,a.sin()*r*0.78,0.025,0.004,0.009,TIRE|0x3a3f42);
    }}
}
fn compressor(m:&mut Mesh,p:Pose){
    // Horizontal tank, rounded pressure vessel ends, welded seam and
    // actual finned motor, pressure gauge, drain valve, wheels and handle.
    let tank=|m:&mut Mesh,z0:f32,z1:f32,r0:f32,r1:f32|p.pipe(m,vec3(0.,0.37,z0),vec3(0.,0.37,z1),r0,r1,RED,20);
    tank(m,-0.35,0.35,0.23,0.23);for s in [-1.,1.]{
        tank(m,s*0.35,s*0.43,0.23,0.195);tank(m,s*0.43,s*0.47,0.195,0.12);tank(m,s*0.47,s*0.48,0.12,0.02);
        p.pipe(m,vec3(0.,0.37,s*0.30),vec3(0.,0.37,s*0.312),0.232,0.232,COAT|0x80342a,20);
    }
    for s in [-1.,1.]{p.pipe(m,vec3(s*0.20,0.14,-0.27),vec3(s*0.30,0.14,-0.27),0.13,0.13,TIRE|0x2f3437,14);p.pipe(m,vec3(s*0.30,0.14,-0.27),vec3(s*0.305,0.14,-0.27),0.055,0.055,SILVER,12);}
    p.b(m,0.,0.06,0.31,0.25,0.12,0.12,DARK);
    p.b(m,0.,0.63,-0.04,0.36,0.085,0.50,DARK);
    p.offset(0.,0.67,-0.05).bevel(m,0.21,0.23,0.32,0.028,COAT|0x566067);
    for j in 0..7{p.b(m,0.,0.76,-0.21+j as f32*0.049,0.249,0.142,0.014,STEEL|0x6f7a80);}
    p.pipe(m,vec3(0.,0.78,0.13),vec3(0.,0.78,0.21),0.093,0.093,DARK,15);
    p.pipe(m,vec3(0.,0.78,0.21),vec3(0.,0.78,0.216),0.078,0.078,BLACK,15);
    for j in 0..7{let x=(j as f32-3.)*0.018;p.b(m,x,0.78,0.222,0.008,0.13,0.006,STEEL|0x626d72);}
    for x in [-0.105,0.105]{p.pipe(m,vec3(x,0.65,0.29),vec3(x,0.80,0.29),0.016,0.016,SILVER,8);ring_face(m,p,x,0.81,0.306,0.058,0.042,0.021,0.,TAU,18,SILVER);p.pipe(m,vec3(x,0.81,0.305),vec3(x,0.81,0.318),0.042,0.042,PAPER,18);for k in 0..9{let a=0.43+k as f32*0.39;p.rect(m,x+0.031*a.cos(),0.81+0.031*a.sin(),0.319,0.004,0.009,LABEL|0x333638);} p.rect(m,x,0.823,0.320,0.004,0.035,LABEL|0xa62e28);}
    for s in [-1.,1.]{p.pipe(m,vec3(s*0.18,0.45,0.35),vec3(s*0.18,0.67,0.52),0.023,0.023,STEEL|0x899295,8);}
    p.pipe(m,vec3(-0.18,0.67,0.52),vec3(0.18,0.67,0.52),0.027,0.027,BLACK,8);
    tag(m,p,0.22,0.10,0.38,0.232,"AIR",1);
    // Hanging coiled air hose with individual loops. No functional high-pressure system.
    for i in 0..60{let a=i as f32*TAU/18.;let b=(i+1)as f32*TAU/18.;let pt=|t:f32,k:usize|vec3(0.16+0.09*t.cos(),0.51+0.09*t.sin(),0.255+k as f32*0.0017);p.pipe(m,pt(a,i),pt(b,i+1),0.008,0.008,PLASTIC|0xc89548,5);}
}
fn floor_jack(m:&mut Mesh,p:Pose){
    for s in [-1.,1.]{p.b(m,s*0.095,0.063,0.,0.055,0.087,0.65,RED);for z in [-0.25,0.25]{p.pipe(m,vec3(s*0.092,0.048,z),vec3(s*0.16,0.048,z),0.044,0.044,TIRE|0x30363a,10);}}
    p.b(m,0.,0.11,0.,0.15,0.10,0.42,RED);
    m.obb(p.at(0.,0.16,0.03),p.u*0.09,Y*0.045,p.f*0.30+Y*0.12,COAT|0xac443a);
    p.pipe(m,vec3(0.,0.23,0.16),vec3(0.,0.27,0.16),0.073,0.073,BLACK,16);
    p.pipe(m,vec3(0.,0.12,-0.25),vec3(0.,0.49,-0.54),0.015,0.015,SILVER,8);
    p.pipe(m,vec3(0.,0.37,-0.44),vec3(0.,0.55,-0.58),0.023,0.023,BLACK,8);
}
fn extinguisher(m:&mut Mesh,p:Pose){
    p.pipe(m,vec3(0.,0.02,0.),vec3(0.,0.08,0.),0.074,0.084,RED,14);
    p.pipe(m,vec3(0.,0.08,0.),vec3(0.,0.47,0.),0.084,0.084,RED,16);
    p.pipe(m,vec3(0.,0.47,0.),vec3(0.,0.53,0.),0.084,0.038,RED,14);
    p.b(m,0.,0.54,0.,0.10,0.06,0.055,SILVER);
    p.b(m,-0.02,0.58,0.011,0.15,0.026,0.035,BLACK);
    p.b(m,-0.016,0.608,0.015,0.125,0.019,0.034,RED);
    p.pipe(m,vec3(0.08,0.53,0.015),vec3(0.13,0.43,0.035),0.012,0.012,BLACK,7);
    p.pipe(m,vec3(0.13,0.43,0.035),vec3(0.10,0.24,0.04),0.012,0.012,BLACK,7);
    p.pipe(m,vec3(0.10,0.24,0.04),vec3(0.10,0.19,0.08),0.012,0.015,BLACK,7);
    tag(m,p,0.105,0.15,0.30,0.086,"FIRE",6);
    ring_face(m,p,0.015,0.55,0.052,0.023,0.016,0.012,0.,TAU,12,SILVER);
    p.pipe(m,vec3(0.015,0.55,0.052),vec3(0.015,0.55,0.061),0.016,0.016,PAPER,10);
}
fn rack(m:&mut Mesh,p:Pose,kind:usize){
    let w=1.74;let d=0.50;let h=2.15;
    // Four true separate angle uprights, double bent steel profiles,
    // keyhole perforations, feet, bracing and individual plywood shelves.
    for s in [-1.,1.]{for t in [-1.,1.]{
        let x=s*(w*0.5-0.028);let z=t*(d*0.5-0.026);
        p.b(m,x,h*0.5,z,0.032,h,0.058,DARK);
        p.b(m,x+s*0.018,h*0.5,z-t*0.016,0.055,h,0.027,DARK);
        p.b(m,x,0.019,z,0.080,0.038,0.077,BLACK);
        for j in 0..23{
            let y=0.12+j as f32*0.084;
            p.rect(m,x,y,z+t*0.030,0.015,0.026,BLACK);
            p.rect(m,x,y+0.011,z+t*0.031,0.023,0.009,BLACK);
        }
    }}
    for s in [-1.,1.]{
        m.beam(p.at(s*(w*0.5-0.06),0.18,-d*0.48),p.at(-s*(w*0.5-0.06),h-0.12,-d*0.48),0.035,0.026,STEEL|0x75808a);
    }
    for (j,y) in [0.14,0.74,1.35,1.95].into_iter().enumerate(){
        p.b(m,0.,y,0.,w-0.07,0.040,d-0.045,PLYWOOD|0xa88d65);
        for s in [-1.,1.]{p.b(m,0.,y-0.035,s*(d*0.5-0.027),w-0.026,0.066,0.036,if kind==0{DARK}else{BLUE});p.b(m,s*(w*0.5-0.027),y-0.034,0.,0.036,0.065,d,DARK);}
        // Riveted fasteners on each rail and original compartment markers.
        for s in [-1.,1.]{p.pipe(m,vec3(s*(w*0.5-0.065),y-0.032,d*0.5-0.008),vec3(s*(w*0.5-0.065),y-0.032,d*0.5+0.006),0.010,0.010,SILVER,6);}
        let name=if kind==0{["PARTS","FILTERS","STOCK","TOOLS"][j]}else{["OIL","SHOP","BOLTS","CARE"][j]};
        text(m,p.offset(-0.49,0.,0.),name,y-0.034,d*0.5+0.012,0.0062,PAPER);
        let base=y+0.022;
        match (kind,j) {
            (0,0)=>{carton(m,p.offset(-0.45,base,0.0).rot(0.018),0.63,0.39,0.40,10,false,"PARTS");tote(m,p.offset(0.40,base,0.),0.62,0.36,0.41,0x526b79,false,0);}
            (0,1)=>{carton(m,p.offset(-0.46,base,-0.012).rot(-0.025),0.62,0.33,0.38,11,true,"FILTER");carton(m,p.offset(0.28,base,0.02),0.40,0.26,0.35,12,false,"FILTER");carton(m,p.offset(0.29,base+0.268,0.018),0.36,0.17,0.32,13,false,"BOLTS");}
            (0,2)=>{tote(m,p.offset(-0.49,base,0.01),0.54,0.28,0.38,0x3c6378,true,1);carton(m,p.offset(0.16,base,0.0).rot(0.045),0.48,0.35,0.37,14,false,"BRAKE");bottle(m,p.offset(0.64,base,0.035),0.22,0.36,0.20,0x485d65,"OIL",0);}
            (0,_)=>{carton(m,p.offset(-0.38,base,0.0).rot(0.04),0.68,0.30,0.38,15,false,"TOOLS");carton(m,p.offset(0.43,base,0.005).rot(-0.03),0.42,0.29,0.31,16,false,"M8");}
            (1,0)=>{for i in 0..3{bottle(m,p.offset(-0.56+0.55*i as f32,base,0.015),0.37,0.44,0.31,[0x8f7b54,0x3c5965,0x63666c][i],"OIL",i);}}
            (1,1)=>{tote(m,p.offset(-0.42,base,0.),0.64,0.33,0.40,0x8e6345,false,2);carton(m,p.offset(0.40,base,0.015).rot(0.02),0.57,0.31,0.38,14,false,"SHOP");}
            (1,2)=>{for i in 0..3{tote(m,p.offset(-0.54+0.54*i as f32,base,0.015),0.46,0.22,0.38,[0x3e6c7e,0x5b6568,0x8f5147][i],i!=1,i);}}
            _=>{carton(m,p.offset(-0.47,base,-0.01),0.57,0.29,0.36,3,false,"CARE");for i in 0..4{aerosol(m,p.offset(0.02+i as f32*0.20,base,0.05),0.055,0.27,[0x526e7f,0x966143,0x6b7b68,0x8d4a3d][i]);}}
        }
    }
    for s in [-1.,1.]{p.b(m,s*0.81,h-0.02,0.,0.08,0.04,0.52,DARK);}
}
fn station(m:&mut Mesh,p:Pose,i:usize){
    // Steel square tubing, cross braces, rubber feet, pale plywood top with
    // visible laminated edges and individually different benches.
    for s in [-1.,1.]{for t in [-1.,1.]{
        p.b(m,s*1.24,0.46,t*0.365,0.065,0.92,0.065,DARK);
        p.b(m,s*1.24,0.023,t*0.365,0.09,0.046,0.09,BLACK);
    }}
    for y in [0.205,0.88]{
        for s in [-1.,1.]{p.b(m,0.,y,s*0.365,2.52,0.052,0.044,DARK);p.b(m,s*1.24,y,0.,0.044,0.052,0.74,DARK);}
    }
    for s in [-1.,1.]{m.beam(p.at(s*1.20,0.20,-0.36),p.at(-s*1.20,0.85,-0.36),0.030,0.027,STEEL|0x5f6f79);}
    p.offset(0.,0.925,0.).bevel(m,2.74,0.085,0.87,0.012,PLYWOOD|0xb19a75);
    for j in 0..7{p.b(m,0.,0.935+j as f32*0.010,0.438,2.66,0.0045,0.004,tint(PLYWOOD|0xc2a27a,if j%2==0{0.84}else{1.08}));}
    p.b(m,0.,0.235,-0.045,2.55,0.045,0.68,PLYWOOD|0x8e795c);
    pegboard(m,p.offset(0.,0.,-0.35),i);
    // Isolated utility sockets, conduit and industrial bench task strip.
    p.b(m,0.,2.45,-0.34,2.76,0.04,0.065,DARK);
    p.b(m,0.,2.415,-0.21,2.45,0.033,0.080,58<<24|0xdfedf4);
    for s in [-1.,1.]{p.b(m,s*1.14,2.43,-0.27,0.08,0.07,0.15,SILVER);}
    p.b(m,1.37,1.91,-0.35,0.045,1.11,0.045,STEEL|0x7c898f);
    p.offset(1.33,1.41,-0.30).bevel(m,0.16,0.12,0.06,0.010,PLASTIC|0xb8b8a8);
    for s in [-1.,1.]{p.rect(m,1.33+s*0.041,1.47,-0.266,0.026,0.028,BLACK);}
    match i {
        0=>{
            tool_chest(m,p.offset(0.65,0.,-0.017),1.05,0.85,0.68,0xaa3930,5);
            carton(m,p.offset(-0.60,0.27,-0.035),0.56,0.38,0.51,3,false,"PARTS");
            vise(m,p.offset(-0.93,1.01,0.24));
            box_tray(m,p.offset(-0.05,1.01,0.10),0.48,0.28);
            aerosol(m,p.offset(0.91,1.01,-0.15),0.060,0.29,0x426b70);
            bottle(m,p.offset(0.60,1.01,-0.19),0.21,0.29,0.18,0x817f72,"LUBE",1);
        }
        1=>{
            tool_chest(m,p.offset(-0.69,0.,-0.012),1.08,0.80,0.66,0x456573,5);
            tote(m,p.offset(0.62,0.265,-0.015),0.65,0.34,0.51,0x5b6a6b,true,2);
            carton(m,p.offset(0.08,0.263,-0.016),0.35,0.34,0.40,4,false,"CLIPS");
            drill(m,p.offset(-0.77,1.01,0.08).rot(0.24));
            box_tray(m,p.offset(0.04,1.01,0.15),0.48,0.28);
            // Small diagnostic meter lying on a mat.
            p.b(m,0.73,1.018,0.12,0.55,0.016,0.36,BLACK);
            m.obb(p.at(0.73,1.10,0.02),p.u*0.19,Y*0.063+p.f*0.028,p.f*0.24-Y*0.095,PLASTIC|0xc69a3f);
            p.b(m,0.73,1.145,0.07,0.12,0.009,0.08,PLASTIC|0x798674);
            for s in [-1.,1.]{p.pipe(m,vec3(0.73+s*0.065,1.071,0.16),vec3(0.73+s*0.16,1.04,0.25),0.009,0.009,PLASTIC|if s>0.{0xb33e30}else{0x25292d},7);}
        }
        2=>{
            tool_chest(m,p.offset(0.74,0.,-0.015),0.90,0.87,0.68,0x4e565b,6);
            carton(m,p.offset(-0.67,0.26,-0.04),0.57,0.41,0.49,8,true,"SERVICE");
            for k in 0..3{bottle(m,p.offset(-0.95+k as f32*0.28,1.01,-0.14),0.22,0.33,0.18,[0x7b7058,0x4f6a76,0x777874][k],"OIL",k);}
            aerosol(m,p.offset(0.08,1.01,-0.12),0.05,0.26,0xb36e46);
            // Funnel, actual open rim and tapered body.
            let q=p.offset(0.53,1.01,0.04);
            q.pipe(m,vec3(0.,0.01,0.),vec3(0.,0.13,0.),0.023,0.023,PLASTIC|0xcfae56,12);
            for k in 0..18{let a=k as f32*TAU/18.;let b=(k+1)as f32*TAU/18.;let at=|r:f32,h:f32,a:f32|q.at(r*a.cos(),h,r*a.sin());
                m.quad(at(0.024,0.10,a),at(0.024,0.10,b),at(0.12,0.24,b),at(0.12,0.24,a),PLASTIC|0xc59c45);
                m.quad(at(0.020,0.104,a),at(0.116,0.238,a),at(0.116,0.238,b),at(0.020,0.104,b),PLASTIC|0x9f823c);}
            // Folded shop rag with layers and corner creases.
            for k in 0..4 {p.b(m,0.90,1.018+k as f32*0.015,0.13,0.29-0.012*k as f32,0.014,0.22,PLASTIC|0x6b9298);}
        }
        _=>{
            tool_chest(m,p.offset(-0.69,0.,-0.02),1.04,0.82,0.69,0x9f3830,5);
            floor_jack(m,p.offset(0.66,0.025,0.01).rot(TAU*0.25));
            // Brake rotor on a small rubber mat. Annular disc and radial vents.
            let q=p.offset(-0.63,1.018,0.05);
            q.b(m,0.,0.006,0.,0.48,0.012,0.40,BLACK);
            for k in 0..24{let a=k as f32*TAU/24.;let b=(k+1)as f32*TAU/24.;let at=|r:f32,y:f32,a:f32|q.at(r*a.cos(),y,r*a.sin());
                m.quad(at(0.17,0.030,a),at(0.17,0.030,b),at(0.078,0.030,b),at(0.078,0.030,a),SILVER);
                m.quad(at(0.17,0.016,a),at(0.17,0.016,b),at(0.17,0.030,b),at(0.17,0.030,a),STEEL|0x787e83);}
            q.pipe(m,vec3(0.,0.016,0.),vec3(0.,0.057,0.),0.078,0.078,STEEL|0x727d81,18);
            q.pipe(m,vec3(0.,0.058,0.),vec3(0.,0.061,0.),0.035,0.035,BLACK,12);
            box_tray(m,p.offset(0.15,1.01,0.14),0.50,0.29);
            vise(m,p.offset(0.94,1.01,0.20));
        }
    }
}
pub(super) fn build(m:&mut Mesh,w:&mut World){
    for (i,z) in garage::BAY_Z.into_iter().enumerate(){
        station(m,Pose::new(garage::BACK+0.68,0.,z,Vec3::X),i);
        w.barrier(vec2(garage::BACK+1.13,z-1.38),vec2(garage::BACK+1.13,z+1.38),0.06,Material::Post);
    }
    let z0=garage::CENTER.y-garage::HALF_WIDTH;let z1=garage::CENTER.y+garage::HALF_WIDTH;
    for (i,z) in [(0,z0+0.46),(1,z1-0.46)] {
        let sign=if i==0{1.}else{-1.};
        rack(m,Pose::new(533.16,0.,z,Vec3::Z*sign),i);
        w.barrier(vec2(532.29,z),vec2(534.03,z),0.27,Material::Post);
        let p=Pose::new(543.65,1.26,z-0.13*sign,Vec3::Z*sign);
        p.bevel(m,0.21,0.36,0.16,0.016,COAT|0x456b70);
        p.rect(m,0.,0.27,0.083,0.14,0.072,PAPER);
        p.b(m,0.,0.13,0.099,0.092,0.082,0.025,RED);
        p.b(m,0.,1.34,-0.048,0.04,2.25,0.039,SILVER);
    }
    for k in 0..4 {tire(m,Pose::new(garage::BACK+0.99,0.02+k as f32*0.244,z0+0.73,Vec3::X).rot(k as f32*0.13),0.338,0.238,k);}
    w.post(vec2(garage::BACK+0.99,z0+0.73),0.37,Material::Post);
    compressor(m,Pose::new(garage::BACK+0.87,0.,z1-0.68,Vec3::X));
    w.post(vec2(garage::BACK+0.87,z1-0.68),0.44,Material::Post);
    for z in [200.6,209.4]{
        let p=Pose::new(garage::BACK+0.34,0.75,z,Vec3::X);
        extinguisher(m,p);
        let q=p.offset(-0.03,1.36,-0.11);
        q.bevel(m,0.48,0.35,0.15,0.015,COAT|0xe1e3db);
        q.rect(m,0.,0.18,0.077,0.22,0.058,LABEL|0xa53128);
        q.rect(m,0.,0.18,0.078,0.058,0.22,LABEL|0xa53128);
        q.b(m,0.19,0.11,0.088,0.028,0.05,0.024,SILVER);
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn workshop_geometry_is_finite_and_has_distinct_physical_materials(){
        let mut w=World::new();let mut m=Mesh::default();build(&mut m,&mut w);
        let mut counts=[0usize;256];
        for v in &m.0{assert!(v.p.iter().all(|p|p.is_finite()));counts[v.c[3]as usize]+=1;assert!(v.p[0]>=garage::BACK-0.03&&v.p[0]<=garage::FRONT+0.01);assert!(v.p[1]>=garage::floor()-0.01&&v.p[1]<garage::floor()+4.2);}
        for id in 61..=68{assert!(counts[id]>60,"missing equipment material {id}");}
        eprintln!("workshop vertices {}, per-material {:?}",m.0.len(),&counts[61..69]);assert!(m.0.len()<400_000);
    }
    #[test]
    fn spare_tire_has_real_empty_hub_and_closed_rounded_profile(){
        let p=Pose::new(0.,0.,0.,Vec3::Z);let mut m=Mesh::default();tire(&mut m,p,0.34,0.24,0);
        for v in &m.0 {let r=glam::Vec2::new(v.p[0],v.p[2]).length();assert!(r>0.18&&r<0.343);}
    }
}
