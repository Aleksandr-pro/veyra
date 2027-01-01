//! Experimental linear park in the existing interchange parcels only.
//! Same authored geometry drives bicycle trajectories and collision proxies.
use super::*;
use crate::visibility::Frustum;
use glam::Mat4;
const BASE:f32=6.0;
const BIKE_Z:f32=49.2;
const BIKE_R:f32=2.8;
const BIKE_W:f32=1.22;
const STONE:u32=(209<<24)|0xb7b7af;
const EDGE:u32=(209<<24)|0xd9d5ca;
const PAVE:u32=(215<<24)|0xaea99b;
const BIKE:u32=(128<<24)|0x447c72;
const INK:u32=(128<<24)|0xe2eae0;
const GRASS:u32=(126<<24)|0x6a824c;
const WOOD:u32=(210<<24)|0xac8865;
const METAL:u32=(212<<24)|0x445057;
const CHROME:u32=(212<<24)|0xb9c8ce;
const BRONZE:u32=(212<<24)|0xc7a77b;
const AQUA:u32=(213<<24)|0x65d9e4;
const LIGHT:u32=(213<<24)|0xffe8c6;
const WATER:u32=(216<<24)|0x426f78;
const JET:u32=(217<<24)|0xb3c5c9;
const DARK:u32=(212<<24)|0x283b42;
const WASH_FLOOR:u32=(218<<24)|0x777e80;
const WASH_APRON:u32=(112<<24)|0x83898b;
const SIDES:[f32;2]=[-1.,1.];
pub const BIKE_FRAMES:usize=8;
pub const BIKE_STYLES:usize=2;
pub const BIKE_GEOMETRIES:usize=BIKE_FRAMES*BIKE_STYLES*2;

