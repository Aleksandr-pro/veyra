//! Native port ship-to-shore gantry crane, original visual model inspired by
//! the general STS equipment family, not a copy of a manufacturer's CAD.
//! Model coordinates: x across boom (parallel to quay), z toward sea.
//! Existing berth positions and the 31m beam / 51m apex are retained.
use super::*;
const PAINT:u32=185<<24;
const METAL:u32=186<<24;
const CABIN:u32=187<<24;
const HAZARD:u32=188<<24;
const GRATE:u32=189<<24;
const LIGHT:u32=115<<24;
const WARM:u32=119<<24;
const DARK:u32=METAL|0x303b43;
const GALV:u32=METAL|0x89999f;
const YELLOW:u32=PAINT|0xe5b53d;
const OFF_WHITE:u32=PAINT|0xc7cfc9;
const RED:u32=LIGHT|0xea2e1f;
const BLACK:u32=METAL|0x22292d;
#[derive(Clone,Copy)]
struct Frame{ o:Vec3,t:Vec3,n:Vec3 }
impl Frame{
    fn at(self,x:f32,y:f32,z:f32)->Vec3{self.o+self.t*x+Y*y+self.n*z}
    fn p(self,v:Vec3)->Vec3{self.at(v.x,v.y,v.z)}
    fn block(self,m:&mut Mesh,p:Vec3,d:Vec3,c:u32){m.obb(self.p(p),self.t*d.x,Y*d.y,self.n*d.z,c);}
    fn quad(self,m:&mut Mesh,p:[Vec3;4],c:u32){m.quad(self.p(p[0]),self.p(p[1]),self.p(p[2]),self.p(p[3]),c);}
    fn bar(self,m:&mut Mesh,a:Vec3,b:Vec3,w:f32,h:f32,c:u32){
        let v=b-a;if v.length_squared()<0.0001{return}
        let axis=v.normalize();
        // Cross-section is perpendicular to the member, including the
        // vertical and steep diagonal members that a horizontal-only
        // "beam" helper cannot construct.
        let side=axis.cross(if axis.y.abs()>0.92{X}else{Y}).normalize();
        let up=side.cross(axis).normalize();
        m.obb(self.p((a+b)*0.5),self.t*side.x*w+Y*side.y*w+self.n*side.z*w,
            self.t*up.x*h+Y*up.y*h+self.n*up.z*h,self.p(b)-self.p(a),c);
    }
    fn pipe(self,m:&mut Mesh,a:Vec3,b:Vec3,r:f32,c:u32,steps:u32){m.pipe(self.p(a),self.p(b),r,r,c,steps)}
}
// Bevelled tapered box leg, deliberately not a flat cuboid. The flat weld
// faces and chamfer strips catch the existing lighting at distinct angles.
fn leg(m:&mut Mesh,f:Frame,a:Vec3,b:Vec3,paint:u32,lod:u8){
    let axis=(b-a).normalize();
    let depth=axis.cross(X).normalize();
    let ring=|p:Vec3,w:f32,h:f32| {
        let c=if lod==2{0.13}else{0.08};
        [(-w+c,-h),(w-c,-h),(w,-h+c),(w,h-c),(w-c,h),(-w+c,h),(-w,h-c),(-w,-h+c)]
            .map(|(x,z)|p+X*x+depth*z)
    };
    let low=ring(a,1.14,0.98);let high=ring(b,0.79,0.68);
    for i in 0..8 {let j=(i+1)%8;f.quad(m,[low[i],low[j],high[j],high[i]],if i%2==0{paint}else{tint(paint,0.89)});}
}
fn rail(m:&mut Mesh,f:Frame,z:f32,lod:u8){
    f.block(m,vec3(0.,0.027,z),vec3(39.,0.054,0.62),METAL|0x706e66);
    f.block(m,vec3(0.,0.091,z),vec3(39.,0.085,0.13),GALV);
    if lod==2{
        for x in (-18..=18).step_by(3){
            f.block(m,vec3(x as f32,0.067,z),vec3(0.32,0.06,0.44),DARK);
        }
    }
}
fn bogie(m:&mut Mesh,f:Frame,x:f32,z:f32,lod:u8,paint:u32){
    f.block(m,vec3(x,0.95,z),vec3(6.9,0.78,1.55),DARK);
    f.block(m,vec3(x,1.55,z),vec3(2.3,0.65,1.75),paint);
    if lod==0{return}
    for dx in [-2.45,-0.88,0.88,2.45]{
        let wx=x+dx;
        // Steel wheels have contact with the rail head, separate hubs,
        // flanges and the equaliser/bearing frames above the wheel.
        let r=0.53;
        f.pipe(m,vec3(wx,0.65,z-0.36),vec3(wx,0.65,z+0.36),r,BLACK,if lod==2{10}else{6});
        if lod==2{
            f.pipe(m,vec3(wx,0.65,z-0.42),vec3(wx,0.65,z-0.36),r+0.06,GALV,10);
            f.pipe(m,vec3(wx,0.65,z+0.35),vec3(wx,0.65,z+0.47),0.24,GALV,8);
            f.block(m,vec3(wx,0.95,z+0.42),vec3(0.66,0.38,0.16),paint);
        }
    }
    for side in [-1.,1.]{
        f.block(m,vec3(x+side*3.34,1.03,z),vec3(0.44,0.62,1.55),HAZARD|0xe4ac37);
        if lod==2{
            f.pipe(m,vec3(x+side*1.03,0.99,z+0.74),vec3(x+side*1.03,0.99,z+1.39),0.39,GALV,8);
            f.block(m,vec3(x+side*1.03,1.25,z+1.06),vec3(0.49,0.20,0.38),DARK);
        }
    }
}
fn railing(m:&mut Mesh,f:Frame,x0:f32,x1:f32,z0:f32,z1:f32,y:f32,lod:u8){
    if lod==0{return}
    let p=[vec3(x0,y,z0),vec3(x1,y,z0),vec3(x1,y,z1),vec3(x0,y,z1)];
    for i in 0..4{
        let a=p[i];let b=p[(i+1)%4];
        for h in [0.48,1.03]{f.bar(m,a+Y*h,b+Y*h,0.065,0.065,YELLOW);}
        let count=(a.distance(b)/if lod==2{1.7}else{3.4}).ceil().max(1.) as usize;
        for k in 0..count{let q=a.lerp(b,k as f32/count as f32);f.bar(m,q,q+Y*1.04,0.067,0.067,YELLOW);}
    }
}
fn ladder(m:&mut Mesh,f:Frame,paint:u32,lod:u8){
    if lod==0{return}
    // Ladder follows the inward taper of the landside portal leg, with
    // visible intermediate landings and a service path to the upper beam.
    let z=|y:f32|-12.+(y-1.8).clamp(0.,29.2)*4./29.2-1.18;
    let x=-7.;
    for dx in [-0.34,0.34]{
        f.bar(m,vec3(x+dx,1.9,z(1.9)),vec3(x+dx,30.6,z(30.6)),0.115,0.10,GALV);
    }
    let step=if lod==2{0.43}else{1.1};
    let mut y=2.1;
    while y<30.7{
        f.bar(m,vec3(x-0.34,y,z(y)),vec3(x+0.34,y,z(y)),0.075,0.075,GALV);
        y+=step;
    }
    for y in [9.5,17.,24.3,30.3]{
        let q=z(y);
        f.block(m,vec3(x+0.82,y,q),vec3(2.4,0.16,1.75),GRATE|0x75878c);
        f.bar(m,vec3(x+0.32,y-0.06,q+0.74),vec3(x+1.81,y-0.95,q+0.92),0.13,0.14,paint);
        if lod==2{
            // Three-sided rail guard, with a real open ladder entrance.
            for h in [0.47,0.99]{
                f.bar(m,vec3(x-0.25,y+h,q-0.82),vec3(x+2.,y+h,q-0.82),0.065,0.065,YELLOW);
                f.bar(m,vec3(x+2.,y+h,q-0.82),vec3(x+2.,y+h,q+0.82),0.065,0.065,YELLOW);
            }
            for xx in [x-0.25,x+0.8,x+2.] {f.bar(m,vec3(xx,y,q-0.82),vec3(xx,y+1.,q-0.82),0.065,0.065,YELLOW);}
        }
    }
    if lod==2{
        // Ladder cage hoops rather than dozens of full solid rings.
        for y in [4.5,7.5,12.4,15.1,20.,22.6,27.5]{
            let q=z(y);let mut prev=vec3(x-0.42,y,q);
            for i in 1..=5 {
                let angle=std::f32::consts::PI*i as f32/5.;
                let next=vec3(x-0.42*angle.cos(),y,q-0.49*angle.sin());
                f.bar(m,prev,next,0.053,0.064,GALV);prev=next;
            }
        }
    }
}
fn truss(m:&mut Mesh,f:Frame,paint:u32,lod:u8){
    // Mono-lattice boom narrowed to 6.7m. Two visible chord lines, a
    // tapered seaward nose, diagonal web members and portal cross ties.
    let top=|z:f32|34.3-2.1*((z-45.)/21.).clamp(0.,1.);
    let grid:Vec<f32>=match lod{0=>vec![-24.,-8.,9.,26.,45.,66.],1=>vec![-24.,-15.,-8.,0.,9.,18.,27.,36.,45.,55.,66.],_=>vec![-24.,-18.,-12.,-6.,0.,6.,12.,18.,24.,30.,36.,42.,48.,54.,60.,66.]};
    for x in [-3.18,3.18]{
        f.bar(m,vec3(x,30.75,-24.),vec3(x,30.75,66.),0.86,0.88,paint);
        f.bar(m,vec3(x,top(-24.),-24.),vec3(x,top(45.),45.),0.62,0.66,paint);
        f.bar(m,vec3(x,top(45.),45.),vec3(x,top(66.),66.),0.62,0.58,paint);
        for (i,p) in grid.windows(2).enumerate(){
            let a=p[0];let b=p[1];
            let (low,high)=if i%2==0{(a,b)}else{(b,a)};
            f.bar(m,vec3(x,30.86,low),vec3(x,top(high)-0.11,high),if lod==0{0.29}else{0.30},0.28,paint);
            if lod>0{f.bar(m,vec3(x,30.86,a),vec3(x,top(a)-0.11,a),0.25,0.24,paint);}
        }
        if lod>0{
            f.bar(m,vec3(x,30.23,-24.),vec3(x,30.23,66.),0.24,0.15,GALV);
        }
    }
    for &z in grid.iter().step_by(if lod==2{2}else{1}){
        f.bar(m,vec3(-3.18,30.75,z),vec3(3.18,30.75,z),0.49,0.52,paint);
        f.bar(m,vec3(-3.18,top(z),z),vec3(3.18,top(z),z),0.36,0.36,paint);
    }
    if lod>0{
        for (i,p) in grid.windows(2).enumerate(){
            let s=if i%2==0{1.}else{-1.};
            f.bar(m,vec3(s*3.18,top(p[0]),p[0]),vec3(-s*3.18,top(p[1]),p[1]),0.22,0.23,paint);
        }
        // Hinge pads at the outreach transition and end bump-stops.
        for x in [-3.18,3.18]{
            f.block(m,vec3(x,31.5,8.9),vec3(1.3,1.74,1.0),DARK);
            f.block(m,vec3(x,30.55,65.5),vec3(0.68,0.42,0.62),HAZARD|0xedbd42);
        }
    }
    if lod==2{
        // Service catwalk, contained within beam width. No solid deck
        // obstructs the open truss.
        f.block(m,vec3(-3.8,31.2,12.),vec3(1.0,0.13,68.),GRATE|0x7c8c91);
        for h in [0.48,1.02]{f.bar(m,vec3(-4.31,31.2+h,-22.),vec3(-4.31,31.2+h,46.),0.062,0.062,YELLOW);}
        for z in (-22..=46).step_by(4){f.bar(m,vec3(-4.31,31.2,z as f32),vec3(-4.31,32.23,z as f32),0.062,0.062,YELLOW);}
    }
}
fn machine_house(m:&mut Mesh,f:Frame,lod:u8,id:i32){
    f.block(m,vec3(0.,37.1,-17.),vec3(8.8,4.0,11.4),OFF_WHITE);
    f.block(m,vec3(0.,39.23,-17.),vec3(9.2,0.24,11.8),GALV);
    f.block(m,vec3(0.,34.99,-17.),vec3(10.8,0.22,12.8),GRATE|0x63777c);
    if lod==0{return}
    railing(m,f,-5.3,5.3,-23.3,-10.7,35.11,lod);
    for side in [-1.,1.]{
        for z in [-20.4,-17.1,-13.8]{
            f.block(m,vec3(side*4.43,37.19,z),vec3(0.13,1.70,2.2),DARK);
            if lod==2{for i in 0..6{
                f.block(m,vec3(side*4.51,36.52+i as f32*0.245,z),vec3(0.07,0.065,2.13),GALV);
            }}
        }
    }
    f.block(m,vec3(-2.4,36.27,-11.23),vec3(1.3,2.28,0.107),DARK);
    f.block(m,vec3(-2.4,36.28,-11.15),vec3(1.13,2.05,0.045),OFF_WHITE);
    f.block(m,vec3(-2.87,36.16,-11.10),vec3(0.09,0.15,0.08),GALV);
    if lod==2{
        for x in [-2.55,2.55] {
            f.block(m,vec3(x,39.56,-17.7),vec3(2.1,0.45,3.6),GALV);
            f.pipe(m,vec3(x,39.42,-15.),vec3(x,40.35,-15.),0.24,DARK,8);
        }
        // A broad painted service plate on each end, with a compact number.
        let text=format!("{:02}",id.rem_euclid(12)+1);
        for (z,s) in [(-11.09,1.),(-22.83,-1.)]{
            let cx=1.6*s;
            f.block(m,vec3(cx,37.48,z),vec3(2.2,1.15,0.062),DARK);
            for (i,ch) in text.chars().enumerate(){
                for (r,bits) in super::warehouse::glyph(ch).into_iter().enumerate(){
                    for c in 0..5 {if bits&(1<<(4-c))!=0{
                        let x=cx+s*((i as f32*6.+c as f32)-5.5)*0.122;
                        let y=37.48+(3.-r as f32)*0.122;
                        let zz=z+s*0.037;
                        f.quad(m,[vec3(x-0.06,y-0.06,zz),vec3(x+0.06,y-0.06,zz),vec3(x+0.06,y+0.06,zz),vec3(x-0.06,y+0.06,zz)],OFF_WHITE);
                    }}
                }
            }
        }
    }
}
fn cabin(m:&mut Mesh,f:Frame,z:f32,lod:u8){
    let x=4.45;let y=26.8;let w=2.55;let l=3.55;let h=2.48;
    f.block(m,vec3(x,y-h*0.5+0.16,z),vec3(w,0.32,l),DARK);
    f.block(m,vec3(x,y+h*0.5-0.14,z),vec3(w+0.14,0.28,l+0.14),OFF_WHITE);
    if lod==0{
        f.block(m,vec3(x,y,z),vec3(w,h-0.36,l),CABIN|0x355668);return
    }
    // Deep window recess between actual frame and shell, divided glazed
    // panes on both sides and front below the trolley. Opaque reflective
    // glazing is intentionally not a claim of a driveable crane interior.
    for side in [-1.,1.]{
        let xx=x+side*w*0.5;
        let zz=z+side*l*0.5;
        f.block(m,vec3(xx-side*0.09,y,z),vec3(0.10,h-0.54,l-0.16),CABIN|0x4b7182);
        f.block(m,vec3(x,y,zz-side*0.09),vec3(w-0.17,h-0.54,0.10),CABIN|0x405c6b);
        for end in [-1.,1.]{
            f.block(m,vec3(xx,y,z+end*(l*0.5-0.065)),vec3(0.14,h-0.36,0.13),OFF_WHITE);
        }
        f.block(m,vec3(xx,y,z),vec3(0.12,h-0.42,0.10),GALV);
        f.block(m,vec3(x,y,zz),vec3(0.10,h-0.42,0.12),GALV);
        f.block(m,vec3(xx,y-0.47,z),vec3(0.12,0.10,l-0.08),GALV);
    }
    if lod==2{
        // Glazed floor sight window and small metal awning / wiper arm.
        f.block(m,vec3(x,y-h*0.5-0.012,z+0.42),vec3(1.85,0.025,1.13),CABIN|0x334b58);
        f.bar(m,vec3(x-0.72,y-0.45,z+l*0.5-0.025),vec3(x-0.18,y+0.49,z+l*0.5-0.025),0.036,0.035,DARK);
        f.bar(m,vec3(x+0.22,y-0.45,z+l*0.5-0.025),vec3(x+0.80,y+0.48,z+l*0.5-0.025),0.036,0.035,DARK);
        f.block(m,vec3(x,28.31,z),vec3(1.1,0.15,1.4),DARK);
    }
}
fn trolley(m:&mut Mesh,f:Frame,z:f32,lod:u8,paint:u32){
    // Trolley travels along the two rails. This model is a frozen plausible
    // operating pose with four load-bearing ropes and an empty spreader.
    f.block(m,vec3(0.,29.0,z),vec3(7.4,1.1,4.7),DARK);
    for x in [-2.86,2.86]{
        f.block(m,vec3(x,30.0,z),vec3(0.86,0.79,4.86),paint);
        if lod>0{for zz in [-1.63,1.63]{
            f.pipe(m,vec3(x-0.27,30.0,z+zz),vec3(x+0.27,30.0,z+zz),0.42,GALV,if lod==2{8}else{5});
        }}
    }
    f.block(m,vec3(4.45,28.55,z),vec3(2.05,0.72,2.9),DARK);
    cabin(m,f,z,lod);
    for x in [-1.9,1.9]{
        if lod>0 {f.pipe(m,vec3(x-0.54,28.55,z),vec3(x+0.54,28.55,z),0.38,GALV,if lod==2{8}else{5});}
        for zz in [-0.82,0.82]{
            f.bar(m,vec3(x,28.6,z+zz),vec3(x.signum()*4.6,16.85,z+zz),0.085,0.085,DARK);
        }
    }
    // Telescopic rectangular spreader with outer crossheads and visible
    // twist-lock shoes, consistent with the existing 40-foot containers.
    for zz in [-0.91,0.91]{
        f.block(m,vec3(0.,16.38,z+zz),vec3(11.9,0.53,0.44),YELLOW);
        if lod>0{
            f.block(m,vec3(0.,16.77,z+zz),vec3(4.8,0.26,0.38),DARK);
            for x in [-4.6,4.6]{f.block(m,vec3(x,16.73,z+zz),vec3(0.56,0.50,0.55),YELLOW);}
        }
    }
    for x in [-5.79,5.79]{
        f.block(m,vec3(x,16.36,z),vec3(0.54,0.58,2.44),HAZARD|0xf3bd40);
        if lod>0{for zz in [-0.99,0.99]{
            f.block(m,vec3(x,15.91,z+zz),vec3(0.27,0.33,0.27),DARK);
        }}
    }
    f.block(m,vec3(0.,16.55,z),vec3(2.36,0.58,2.14),YELLOW);
}
pub(super) fn floodlights(anchor:Vec3,t:Vec3,n:Vec3)->[Vec3;4]{
    let f=Frame{o:anchor,t,n};
    [f.at(-6.25,9.75,-8.5),f.at(6.25,9.75,-8.5),f.at(-6.25,9.75,8.5),f.at(6.25,9.75,8.5)]
}
pub(super) fn build(m:&mut Mesh,anchor:Vec3,t:Vec3,n:Vec3,lod:u8,id:i32){
    let f=Frame{o:anchor,t,n};
    let paint=PAINT|[0xe19856,0xcd7742,0xe8ad60][id.rem_euclid(3) as usize];
    for z in [-12.,12.]{rail(m,f,z,lod);}
    for side in [-1.,1.]{
        let x=side*7.;
        for s in [-1.,1.]{
            bogie(m,f,x,s*12.,lod,paint);
            let foot=vec3(x,1.75,s*12.);let crown=vec3(x,30.8,s*8.);
            leg(m,f,foot,crown,paint,lod);
            if lod>0{
                f.block(m,vec3(x,2.01,s*12.),vec3(2.50,0.35,2.35),DARK);
                f.block(m,vec3(x,29.8,s*8.12),vec3(1.97,0.33,1.83),GALV);
                // Portal knee braces triangulate the leg/head joint.
                f.bar(m,vec3(x,22.3,s*9.14),vec3(x*0.46,30.7,s*8.),0.65,0.66,paint);
                if lod==2{
                    // Actual welded leg collar and gusset plates near
                    // the major portal joints; no floating painted decal.
                    for y in [10.1,21.75]{
                        let z=s*(12.-(y-1.75)*4./29.05);
                        let w=2.23-(y-1.75)*0.63/29.05;
                        f.block(m,vec3(x,y,z),vec3(w+0.14,0.15,1.87-(y-1.75)*0.42/29.05),tint(paint,0.84));
                        for face in [-1.,1.]{
                            let xx=x+face*(w*0.5+0.045);
                            let v=[vec3(xx,y-0.68,z-s*0.52),vec3(xx,y+0.69,z-s*0.52),vec3(xx,y+0.55,z+s*0.93)];
                            m.tri(f.p(v[0]),f.p(v[1]),f.p(v[2]),tint(paint,0.88));
                        }
                    }
                    for dx in [-0.86,0.86]{for dz in [-0.77,0.77]{
                        f.block(m,vec3(x+dx,2.23,s*12.+dz),vec3(0.19,0.14,0.19),GALV);
                    }}
                }
            }
        }
        f.bar(m,vec3(x,10.1,-10.9),vec3(x,10.1,10.9),1.12,1.13,paint);
        f.bar(m,vec3(x,27.2,-8.6),vec3(x,27.2,8.6),0.75,0.74,paint);
        if lod>0{
            f.bar(m,vec3(x,10.2,-10.9),vec3(x,18.,9.7),0.44,0.45,paint);
            f.bar(m,vec3(x,10.2,10.9),vec3(x,18.,-9.7),0.44,0.45,paint);
        }
        // A-frame tower and tension ties to the boom / backreach.
        let a=vec3(side*3.3,50.75,9.);
        f.bar(m,vec3(side*3.45,34.2,-8.),a,0.98,0.92,paint);
        f.bar(m,vec3(side*3.45,34.2,20.),a,0.78,0.84,paint);
        for z in [-22.,38.,63.]{
            f.bar(m,vec3(side*3.18,if z>45.{32.4}else{34.3},z),a,if lod==0{0.13}else{0.17},0.18,DARK);
        }
        f.block(m,a+Y*0.14,vec3(0.76,0.65,0.76),GALV);
        f.block(m,a+Y*0.53,vec3(0.34,0.27,0.34),RED);
    }
    for z in [-8.,8.]{
        f.bar(m,vec3(-7.,30.58,z),vec3(7.,30.58,z),1.72,1.83,paint);
        if lod>0{f.bar(m,vec3(-7.,20.7,z*1.16),vec3(7.,20.7,z*1.16),0.71,0.78,paint);}
    }
    f.bar(m,vec3(-3.3,50.75,9.),vec3(3.3,50.75,9.),0.75,0.80,paint);
    if lod>0{
        f.bar(m,vec3(-3.3,50.6,9.),vec3(3.40,39.5,-2.56),0.33,0.36,paint);
        f.bar(m,vec3(3.3,50.6,9.),vec3(-3.40,39.5,-2.56),0.33,0.36,paint);
    }
    truss(m,f,paint,lod);
    machine_house(m,f,lod,id);
    ladder(m,f,paint,lod);
    trolley(m,f,28.+id.rem_euclid(5) as f32*4.,lod,paint);
    for p in floodlights(anchor,t,n){
        m.obb(p+Y*0.12,t*0.70,Y*0.24,n*0.53,DARK);
        m.obb(p-Y*0.014,t*0.57,Y*0.028,n*0.42,WARM|0xffe4b5);
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn crane_tiers_are_finite_bounded_and_keep_load_path(){
        for t in [X,Z,-X,-Z]{
            let n=Y.cross(t);let mut count=[0;3];
            for lod in 0..=2{
                let mut m=Mesh::default();build(&mut m,Vec3::ZERO,t,n,lod,4);
                count[lod as usize]=m.0.len();
                assert!(m.0.len()%3==0);
                for v in &m.0{let p=Vec3::from_array(v.p);
                    assert!(p.is_finite());assert!(p.y>=-0.001&&p.y<52.0,"{p:?}");
                    assert!(p.dot(t).abs()<20.0&&p.dot(n)>=-25.0&&p.dot(n)<67.0,"{p:?}");
                }
                for k in [185,186,187,115,119]{assert!(m.0.iter().any(|v|v.c[3]==k));}
                assert!(m.0.iter().any(|v|v.p[1]>49.));
                assert!(m.0.iter().any(|v|v.p[1]<0.15));
                assert!(m.0.iter().any(|v|v.p[1]>15.0&&v.p[1]<17.4));
                for tri in m.0.chunks_exact(3){let a=Vec3::from_array(tri[0].p);let b=Vec3::from_array(tri[1].p);let c=Vec3::from_array(tri[2].p);assert!((b-a).cross(c-a).length_squared()>1e-9,"degenerate {a:?} {b:?} {c:?}");}
            }
            eprintln!("crane vertices near/mid/far = {}/{}/{}",count[2],count[1],count[0]);
            assert!(count[0]<count[1]&&count[1]<count[2]&&count[2]<36000,"{count:?}");
        }
    }
    #[test]fn fixtures_are_exactly_mounted_on_portal(){
        let lights=floodlights(Vec3::ZERO,X,Z);
        assert_eq!(lights.len(),4);
        for p in lights{assert_eq!(p.y,9.75);assert_eq!(p.x.abs(),6.25);assert_eq!(p.z.abs(),8.5);}
        let existing=super::super::coast::crane_lamps();
        assert_eq!(existing.len(),24); // six existing gantry cranes
        for (i,p) in existing.iter().enumerate(){
            assert!((p.y-15.75).abs()<0.001);
            assert!(existing[i+1..].iter().all(|q|q.distance(*p)>1.));
        }
    }
}