#[derive(Clone,Copy,Debug)]
struct Park {x:f32,z:f32,half:f32,side:f32,i:i32}
impl Park{
    fn p(self,x:f32,y:f32,z:f32)->Vec3{vec3(self.x+x,BASE+y,self.z+self.side*z)}
    fn centre(self)->Vec2{self.p(0.,0.,BIKE_Z).xz()}
    fn route(self,d:f32)->(Vec3,Vec3){
        // Analytic arclength on a stadium loop. Tangent continuous at turns.
        let h=self.half;let r=BIKE_R;let straight=2.*h;let arc=std::f32::consts::PI*r;
        let d=d.rem_euclid(2.*(straight+arc));
        let (x,z,dx,dz)=if d<straight{(-h+d,-r,1.,0.)}
        else if d<straight+arc{let a=(d-straight)/r; (h+r*a.sin(),-r*a.cos(),a.cos(),a.sin())}
        else if d<2.*straight+arc{(h-(d-straight-arc),r,-1.,0.)}
        else{let a=(d-2.*straight-arc)/r;(-h-r*a.sin(),r*a.cos(),-a.cos(),-a.sin())};
        (self.p(x,0.085,BIKE_Z+z),vec3(dx,0.,dz*self.side))
    }
    fn period(self)->f32{4.*self.half+TAU*BIKE_R}
}
fn parks(s:&Site)->impl Iterator<Item=Park>{
    let active=s.district==District::Interchange&&(-6..=5).contains(&s.i);
    let left=width(s.i);let right=width(s.i+1);
    let half=(72.-left.max(right)-10.).min(53.);
    let x=s.center.x;let z=s.center.y;let i=s.i;
    SIDES.into_iter().filter(move |_|active).map(move|side|Park{x,z,half,side,i})
}
fn surface(m:&mut Mesh,a:Vec3,b:Vec3,c:Vec3,d:Vec3,col:u32){
    if (b-a).cross(d-a).y>0.{m.quad(a,b,c,d,col)}else{m.quad(a,d,c,b,col)}
}
fn patch(m:&mut Mesh,p:Vec3,w:f32,d:f32,col:u32){
    surface(m,p-X*w*0.5-Z*d*0.5,p+X*w*0.5-Z*d*0.5,p+X*w*0.5+Z*d*0.5,p-X*w*0.5+Z*d*0.5,col);
}
fn strip(m:&mut Mesh,a:Vec3,b:Vec3,w:f32,col:u32){
    let side=Y.cross(b-a).normalize_or_zero()*w*0.5;
    surface(m,a-side,a+side,b+side,b-side,col);
}
fn disc(m:&mut Mesh,c:Vec3,r:f32,col:u32,n:usize){
    for i in 0..n{let q=|k|{let a=TAU*k as f32/n as f32;c+vec3(a.cos()*r,0.,a.sin()*r)};
        m.tri(c,q(i+1),q(i),col);}
}
fn annulus(m:&mut Mesh,c:Vec3,r:f32,inner:f32,col:u32,n:usize){
    for i in 0..n{let q=|k,rr|{let a=TAU*k as f32/n as f32;c+vec3(a.cos()*rr,0.,a.sin()*rr)};
        surface(m,q(i,r),q(i+1,r),q(i+1,inner),q(i,inner),col);}
}
// Rounded solid with a clean top fan and smooth cylindrical corners.
fn round_slab(m:&mut Mesh,c:Vec3,w:f32,d:f32,h:f32,r:f32,n:usize,col:u32){
    let top=Y*h*0.5;
    // Each corner arc includes the endpoint before the adjoining tangent line.
    let count=4*(n+1);
    let v=|k:usize|{let k=k%count;let corner=k/(n+1);let j=k%(n+1);let a=(corner as f32+j as f32/n as f32)*TAU/4.;
        let (sx,sz)=[(1.,1.),(-1.,1.),(-1.,-1.),(1.,-1.)][corner];let n=vec3(a.cos(),0.,a.sin());(c+vec3(sx*(w*0.5-r),0.,sz*(d*0.5-r))+n*r,n)};
    for i in 0..count{let(a,na)=v(i);let(b,nb)=v(i+1);m.tri(c+top,b+top,a+top,col);if h>0.075{m.tri(c-top,a-top,b-top,col);}m.smooth([a-top,a+top,b+top,b-top],[na,na,nb,nb],col);}
}
fn bench(m:&mut Mesh,c:Vec3,lod:u8){
    for x in [-0.84,0.84]{m.pipe(c+X*x,c+X*x+Y*0.47,0.06,0.052,METAL,8);}
    round_slab(m,c+Y*0.49,2.12,0.53,0.09,0.15,if lod==2{5}else{2},WOOD);
    round_slab(m,c+Y*0.81-Z*0.22,2.08,0.12,0.30,0.05,3,WOOD);
    if lod==2{for z in [-0.12,0.04,0.18]{patch(m,c+Y*0.537+Z*z,1.8,0.015,METAL);}}
}
fn lamp(m:&mut Mesh,p:Vec3,lod:u8){
    m.pipe(p,p+Y*3.65,0.09,0.045,METAL,if lod==2{10}else{6});
    m.pipe(p+Y*3.50,p+Y*3.68+Z*0.48,0.044,0.04,METAL,7);
    round_slab(m,p+Y*3.73+Z*0.58,0.24,0.66,0.11,0.11,4,METAL);
    round_slab(m,p+Y*3.663+Z*0.58,0.18,0.56,0.018,0.075,4,LIGHT);
}
fn track(m:&mut Mesh,p:Park,lod:u8){
    let h=p.half;let r=BIKE_R;
    // Both the straight and curved asphalt portions share the exact route.
    for side in SIDES{
        let offset=BIKE_Z+side*r;
        patch(m,p.p(0.,0.067,offset),2.*h,BIKE_W*2.,BIKE);
        for j in [-1.,1.]{patch(m,p.p(0.,0.074,offset+j*(BIKE_W-0.075)),2.*h,0.055,INK);}
        if lod>0{for k in [-2.,-1.,0.,1.,2.]{
            let c=p.p(k*h/3.,0.079,offset);let f=X*side;
            strip(m,c-f*0.70,c+f*0.70,0.12,INK);
            strip(m,c+f*0.70,c+f*0.31+Z*0.34,0.12,INK);
            strip(m,c+f*0.70,c+f*0.31-Z*0.34,0.12,INK);
        }}
    }
    let n=if lod==2{24}else{12};
    for sign in SIDES {
        let c=p.p(h*sign,0.067,BIKE_Z);
        let at=|i:usize,rr:f32,y:f32|{let a=-TAU/4.+std::f32::consts::PI*i as f32/n as f32;c+vec3(rr*a.cos()*sign,y,rr*a.sin()*p.side)};
        for i in 0..n {
            surface(m,at(i,r+BIKE_W,0.),at(i+1,r+BIKE_W,0.),at(i+1,r-BIKE_W,0.),at(i,r-BIKE_W,0.),BIKE);
            for radius in [r-BIKE_W+0.06,r+BIKE_W-0.06]{
                surface(m,at(i,radius+0.028,0.007),at(i+1,radius+0.028,0.007),at(i+1,radius-0.028,0.007),at(i,radius-0.028,0.007),INK);
            }
        }
    }
}
fn wash(p:Park)->bool{matches!((p.i,p.side as i32),(-5,-1)|(3,1)|(5,-1))}
fn monument(p:Park)->bool{p.i==0&&p.side<0.}
fn fountain(p:Park)->bool{p.i==-1&&p.side>0.}
fn interior_green(p:Park)->bool{matches!(p.i,-6|-5|-4|3|4|5)&&!wash(p)}
fn greens(p:Park)->impl Iterator<Item=Vec3>{
    (-3i32..=3).filter(move|i|!((wash(p)||monument(p)||fountain(p))&&i.abs()<=1))
       .map(move|i|p.p(i as f32*13.0,0.081,42.6))
}
fn monument_mesh(m:&mut Mesh,c:Vec3,lod:u8){
    disc(m,c+Y*0.02,11.4,PAVE,if lod==2{64}else{24});
    annulus(m,c+Y*0.035,10.7,10.28,BRONZE,if lod==2{64}else{24});
    m.pipe(c,c+Y*0.32,3.25,3.25,STONE,32);
    m.pipe(c+Y*0.32,c+Y*0.66,3.16,2.85,EDGE,32);
    m.pipe(c+Y*0.66,c+Y*1.16,2.52,2.38,DARK,32);
    // Original emblem: two sculpted, flaring stainless sails echo a V.
    let steps=if lod==2{48}else{20};let radial=if lod==2{12}else{8};
    for dir in SIDES{
        let point=|t:f32,a:f32|{
            let y=1.15+9.8*t;let x=dir*(0.57+3.9*t*t);
            let z=dir*(0.48+(t*std::f32::consts::PI).sin()*1.55);
            let w=0.50+0.78*(t*std::f32::consts::PI).sin();
            let thick=(0.23+0.19*(t*std::f32::consts::PI).sin())*(1.-0.79*t.powi(4));
            let twist=dir*(t*1.4-0.4);let u=vec3(twist.cos(),0.,twist.sin());let v=Y.cross(u);
            let taper=(1.-0.70*t.powi(4)).max(0.15);
            c+vec3(x,y,z)+u*a.cos()*w*taper+v*a.sin()*thick
        };
        let normal=|t:f32,a:f32|{
            let d=point((t+0.001).min(1.),a)-point((t-0.001).max(0.),a);
            let q=point(t,a+0.001)-point(t,a-0.001);
            q.cross(d).normalize_or_zero()
        };
        for i in 0..steps{for j in 0..radial{
            let t=i as f32/steps as f32;let u=(i+1)as f32/steps as f32;
            let a=TAU*j as f32/radial as f32;let b=TAU*(j+1)as f32/radial as f32;
            m.smooth([point(t,a),point(t,b),point(u,b),point(u,a)],[normal(t,a),normal(t,b),normal(u,b),normal(u,a)],if dir<0.{CHROME}else{BRONZE});
        }}
    }
    if lod>0{for i in 0..8{let a=i as f32*TAU/8.;let p=c+vec3(a.cos()*3.6,0.035,a.sin()*3.6);disc(m,p,0.24,AQUA,12);}}
}
fn fountain_mesh(m:&mut Mesh,c:Vec3,lod:u8){
    let n=if lod==2{64}else if lod==1{32}else{16};
    disc(m,c+Y*0.016,12.5,PAVE,n);
    m.pipe(c+Y*0.04,c+Y*0.24,8.85,8.85,STONE,n as u32);
    // Open annular rim; no hidden cap fills the pool.
    for i in 0..n{
        let a=TAU*i as f32/n as f32;let b=TAU*(i+1)as f32/n as f32;
        let q=|a:f32,r:f32,h:f32|c+vec3(r*a.cos(),h,r*a.sin());
        for (r0,y0,r1,y1,col) in [(8.85,0.24,8.83,0.61,STONE),(8.83,0.61,8.65,0.78,EDGE),(8.65,0.78,8.26,0.78,EDGE),(8.26,0.78,8.1,0.58,EDGE),(8.1,0.58,8.1,0.24,STONE)]{
            m.quad(q(a,r0,y0),q(a,r1,y1),q(b,r1,y1),q(b,r0,y0),col);
        }
    }
    disc(m,c+Y*0.45,8.09,WATER,n);
    m.pipe(c+Y*0.23,c+Y*0.79,0.94,0.78,DARK,24);
    m.pipe(c+Y*0.79,c+Y*3.65,0.12,0.07,JET,if lod==2{12}else{6});
    // Curved ballistic trajectories with proportional nozzle size; low LOD
    // retains only the central jet. Flow is animated per fragment.
    if lod>0{let jets=if lod==2{12}else{6};let segments=if lod==2{12}else{6};
        for i in 0..jets{
            let a=TAU*i as f32/jets as f32;let radial=vec3(a.cos(),0.,a.sin());
            let at=|t:f32|c+radial*(0.75+5.8*t)+Y*(0.65+3.7*4.*t*(1.-t)-0.19*t);
            // Continuous open swept tube: eliminates the invisible repeated
            // endcaps and gives the whole water arc smooth shared normals.
            let ring=|t:f32,k:usize|{
                let a=k as f32*TAU/6.;
                let tangent=(radial*5.8+Y*(14.8*(1.-2.*t)-0.19)).normalize();
                let side=radial.cross(Y).normalize();let vertical=tangent.cross(side).normalize();
                let normal=side*a.cos()+vertical*a.sin();
                (at(t)+normal*(0.036-0.004*t),normal)
            };
            for j in 0..segments{let t=j as f32/segments as f32;let u=(j+1)as f32/segments as f32;
                for k in 0..6{let q=[ring(t,k),ring(t,k+1),ring(u,k+1),ring(u,k)];m.smooth(q.map(|a|a.0),q.map(|a|a.1),JET);}
            }
            disc(m,c+radial*6.55+Y*0.458,0.18,JET,10);
        }
    }
    if lod==2{for i in 0..12{let a=TAU*i as f32/12.;disc(m,c+vec3(7.9*a.cos(),0.794,7.9*a.sin()),0.12,AQUA,8);}}
}
fn wash_center(p:Park)->Vec3{p.p(0.,0.06,25.)}
fn text_face(m:&mut Mesh,c:Vec3,u:Vec3,word:&str,size:f32,col:u32){
    let left=-(word.chars().count() as f32*6.-1.)*size*0.5;
    for(i,ch) in word.chars().enumerate(){let rows=match ch{'V'=>[17,17,17,17,10,10,4],'Y'=>[17,17,10,4,4,4,4],_=>warehouse::glyph(ch)};for(row,bits) in rows.into_iter().enumerate(){
        let mut x=0;
        while x<5{if bits&(1<<(4-x))==0{x+=1;continue;}
            let a=x;while x<5&&bits&(1<<(4-x))!=0{x+=1;}
            let q=c+u*(left+(i as f32*6.+(a+x)as f32*0.5)*size)+Y*((3.-row as f32)*size);
            let r=u*((x-a)as f32*size*0.5);let h=Y*size*0.46;
            m.quad(q-r-h,q+r-h,q+r+h,q-r+h,col);
        }
    }}
}
fn wash_mesh(m:&mut Mesh,p:Park,lod:u8){
    let c=wash_center(p);let n=if lod==2{8}else{3};
    // Nonoverlapping apron tiles share the wet bay's exact edges.
    patch(m,c,20.,15.95,WASH_FLOOR);
    for side in SIDES{
        patch(m,c+X*side*16.25,12.5,23.,WASH_APRON);
        patch(m,c+Z*side*9.7375,20.,3.525,WASH_APRON);
    }
    // Three individually accessible drive-through bays, rounded cantilever roof.
    round_slab(m,c+Y*4.60,19.8,16.5,0.50,1.45,n,DARK);
    round_slab(m,c+Y*4.91,19.5,16.15,0.12,1.35,n,CHROME);
    for z in [-8.,-2.67,2.67,8.]{
        for x in [-8.9,8.9]{m.pipe(c+vec3(x,0.,z),c+vec3(x,4.35,z),0.16,0.14,CHROME,if lod==2{12}else{6});
            m.pipe(c+vec3(x,0.,z),c+vec3(x,0.68,z),0.28,0.28,BRONZE,10);}
        if z.abs()<7. {
            m.block(c+vec3(0.,1.42,z),vec3(12.8,2.76,0.14),(136<<24)|0x9eb9ba);
            m.block(c+vec3(0.,0.30,z),vec3(13.,0.54,0.22),STONE);
        }
    }
    for z in [-5.33,0.,5.33]{
        patch(m,c+vec3(0.,0.014,z),19.2,0.18,(113<<24)|0x222b30);
        for x in [-9.9,9.9]{patch(m,c+vec3(x,0.018,z),0.15,4.5,INK);}
        for sign in SIDES{
            let q=c+vec3(sign*15.5,0.019,z);
            strip(m,q-X*1.4,q+X*1.4,0.13,INK);
            strip(m,q+X*1.4,q+X*0.8+Z*0.44,0.13,INK);
            strip(m,q+X*1.4,q+X*0.8-Z*0.44,0.13,INK);
        }
        if lod>0{
            m.pipe(c+vec3(0.,4.21,z),c+vec3(-5.,4.21,z),0.042,0.042,CHROME,8);
            m.pipe(c+vec3(-5.,4.21,z),c+vec3(-5.,1.45,z),0.037,0.032,DARK,8);
            m.block(c+vec3(-4.85,1.50,z),vec3(0.31,0.18,0.09),AQUA);
            round_slab(m,c+vec3(0.,4.30,z),12.3,0.21,0.055,0.095,4,LIGHT);
        }
    }
    // Control booth set out of the through-lanes; reflective glazing.
    round_slab(m,c+Z*10.5+Y*1.27,5.8,2.8,2.54,0.30,n,METAL);
    m.block(c+Z*9.08+Y*1.63,vec3(5.1,1.16,0.04),(136<<24)|0x89a9b5);
    round_slab(m,c+Z*10.5+Y*2.62,6.05,3.05,0.16,0.35,n,CHROME);
    if lod>0{
        for d in SIDES {
            let q=c+X*d*9.91+Y*4.62;
            text_face(m,q,-Z*d,"VEYRA WASH",0.053,LIGHT);
        }
        for x in [-7.5,7.5]{m.block(c+vec3(x,4.6,8.29),vec3(2.4,0.10,0.05),AQUA);}
        // Recessed pay terminals, hoses and vacuum station in booth-side apron.
        for x in [-4.0,4.0]{
            let q=c+vec3(x,0.,10.1);
            round_slab(m,q+Y*0.68,0.83,0.68,1.36,0.12,5,METAL);
            m.block(q-Z*0.354+Y*1.06,vec3(0.48,0.34,0.025),AQUA);
            m.pipe(q+Y*1.14+X*0.45,q+Y*0.19+X*0.45,0.037,0.037,DARK,7);
        }
        // Individual drains on the wet slab, not coplanar z-fighting.
        if lod==2{for z in [-5.33,0.,5.33]{for x in -12..=12{patch(m,c+vec3(x as f32*0.63,0.022,z),0.10,0.22,CHROME);}}}
    }
}
pub(super) fn build(s:&Site,lod:u8,m:&mut Mesh){
    for p in parks(s){
        // Outer strip lies past every ramp edge. Low curb leaves street
        // crossings and the existing highway untouched.
        let c=p.p(0.,0.025,49.2);
        patch(m,c,2.*p.half+12.,15.8,GRASS);
        // Continuous pedestrian strip runs to the block shoulders, while
        // the cyclist loop is separated and does not cross motor traffic.
        let left=72.-width(p.i)-0.35;let right=72.-width(p.i+1)-0.35;
        patch(m,p.p((right-left)*0.5,0.052,55.5),left+right,1.95,PAVE);
        track(m,p,lod);
        if interior_green(p){
            for x in [-30.,30.]{
                let q=p.p(x,0.035,25.);
                round_slab(m,q,39.,24.,0.035,6.0,if lod==2{12}else{5},PAVE);
                round_slab(m,q+Y*0.022,37.2,22.2,0.025,5.5,if lod==2{12}else{5},GRASS);
                if lod>0{
                    greenery::tree(m,q+Y*0.045,8.1,(p.i as f32*0.71+x).rem_euclid(TAU),false,lod==2);
                    for angle in [0.0f32,2.1,4.2]{greenery::shrub(m,q+vec3(angle.cos()*5.,0.06,angle.sin()*5.),1.12,angle,lod==2);}
                    bench(m,q+X*4.5+Z*4.,lod);
                }
            }
        }
        for (k,q) in greens(p).enumerate(){
            if lod==0&&k%2!=0{continue;}
            greenery::tree(m,q,6.0+(p.i as f32+k as f32).sin().abs()*2.2,(k as f32*1.247+p.i as f32).rem_euclid(TAU),false,lod==2);
            if lod==2{greenery::shrub(m,q+X*2.5,0.82,k as f32*0.7,true);greenery::shrub(m,q-X*2.5,0.76,k as f32*1.1,true);}
        }
        if lod>0{
            for x in [-26.,26.]{
                // Seating faces the loop, outside bicycle sweep.
                bench(m,p.p(x,0.081,56.7),lod);
                lamp(m,p.p(x,0.081,40.8),lod);
            }
        }
        if wash(p){wash_mesh(m,p,lod);}
        if monument(p)||fountain(p){
            // Landscape wings visually frame the centrepiece rather than
            // leaving it in a vast asphalt void. Sculpted rounded beds,
            // access from the open central apron and the pedestrian strip.
            for x in [-36.,36.]{
                let q=p.p(x,0.036,25.);
                round_slab(m,q,25.,25.,0.032,5.7,if lod==2{12}else{5},PAVE);
                round_slab(m,q+Y*0.023,23.,23.,0.025,5.0,if lod==2{12}else{5},GRASS);
                if lod>0{
                    greenery::tree(m,q+Y*0.04,8.0,(p.i as f32*0.94+x).rem_euclid(TAU),false,lod==2);
                    for a in [0.0f32,2.2,4.4]{let plant=q+vec3(a.cos()*6.7,0.05,a.sin()*6.7);
                        greenery::shrub(m,plant,1.4,a,lod==2);
                    }
                    bench(m,q+Z*7.,lod);
                    lamp(m,q-X*6.+Z*7.,lod);
                    if lod==2{for j in 0..6{
                        let a=j as f32*TAU/6.;
                        m.oval(q+Y*0.24+vec3(a.cos()*6.8,0.,a.sin()*6.8),vec3(0.30,0.21,0.35),[0xc7968a,0xe0c99b,0xb88b9c][j%3],6);
                    }}
                }
            }
            // Paved radial approach, outside the pool/monument footprint;
            // no coplanar overlap with the circular plaza or cycling path.
            let x=if monument(p){-7.}else{7.};
            patch(m,p.p(x,0.045,39.3),3.2,3.2,PAVE);
        }
        if monument(p){monument_mesh(m,p.p(-7.,0.046,25.),lod);}
        if fountain(p){fountain_mesh(m,p.p(7.,0.046,25.),lod);}
    }
}
pub(super) fn solids(w:&mut World){
    for i in -6..=5{for p in parks(&site(i,-2)){
        for q in greens(p){w.post(q.xz(),0.28,Material::Post);}
        if interior_green(p){for x in [-30.,30.]{let q=p.p(x,0.035,25.);w.post(q.xz(),0.32,Material::Post);w.walls((q+X*4.5+Z*4.).xz(),Vec2::X*1.06,Vec2::Y*0.3);}}
        for x in [-26.,26.]{
            let b=p.p(x,0.081,56.7);w.walls(b.xz(),Vec2::X*1.06,Vec2::Y*0.30);
            let l=p.p(x,0.081,40.8);w.post(l.xz(),0.10,Material::Post);w.lamps.push(l+Y*3.66+Z*0.58);
        }
        if wash(p){
            let c=wash_center(p);
            for z in [-8.,-2.67,2.67,8.] {
                for x in [-8.9,8.9]{w.post((c+vec3(x,0.,z)).xz(),0.28,Material::Post);}
                if z.abs()<7.{w.walls((c+Z*z).xz(),Vec2::X*6.5,Vec2::Y*0.11);}
            }
            w.walls((c+Z*10.5).xz(),Vec2::X*2.9,Vec2::Y*1.4);
            for x in [-4.,4.]{w.walls((c+vec3(x,0.,10.1)).xz(),Vec2::X*0.43,Vec2::Y*0.35);}
            for z in [-5.33,0.,5.33]{w.lamps.push(c+vec3(0.,4.30,z));}
        }
        if monument(p)||fountain(p){
            for x in [-36.,36.]{
                let q=p.p(x,0.036,25.);w.post(q.xz(),0.32,Material::Post);
                w.walls((q+Z*7.).xz(),Vec2::X*1.06,Vec2::Y*0.3);
                let l=q-X*6.+Z*7.;w.post(l.xz(),0.1,Material::Post);w.lamps.push(l+Y*3.66+Z*0.58);
            }
            let c=p.p(if monument(p){-7.}else{7.},0.,25.);
            // Circular collision with short links, not a square invisible wall.
            let r=if monument(p){3.25}else{8.85};
            for j in 0..32{let q=|k|{let a=TAU*k as f32/32.;c.xz()+vec2(a.cos(),a.sin())*r};
                w.barrier(q(j),q(j+1),0.06,Material::Masonry);}
            w.reserve(c.xz(),r);
        }
    }}
}

// Walkers use the real pavement strips, separate from the cycling asphalt.
pub(crate) fn pedestrian_walkway(pos:Vec2)->bool{
    if (pos.y+2496.).abs()<54.55||(pos.y+2496.).abs()>56.45{return false;}
    let i=((pos.x-ORIGIN.x)/BLOCK.x).floor()as i32;
    if !(-6..=5).contains(&i){return false;}
    let s=site(i,-2);let x=pos.x-s.center.x;
    x>=-72.+width(i)+0.35&&x<=72.-width(i+1)-0.35
}
pub(crate) fn walking_routes()->Vec<(Vec2,Vec2,u32)>{
    let mut out=vec![];
    for i in -6..=5{for p in parks(&site(i,-2)){
        for (j,(a,b)) in [(-p.half+2.,-4.),(4.,p.half-2.)].into_iter().enumerate(){
            let aa=p.p(a,0.,55.5).xz();let bb=p.p(b,0.,55.5).xz();
            out.push((aa,bb,site(i,-2).seed.wrapping_add(j as u32*2371+(p.side>0.)as u32*4177)));
        }
    }}
    out
}

#[derive(Clone,Copy,Debug)]
pub(crate) struct Rider{pub pos:Vec3,pub yaw:f32,pub frame:usize,pub dist:f32}
impl Rider{pub fn matrix(self)->Mat4{Mat4::from_translation(self.pos)*Mat4::from_rotation_y(-self.yaw)}}
pub(crate) fn riders(eye:Vec3,frustum:&Frustum,clock:f32)->Vec<Rider>{
    if (eye.z+2496.).abs()>130. {return vec![];}
    let mut out=Vec::with_capacity(8);
    // Only adjacent blocks, no full-city scan. Deterministic distance and LOD caps.
    let center=((eye.x-ORIGIN.x)/BLOCK.x).floor()as i32;
    for i in (center-1).max(-6)..=(center+1).min(5){
        for p in parks(&site(i,-2)){
            if p.centre().distance(eye.xz())>p.half+88.{continue;}
            for n in 0..2{
                let speed=3.1+0.25*((p.i+n as i32).rem_euclid(4))as f32;
                let d=clock*speed+(p.i as f32*19.1+p.side*9.1)+p.period()*0.5*n as f32;
                let (pos,dir)=p.route(d);let dist=pos.distance(eye);
                if dist>82.||!frustum.sphere(pos+Y*0.95,1.4){continue;}
                let lod=usize::from(dist>34.);
                let style=(p.i+n as i32).rem_euclid(BIKE_STYLES as i32)as usize;
                let pose=((d/1.5).rem_euclid(1.)*BIKE_FRAMES as f32).floor()as usize;
                out.push(Rider{pos,yaw:heading(dir.xz()),frame:(lod*BIKE_STYLES+style)*BIKE_FRAMES+pose,dist});
            }
        }
    }
    out.sort_unstable_by(|a,b|a.dist.total_cmp(&b.dist));out.truncate(5);out
}
// Original lightweight bike + articulated rider, atlas/material budget shared
// with the existing actor system. Two colours, eight pedalling poses, two LODs.
fn torus(m:&mut Mesh,c:Vec3,r:f32,t:f32,n:usize,k:usize,col:u32){
    let f=|i:usize,j:usize|{
        let(a,b)=(TAU*i as f32/n as f32,TAU*j as f32/k as f32);
        let radial=vec3(0.,a.cos(),a.sin());let normal=radial*b.cos()+X*b.sin();
        (c+radial*r+normal*t,normal)
    };
    for i in 0..n{for j in 0..k{let a=[f(i,j),f(i+1,j),f(i+1,j+1),f(i,j+1)];
        m.smooth(a.map(|x|x.0),a.map(|x|x.1),col);}}
}
pub(crate) fn bicycle_meshes()->Vec<Mesh>{
    let mut ret=Vec::with_capacity(BIKE_GEOMETRIES);
    for lod in 0..2{for style in 0..BIKE_STYLES{for frame in 0..BIKE_FRAMES{
        let mut m=Mesh::default();
        let ring=if lod==0{24}else{12};let tube=if lod==0{6}else{4};
        let spokes=if lod==0{8}else{4};
        let color=if style==0{0x396c80}else{0x933c35};let shirt=if style==0{0xcab492}else{0x38536e};
        let skin=0xad826d;let pants=0x354352;let dark=0x20272a;let steel=CHROME&0xffffff;
        let rear=vec3(0.,0.34,0.58);let front=vec3(0.,0.34,-0.58);
        let crank=vec3(0.,0.39,0.10);let seat=vec3(0.,0.86,0.23);let stem=vec3(0.,0.84,-0.52);
        let phase=frame as f32*TAU/BIKE_FRAMES as f32;
        for wheel in [rear,front]{
            torus(&mut m,wheel,0.317,0.023,ring,tube,0x202326);
            torus(&mut m,wheel,0.290,0.012,ring,4,steel);
            m.pipe(wheel-X*0.055,wheel+X*0.055,0.025,0.025,steel,6);
            for i in 0..spokes{let a=TAU*i as f32/spokes as f32+phase;m.pipe(wheel,wheel+vec3(0.,0.286*a.cos(),0.286*a.sin()),0.0035,0.0035,steel,3);}
        }
        for (a,b) in [(rear,crank),(crank,seat),(seat,stem),(stem,crank),(rear,seat),(stem,front)]{
            m.pipe(a,b,0.021,0.020,color,if lod==0{8}else{5});
        }
        m.oval(seat+Y*0.017,vec3(0.091,0.032,0.155),dark,10);
        m.pipe(stem-X*0.24+Y*0.06,stem+X*0.24+Y*0.06,0.013,0.013,steel,7);
        let hip=seat+Y*0.12;let shoulder=vec3(0.,1.31,-0.10);let head=vec3(0.,1.50,-0.19);
        m.oval(hip.lerp(shoulder,0.52),vec3(0.155,0.25,0.16),shirt,if lod==0{12}else{8});
        m.oval(hip,vec3(0.14,0.10,0.11),pants,8);
        m.oval(head,vec3(0.092,0.118,0.091),skin,if lod==0{12}else{8});
        m.oval(head+Y*0.067,vec3(0.101,0.071,0.108),if style==0{0x3a535f}else{0xc8c0b0},10);
        for side in SIDES{
            let a=phase+if side<0.{std::f32::consts::PI}else{0.};
            let foot=crank+vec3(side*0.115,0.17*a.cos(),0.17*a.sin());
            let h=hip+X*side*0.096;
            let knee=(h+foot)*0.5+vec3(0.,0.06,-0.16);
            m.pipe(h,knee,0.065,0.048,pants,8);
            m.pipe(knee,foot+Y*0.035,0.045,0.032,pants,7);
            m.oval(foot+Z*0.02,vec3(0.055,0.040,0.106),dark,8);
            m.pipe(crank,foot,0.012,0.012,steel,6);
            m.block(foot-Y*0.035,vec3(0.12,0.022,0.085),dark);
            let sh=shoulder+X*side*0.145;
            let hand=stem+X*side*0.21+Y*0.06;
            let elbow=sh.lerp(hand,0.52)+vec3(side*0.04,-0.055,0.10);
            m.pipe(sh,elbow,0.045,0.033,shirt,7);
            m.pipe(elbow,hand,0.031,0.027,skin,7);
        }
        ret.push(m);
    }}}
    ret
}

#[cfg(target_os="linux")]
pub(crate) fn preview_stops()->[( &'static str, Vec2, f32);5]{
    [
        ("greenway-park",vec2(388.,-2437.),heading(vec2(1.,-0.24).normalize())),
        ("greenway-statue",vec2(195.,-2508.),heading(vec2(-30.,-13.).normalize())),
        ("greenway-fountain",vec2(12.,-2471.),heading(vec2(1.,0.))),
        ("greenway-wash",vec2(571.,-2471.),heading(vec2(1.,0.))),
        ("greenway-wash-night",vec2(571.,-2471.),heading(vec2(1.,0.))),
    ]
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn all_parks_stay_inside_actual_parcels_and_ramps(){
        let mut total=0;let mut washes=0;let mut statue=0;let mut fountains=0;
        for i in -7..=6{let s=site(i,-2);
            for p in parks(&s){
                total+=1;washes+=wash(p)as usize;statue+=monument(p)as usize;fountains+=fountain(p)as usize;
                for n in 0..1000{let(pos,dir)=p.route(p.period()*n as f32/1000.);
                    assert!(dir.is_normalized());
                    let local=(pos.xz()-s.center).abs();
                    assert!(local.x+BIKE_W<72.-width(i).max(width(i+1)));
                    assert!(local.y+BIKE_W<58.);
                    assert!(super::super::interchange::elevated(pos.xz()).is_none());
                }
            }
            for lod in 0..=2{let mut m=Mesh::default();build(&s,lod,&mut m);
                println!("GREENWAY_SECTOR {i}/{lod}: {} vertices",m.0.len());
                assert!(m.0.len()<[12_000,20_000,38_000][lod as usize],"{i}/{lod}: {}",m.0.len());
                for v in m.0{assert!(v.p.iter().all(|a|a.is_finite()));
                    let pos=Vec3::from(v.p);let q=(pos.xz()-s.center).abs();let xbound=72.-width(if pos.x<s.center.x{i}else{i+1});
                    assert!(q.x<xbound+0.02&&q.y<58.,"{i} {pos:?}");
                }
            }
        }
        assert_eq!((total,washes,statue,fountains),(24,3,1,1));
    }
    #[test]fn cycles_stay_on_track_with_bounded_nearby_population(){
        let mut n=0;
        for (name,pos,yaw) in preview_stops(){
            let eye=lift(pos,8.);
            let direction=lift(forward(yaw),0.);
            let view=Mat4::look_at_rh(eye,eye+direction,Y);
            let projection=Mat4::perspective_rh(65f32.to_radians(),16./9.,0.1,220.);
            let frustum=Frustum::from_matrix(projection*view);
            let riders=riders(eye,&frustum,12.);
            assert!(riders.len()<=5);
            println!("RIDERS {name}: {}",riders.len());
            for a in riders {assert!(a.dist<=82.&&a.frame<BIKE_GEOMETRIES);let z=(a.pos.z+2496.).abs();assert!((z-BIKE_Z).abs()<=BIKE_R+0.01);n+=1;}
        }
        assert!(n>0);
    }
    #[test]fn bicycles_have_real_meshes_and_pedalling(){
        let m=bicycle_meshes();assert_eq!(m.len(),BIKE_GEOMETRIES);
        for a in &m{assert!(a.0.len()<18_000&&a.0.len()>1500);assert!(a.0.iter().all(|v|v.p.iter().all(|x|x.is_finite())));}
        assert!(m[0].0.iter().zip(&m[2].0).any(|(a,b)|a.p!=b.p));
    }
}
