//! Original yacht and ship scenery: sampled naval lofts with smooth normals,
//! formed coach roofs and tensioned canvas, using the game's compact mesh.
//! All dimensions are visual game dimensions, not naval engineering plans.
use crate::mesh::{Mesh,tint};
use glam::{vec3,Vec3};
use std::f32::consts::{PI,TAU};
const Y:Vec3=Vec3::Y;
pub(crate) const GEL:u32=195<<24;
pub(crate) const GLASS:u32=196<<24;
pub(crate) const CLOTH:u32=197<<24;
pub(crate) const STEEL:u32=198<<24;
pub(crate) const DECK:u32=199<<24;
const WHITE:u32=GEL|0xe8e8df;
const DARK:u32=GEL|0x243746;
const METAL:u32=(186<<24)|0xa8b1b0;
const BLACK:u32=(191<<24)|0x262b2b;
const TEAK:u32=DECK|0xa88c6b;
const RIG:u32=(193<<24)|0xc5c2b0;
const WINDOW:u32=GLASS|0x314d60;
#[derive(Clone,Copy)]
struct Frame{p:Vec3,t:Vec3,n:Vec3,s:f32}
impl Frame{
 fn at(self,x:f32,y:f32,z:f32)->Vec3{self.p+(self.t*x+Y*y+self.n*z)*self.s}
 fn point(self,p:Vec3)->Vec3{self.at(p.x,p.y,p.z)}
 fn normal(self,v:Vec3)->Vec3{(self.t*v.x+Y*v.y+self.n*v.z).normalize_or_zero()}
 fn box_(self,m:&mut Mesh,p:Vec3,d:Vec3,c:u32){
    let t=if self.t.cross(Y).dot(self.n)>0.{self.t}else{-self.t};
    m.obb(self.point(p),t*d.x*self.s,Y*d.y*self.s,self.n*d.z*self.s,c);
 }
 fn tube(self,m:&mut Mesh,a:Vec3,b:Vec3,r:f32,r2:f32,c:u32,steps:u32){
   if a.distance_squared(b)>0.000001{m.pipe(self.point(a),self.point(b),r*self.s,r2*self.s,c,steps);}
 }
 fn flat(self,m:&mut Mesh,p:[Vec3;4],normal:Vec3,c:u32){surface(m,self,p,[normal;4],c);}
}
fn surface(m:&mut Mesh,f:Frame,p:[Vec3;4],n:[Vec3;4],c:u32){
 let p=p.map(|v|f.point(v));let n=n.map(|v|f.normal(v));
 if (p[1]-p[0]).cross(p[3]-p[0]).dot(n.iter().copied().sum::<Vec3>())>0.{m.smooth(p,n,c);}
 else{m.smooth([p[3],p[2],p[1],p[0]],[n[3],n[2],n[1],n[0]],c);}
}
fn tri(m:&mut Mesh,f:Frame,p:[Vec3;3],n:Vec3,c:u32){
 let p=p.map(|v|f.point(v));let n=f.normal(n);
 if (p[1]-p[0]).cross(p[2]-p[0]).dot(n)>0.{m.tri(p[0],p[1],p[2],c)}
 else{m.tri(p[2],p[1],p[0],c)}
}
#[derive(Clone,Copy,Debug)]
struct Station{z:f32,w:f32,deck:f32,keel:f32}
const YACHT:[Station;9]=[
 Station{z:-8.,w:0.07,deck:1.73,keel:0.22},Station{z:-7.,w:0.62,deck:1.63,keel:-0.77},
 Station{z:-5.6,w:1.27,deck:1.56,keel:-1.26},Station{z:-3.6,w:1.83,deck:1.48,keel:-1.48},
 Station{z:-1.2,w:2.16,deck:1.47,keel:-1.46},Station{z:1.,w:2.22,deck:1.49,keel:-1.31},
 Station{z:3.2,w:2.13,deck:1.50,keel:-1.08},Station{z:4.8,w:1.87,deck:1.52,keel:-0.79},
 Station{z:6.,w:1.57,deck:1.52,keel:-0.25}];
const MOTOR:[Station;9]=[
 Station{z:-8.,w:0.08,deck:1.68,keel:0.30},Station{z:-7.,w:0.67,deck:1.66,keel:-0.58},
 Station{z:-5.6,w:1.30,deck:1.62,keel:-0.93},Station{z:-3.6,w:1.86,deck:1.56,keel:-1.08},
 Station{z:-1.2,w:2.16,deck:1.52,keel:-1.02},Station{z:1.,w:2.22,deck:1.52,keel:-0.91},
 Station{z:3.2,w:2.17,deck:1.52,keel:-0.74},Station{z:4.8,w:1.94,deck:1.55,keel:-0.62},
 Station{z:6.,w:1.77,deck:1.55,keel:-0.35}];
const CARGO:[Station;9]=[
 Station{z:-29.,w:0.12,deck:5.65,keel:-0.65},Station{z:-26.,w:2.50,deck:5.45,keel:-3.0},
 Station{z:-22.,w:4.82,deck:4.82,keel:-3.9},Station{z:-15.,w:6.05,deck:4.45,keel:-4.25},
 Station{z:-7.,w:6.20,deck:4.40,keel:-4.25},Station{z:7.,w:6.20,deck:4.40,keel:-4.25},
 Station{z:17.,w:6.0,deck:4.44,keel:-3.92},Station{z:25.,w:4.80,deck:4.75,keel:-2.8},
 Station{z:29.,w:2.50,deck:4.82,keel:-0.78}];
const TUG:[Station;7]=[
 Station{z:-11.5,w:0.10,deck:3.34,keel:-0.5},Station{z:-9.,w:2.70,deck:3.20,keel:-2.0},
 Station{z:-5.,w:3.85,deck:2.65,keel:-2.65},Station{z:0.,w:4.05,deck:2.55,keel:-2.65},
 Station{z:5.5,w:3.88,deck:2.47,keel:-2.5},Station{z:9.,w:2.82,deck:2.48,keel:-1.65},
 Station{z:11.5,w:0.95,deck:2.52,keel:-0.4}];
// Shape-preserving cubic Hermite interpolation. Continuous tangent and
// smooth profile, but never overshoot the measured station envelope.
fn interpolate(a:f32,b:f32,c:f32,d:f32,z:[f32;4],u:f32)->f32{
 let dz=z[2]-z[1];let slope=(c-b)/dz;
 let tangent=|x:f32|if x*slope<=0.{0.}else{x.signum()*x.abs().min(3.*slope.abs())};
 let m1=tangent((c-a)/(z[2]-z[0]).max(0.001))*dz;
 let m2=tangent((d-b)/(z[3]-z[1]).max(0.001))*dz;
 let u2=u*u;let u3=u2*u;
 ((2.*u3-3.*u2+1.)*b+(u3-2.*u2+u)*m1+(-2.*u3+3.*u2)*c+(u3-u2)*m2).clamp(b.min(c),b.max(c))
}
fn stations(input:&[Station],lod:u8)->Vec<Station>{
 let steps=match lod{0=>2,1=>3,_=>5};
 let mut out=Vec::new();
 for i in 0..input.len()-1{
   let a=input[i.saturating_sub(1)];let b=input[i];let c=input[i+1];let d=input[(i+2).min(input.len()-1)];
   for j in 0..steps{
     let u=j as f32/steps as f32;let z=[a.z,b.z,c.z,d.z];
     let p=|a,b,c,d|interpolate(a,b,c,d,z,u);
     out.push(Station{z:b.z+(c.z-b.z)*u,w:p(a.w,b.w,c.w,d.w),deck:p(a.deck,b.deck,c.deck,d.deck),keel:p(a.keel,b.keel,c.keel,d.keel)});
   }
 }
 out.push(*input.last().unwrap());out
}
fn shell_point(s:Station,j:usize,n:usize,power:f32)->Vec3{
 let a=-PI*0.5+PI*j as f32/n as f32;
 vec3(s.w*a.sin(),s.deck-(s.deck-s.keel)*a.cos().max(0.).powf(power),s.z)
}
fn hull(m:&mut Mesh,f:Frame,input:&[Station],lod:u8,c:u32,power:f32)->Vec<Station>{
 let s=stations(input,lod);let n=match lod{0=>10,1=>16,_=>24};
 let p=|i:usize,j:usize|shell_point(s[i],j,n,power);
 let norm=|i:usize,j:usize|{
    let along=p((i+1).min(s.len()-1),j)-p(i.saturating_sub(1),j);
    let across=p(i,(j+1).min(n))-p(i,j.saturating_sub(1));
    let mut normal=along.cross(across).normalize_or_zero();
    let q=p(i,j);let out=vec3(q.x,-(s[i].deck-q.y)*0.9,0.);
    if normal.dot(out)<0.{normal=-normal;}normal
 };
 for i in 0..s.len()-1{for j in 0..n{
   surface(m,f,[p(i,j),p(i+1,j),p(i+1,j+1),p(i,j+1)],[norm(i,j),norm(i+1,j),norm(i+1,j+1),norm(i,j+1)],c);
 }}
 for (i,normal) in [(0,Vec3::NEG_Z),(s.len()-1,Vec3::Z)]{
   let mid=vec3(0.,s[i].deck,s[i].z);
   for j in 0..n{tri(m,f,[mid,p(i,j),p(i,j+1)],normal,c);}
 }
 s
}
fn deck(m:&mut Mesh,f:Frame,s:&[Station],cockpit:bool,col:u32){
 let cut=|a:Station,b:Station|cockpit&&a.z>=0.999&&b.z<=4.801;
 for pair in s.windows(2){
   let [a,b]=[pair[0],pair[1]];
   if cut(a,b){
     for side in [-1.,1.]{
       let x=a.w*side;let u=b.w*side;
       f.flat(m,[vec3(x,a.deck,a.z),vec3(u,b.deck,b.z),vec3(u*0.65,b.deck,b.z),vec3(x*0.65,a.deck,a.z)],Y,WHITE);
       f.flat(m,[vec3(x*0.65,a.deck-0.46,a.z),vec3(u*0.65,b.deck-0.46,b.z),vec3(u*0.65,b.deck,b.z),vec3(x*0.65,a.deck,a.z)],-Vec3::X*side,WHITE);
     }
     f.flat(m,[vec3(-a.w*0.65,a.deck-0.46,a.z),vec3(-b.w*0.65,b.deck-0.46,b.z),vec3(b.w*0.65,b.deck-0.46,b.z),vec3(a.w*0.65,a.deck-0.46,a.z)],Y,TEAK);
   }else{
     f.flat(m,[vec3(-a.w,a.deck,a.z),vec3(-b.w,b.deck,b.z),vec3(b.w,b.deck,b.z),vec3(a.w,a.deck,a.z)],Y,col);
   }
 }
 if cockpit{for (i,n) in [(1.,Vec3::Z),(4.8,Vec3::NEG_Z)]{
   let p=s.iter().find(|p|(p.z-i).abs()<0.001).unwrap();
   f.flat(m,[vec3(-p.w*0.65,p.deck-0.46,i),vec3(p.w*0.65,p.deck-0.46,i),vec3(p.w*0.65,p.deck,i),vec3(-p.w*0.65,p.deck,i)],n,WHITE);
 }}
}
// Full coachroof curvature. Glazing is integrated into smooth shell bands,
// not a floating rectangle on top of the hull.
fn cabin(m:&mut Mesh,f:Frame,z0:f32,z1:f32,width:f32,base:f32,height:f32,lod:u8,bridge:bool){
 let count=match lod{0=>5,1=>9,_=>15};let cross=if lod==0{8}else{14};
 let p=|i:usize,j:usize|{
    let u=i as f32/count as f32;let a=-PI*0.5+PI*j as f32/cross as f32;
    let shape=0.66+0.34*(PI*u).sin().max(0.).powf(0.75);
    let crown=if bridge{0.89+0.11*(PI*u).sin()}else{0.42+0.58*(PI*u).sin().max(0.).powf(0.66)};
    vec3(width*shape*a.sin(),base+height*crown*a.cos().max(0.).powf(0.7),z0+(z1-z0)*u)
 };
 let normal=|i:usize,j:usize|{
   let a=p((i+1).min(count),j)-p(i.saturating_sub(1),j);
   let b=p(i,(j+1).min(cross))-p(i,j.saturating_sub(1));
   let mut n=a.cross(b).normalize_or_zero();let q=p(i,j);
   if n.dot(vec3(q.x,q.y-base,0.))<0.{n=-n;}n
 };
 for i in 0..count{for j in 0..cross{
   let center=(j as f32+0.5)/cross as f32;
   let glazed=(center>0.08&&center<0.32)||(center>0.68&&center<0.92);
   let mullion=lod==2&&i%5==0;
   let col=if glazed&&!mullion{WINDOW}else{WHITE};
   surface(m,f,[p(i,j),p(i+1,j),p(i+1,j+1),p(i,j+1)],[normal(i,j),normal(i+1,j),normal(i+1,j+1),normal(i,j+1)],col);
 }}
 for (i,n) in [(0,Vec3::NEG_Z),(count,Vec3::Z)]{
   let mid=vec3(0.,base,if i==0{z0}else{z1});
   for j in 0..cross{
      let col=if bridge&&j>0&&j+1<cross{WINDOW}else{WHITE};
      tri(m,f,[mid,p(i,j),p(i,j+1)],n,col);
   }
 }
}
fn rail(m:&mut Mesh,f:Frame,s:&[Station],lod:u8,h:f32,inset:f32){
 if lod==0{return}
 let step=if lod==2{3}else{6};
 for side in [-1.,1.]{
   let mut prev=None;
   for i in (1..s.len()-1).step_by(step){
     let a=s[i];let p=vec3(side*(a.w-inset).max(0.03),a.deck,a.z);
     f.tube(m,p,p+Y*h,0.035,0.029,METAL,if lod==2{6}else{4});
     if let Some(q)=prev{for y in [h*0.50,h]{f.tube(m,q+Y*y,p+Y*y,0.022,0.022,METAL,if lod==2{5}else{3});}}
     prev=Some(p);
   }
 }
}
fn torus(m:&mut Mesh,f:Frame,p:Vec3,rad:f32,thick:f32,axis:Vec3,c:u32,lod:u8){
 let count=if lod==2{16}else{9};let cross=if lod==2{6}else{4};
 let a=axis.cross(if axis.y.abs()>0.9{Vec3::X}else{Y}).normalize();let b=axis.cross(a).normalize();
 let pos=|i,j|{
  let u=TAU*i as f32/count as f32;let v=TAU*j as f32/cross as f32;let d=a*u.cos()+b*u.sin();
  (p+d*rad+(d*v.cos()+axis*v.sin())*thick,(d*v.cos()+axis*v.sin()).normalize())
 };
 for i in 0..count{for j in 0..cross{
   let q=[pos(i,j),pos(i+1,j),pos(i+1,j+1),pos(i,j+1)];
   surface(m,f,q.map(|v|v.0),q.map(|v|v.1),c);
 }}
}
// Contour-matched rounded porthole glass. Frame ring and glazing occupy
// disjoint surfaces; no stacked rectangles or depth-fighting decals.
fn portholes(m:&mut Mesh,f:Frame,s:&[Station],power:f32,lod:u8){
 if lod==0{return}
 let point=|z:f32,y:f32,side:f32|{
    let i=s.partition_point(|a|a.z<z).clamp(1,s.len()-1);
    let a=s[i-1];let b=s[i];let u=((z-a.z)/(b.z-a.z)).clamp(0.,1.);
    let w=a.w+(b.w-a.w)*u;let deck=a.deck+(b.deck-a.deck)*u;let keel=a.keel+(b.keel-a.keel)*u;
    let c=((deck-y)/(deck-keel)).clamp(0.,1.).powf(1./power);
    let x=w*(1.-c*c).sqrt();
    vec3(side*(x+0.024),y,z)
 };
 let count=if lod==2{14}else{8};
 for side in [-1.,1.]{
    for z in [-4.35,-2.13,0.1,2.72]{
       let center=point(z,0.88,side);let n=vec3(side,0.14,0.).normalize();
       let ring=|i,ratio:f32|{
         let a=TAU*i as f32/count as f32;
         point(z+0.38*ratio*a.cos(),0.88+0.135*ratio*a.sin(),side)
       };
       for i in 0..count{
          let a=ring(i,1.);let b=ring(i+1,1.);let c=ring(i+1,0.78);let d=ring(i,0.78);
          f.flat(m,[a,b,c,d],n,DARK);
          tri(m,f,[center,d,c],n,WINDOW);
       }
    }
 }
}
fn lens(m:&mut Mesh,f:Frame,p:Vec3,r:f32,c:u32){
 f.tube(m,p-Y*0.045,p+Y*0.045,r,r,c,8);
}
fn cleat(m:&mut Mesh,f:Frame,p:Vec3,lod:u8){
 if lod==0{return}
 f.box_(m,p+Y*0.035,vec3(0.34,0.07,0.16),METAL);
 for x in [-0.09,0.09]{f.tube(m,p+vec3(x,0.04,0.),p+vec3(x,0.17,0.),0.045,0.045,METAL,6);}
 f.tube(m,p+vec3(-0.20,0.17,0.),p+vec3(0.20,0.17,0.),0.045,0.04,METAL,6);
}
// A genuinely curved, tensioned triangular sail. More longitudinal and
// transverse subdivisions at close range. Smooth surface normals come from
// derivatives of the billow rather than a single flat triangle.
fn sail(m:&mut Mesh,f:Frame,side:f32,jib:bool,lod:u8,col:u32){
 let rows=match lod{0=>7,1=>12,_=>22};let cols=match lod{0=>4,1=>7,_=>12};
 let p=|i:usize,j:usize|{
   let u=i as f32/rows as f32;let v=j as f32/cols as f32;
   let root=if jib{-1.05-6.32*(1.-u)}else{-1.05};
   let chord=if jib{5.93*(1.-u).powf(0.91)+0.065}else{5.78*(1.-u).powf(0.86)+0.42*(PI*u).sin()+0.07};
   let z=if jib{root+chord*v}else{root+chord*v};
   let y=if jib{2.5+u*15.1+0.24*v*(1.-u)}else{3.65+u*14.65+0.40*v*(1.-u)};
   let puff=side*(0.64*(PI*v).sin()*(1.-u).powf(0.65)+0.32*v*(1.-u));
   vec3(puff,y,z)
 };
 let n=|i:usize,j:usize|{
   let a=p((i+1).min(rows),j)-p(i.saturating_sub(1),j);
   let b=p(i,(j+1).min(cols))-p(i,j.saturating_sub(1));
   let mut n=a.cross(b).normalize_or_zero();if n.x*side<0.{n=-n;}n
 };
 for i in 0..rows{for j in 0..cols{
   let c=if lod==2&&i%6==5{tint(col,0.975)}else{col};
   surface(m,f,[p(i,j),p(i+1,j),p(i+1,j+1),p(i,j+1)],[n(i,j),n(i+1,j),n(i+1,j+1),n(i,j+1)],c);
 }}
}
pub(crate) fn yacht(m:&mut Mesh,p:Vec3,n:Vec3,t:Vec3,side:f32,lod:u8,s:f32,under_sail:bool){
 let f=Frame{p,t,n,s};
 let color=if side<0.{WHITE}else{GEL|0xe3e5e1};
 let hulls=hull(m,f,&YACHT,lod,color,0.91);
 deck(m,f,&hulls,lod>0,WHITE);
 portholes(m,f,&hulls,0.91,lod);
 if lod>0{
   // Slatted cockpit benches sit above a recessed non-overlapping floor.
   for d in [-1.,1.]{
      f.box_(m,vec3(d*0.91,1.24,2.88),vec3(0.72,0.23,2.72),TEAK);
      f.box_(m,vec3(d*1.22,1.51,2.88),vec3(0.15,0.46,2.72),WHITE);
      cleat(m,f,vec3(d*1.18,1.60,-5.6),lod);
      cleat(m,f,vec3(d*1.71,1.55,4.8),lod);
   }
   f.box_(m,vec3(0.,1.01,2.37),vec3(0.12,0.32,0.14),METAL);
   f.box_(m,vec3(0.,1.32,2.37),vec3(0.66,0.07,1.13),TEAK);
   for d in [-1.,1.]{
     f.box_(m,vec3(d*0.85,1.32,4.46),vec3(0.32,0.62,0.46),WHITE);
     if lod==2{
       torus(m,f,vec3(d*0.85,1.82,4.59),0.31,0.023,Vec3::Z,METAL,lod);
       f.tube(m,vec3(d*0.85-0.31,1.82,4.59),vec3(d*0.85+0.31,1.82,4.59),0.018,0.018,METAL,5);
     }
   }
   // Aft bathing platform and folded boarding ladder.
   f.box_(m,vec3(0.,0.78,6.20),vec3(2.6,0.13,0.68),TEAK);
   if lod==2{
     for d in [-1.,1.]{f.tube(m,vec3(d*0.22,0.86,6.5),vec3(d*0.22,-0.38,6.5),0.026,0.026,METAL,6);}
     for y in [0.59,0.31,0.03,-0.25]{f.tube(m,vec3(-0.22,y,6.5),vec3(0.22,y,6.5),0.022,0.022,METAL,6);}
   }
   rail(m,f,&hulls,lod,0.64,0.13);
 }
 cabin(m,f,-4.15,0.99,1.57,1.50,0.98,lod,false);
 // Anodised mast, boom, twin shrouds, spreaders and furled canvas.
 f.tube(m,vec3(0.,2.34,-1.05),vec3(0.,19.2,-1.05),0.10,0.055,METAL,if lod==2{10}else{6});
 if lod>0{
    lens(m,f,vec3(0.,19.28,-1.05),0.091,(119<<24)|0xffe1b9);
    if under_sail{
      let sign=if f.t.cross(Y).dot(f.n)>0.{1.}else{-1.};
      lens(m,f,vec3(sign*1.99,1.68,-2.9),0.07,(115<<24)|0x2cdb87);
      lens(m,f,vec3(-sign*1.99,1.68,-2.9),0.07,(115<<24)|0xef4032);
    }
 }
 f.tube(m,vec3(0.,3.58,-1.05),vec3(0.,3.58,4.85),0.088,0.062,METAL,if lod==2{8}else{5});
 if lod>0{
   for d in [-1.,1.]{
     f.tube(m,vec3(0.,18.65,-1.05),vec3(d*1.32,10.4,-0.47),0.018,0.018,RIG,4);
     f.tube(m,vec3(d*1.32,10.4,-0.47),vec3(d*1.90,1.64,0.96),0.018,0.018,RIG,4);
     f.tube(m,vec3(0.,10.4,-1.05),vec3(d*1.32,10.4,-0.47),0.048,0.035,METAL,6);
   }
   f.tube(m,vec3(0.,19.1,-1.05),vec3(0.,1.71,-7.65),0.023,0.023,RIG,4);
   f.tube(m,vec3(0.,19.1,-1.05),vec3(0.,1.53,5.65),0.019,0.019,RIG,4);
 }
 if under_sail {
    sail(m,f,side,false,lod,CLOTH|if side<0.{0xf2ead8}else{0xd67144});
    sail(m,f,side,true,lod,CLOTH|0xf2eee1);
 }else{
    // At a berth the main is stowed in the canvas boom bag and the jib
    // rolled on its stay. No vessel unrealistically sails against mooring ropes.
    f.tube(m,vec3(0.,3.67,-0.95),vec3(0.,3.67,4.67),0.19,0.13,CLOTH|0x344e61,if lod==2{10}else{6});
    f.tube(m,vec3(0.,2.03,-7.58),vec3(0.,18.50,-1.28),0.10,0.075,CLOTH|0xd3d5d0,if lod==2{8}else{5});
    if lod==2{for d in [-1.,1.]{
       f.tube(m,vec3(d*2.05,0.53,-0.8),vec3(d*2.05,1.25,-0.8),0.125,0.125,BLACK,9);
       f.tube(m,vec3(d*2.06,0.59,2.64),vec3(d*2.06,1.28,2.64),0.125,0.125,BLACK,9);
    }}
 }
}
fn block_beveled(m:&mut Mesh,f:Frame,p:Vec3,d:Vec3,bevel:f32,col:u32){
 let w=d.x*0.5;let l=d.z*0.5;let r=bevel.min(w*0.8).min(l*0.8);
 let ring=[(-w+r,-l),(w-r,-l),(w,-l+r),(w,l-r),(w-r,l),(-w+r,l),(-w,l-r),(-w,-l+r)];
 let low=ring.map(|(x,z)|p+vec3(x,-d.y*0.5,z));
 let high=ring.map(|(x,z)|p+vec3(x,d.y*0.5,z));
 for i in 0..8{let j=(i+1)%8;let n=(low[i]+low[j])*0.5-p+Y*d.y*0.5;
    f.flat(m,[low[i],low[j],high[j],high[i]],n.normalize(),col);
    tri(m,f,[p+Y*d.y*0.5,high[i],high[j]],Y,col);
    tri(m,f,[p-Y*d.y*0.5,low[i],low[j]],-Y,col);
 }
}
pub(crate) fn motor_yacht(m:&mut Mesh,p:Vec3,n:Vec3,t:Vec3,lod:u8){
 let f=Frame{p,t,n,s:1.};
 let s=hull(m,f,&MOTOR,lod,GEL|0x345063,0.74);
 deck(m,f,&s,lod>0,WHITE);
 portholes(m,f,&s,0.74,lod);
 // Rounded, low-profile sports cruiser cabin with panoramic smoked glazing.
 cabin(m,f,-4.10,1.35,1.81,1.55,1.47,lod,true);
 cabin(m,f,-2.5,1.0,1.36,2.93,0.42,lod,false);
 if lod>0{
    rail(m,f,&s,lod,0.64,0.14);
    for d in [-1.,1.]{
       cleat(m,f,vec3(d*1.18,1.63,-5.6),lod);
       cleat(m,f,vec3(d*1.71,1.57,4.8),lod);
       block_beveled(m,f,vec3(d*0.90,1.22,3.2),vec3(0.68,0.28,2.2),0.16,TEAK);
       block_beveled(m,f,vec3(d*1.21,1.54,3.2),vec3(0.16,0.44,2.2),0.07,WHITE);
    }
    block_beveled(m,f,vec3(0.,1.76,-5.72),vec3(1.68,0.15,1.92),0.25,GEL|0xd4c3aa);
    block_beveled(m,f,vec3(0.,1.34,3.9),vec3(0.73,0.07,0.84),0.18,TEAK);
    f.tube(m,vec3(0.,1.02,3.9),vec3(0.,1.30,3.9),0.06,0.06,METAL,7);
    block_beveled(m,f,vec3(0.,0.83,6.23),vec3(2.89,0.16,0.83),0.19,TEAK);
    if lod==2{
       f.tube(m,vec3(0.,3.31,-0.65),vec3(0.,4.35,-0.65),0.045,0.031,METAL,8);
       f.box_(m,vec3(0.,3.64,-0.65),vec3(1.06,0.11,0.22),WHITE);
       lens(m,f,vec3(0.,4.42,-0.65),0.08,(119<<24)|0xffe7be);
       for d in [-1.,1.]{for z in [-1.8,2.9]{
          f.tube(m,vec3(d*2.05,0.65,z),vec3(d*2.05,1.27,z),0.12,0.10,BLACK,10);
       }}
    }
 }
}
fn shiphouse(m:&mut Mesh,f:Frame,z:f32,y:f32,w:f32,len:f32,h:f32,lod:u8){
 block_beveled(m,f,vec3(0.,y+h*0.5,z),vec3(w,h,len),0.65,WHITE);
 // Wrapped, faceted wheelhouse with a real chamfer and dark optical band.
 let y=y+h;
 block_beveled(m,f,vec3(0.,y+0.19,z),vec3(w+0.90,0.38,len+0.56),0.75,WHITE);
 let winlo=y+0.35;let winhi=y+1.88;
 block_beveled(m,f,vec3(0.,(winlo+winhi)*0.5,z),vec3(w+0.68,winhi-winlo,len+0.32),0.80,WINDOW);
 block_beveled(m,f,vec3(0.,y+2.06,z),vec3(w+0.88,0.38,len+0.50),0.78,WHITE);
 if lod>0{
    for d in [-1.,1.]{for u in [-0.30,0.,0.30]{
       f.tube(m,vec3(d*(w+0.68)*0.5,winlo,z+u*len),vec3(d*(w+0.68)*0.5,winhi,z+u*len),0.09,0.09,WHITE,5);
       f.tube(m,vec3(u*w,winlo,z+d*(len+0.32)*0.5),vec3(u*w,winhi,z+d*(len+0.32)*0.5),0.085,0.085,WHITE,5);
    }}
    f.tube(m,vec3(0.,y+2.2,z),vec3(0.,y+7.0,z),0.13,0.085,METAL,8);
    f.tube(m,vec3(-1.85,y+5.15,z),vec3(1.85,y+5.15,z),0.072,0.072,METAL,6);
    f.box_(m,vec3(0.,y+5.5,z),vec3(2.9,0.14,0.28),WHITE);
    lens(m,f,vec3(0.,y+7.08,z),0.12,(119<<24)|0xffe6c3);
    for d in [-1.,1.] {
      f.box_(m,vec3(d*(w*0.5+0.27),y+2.17,z-1.6),vec3(0.24,0.18,0.31),METAL);
      f.box_(m,vec3(d*(w*0.5+0.30),y+2.08,z-1.6),vec3(0.19,0.06,0.28),(119<<24)|0xffdeb5);
    }
    for d in [-1.,1.]{
      f.tube(m,vec3(d*(w*0.5-0.64),y+2.1,z+1.65),vec3(d*(w*0.5-0.64),y+4.2,z+1.65),0.27,0.25,DARK,if lod==2{10}else{6});
    }
 }
}
fn winch(m:&mut Mesh,f:Frame,p:Vec3,lod:u8){
 f.box_(m,p+Y*0.16,vec3(1.95,0.31,1.25),STEEL|0x4a5050);
 f.tube(m,p+vec3(-0.8,0.70,0.),p+vec3(0.8,0.70,0.),0.43,0.43,BLACK,if lod==2{12}else{6});
 for d in [-1.,1.]{
   f.tube(m,p+vec3(d*0.71,0.70,0.),p+vec3(d*0.84,0.70,0.),0.59,0.59,METAL,if lod==2{12}else{6});
 }
 if lod>0{for x in [-0.49,-0.31,-0.13,0.05,0.23,0.41]{
   torus(m,f,p+vec3(x,0.70,0.),0.432,0.038,Vec3::X,RIG,lod.min(1));
 }}
}
pub(crate) fn cargo(m:&mut Mesh,p:Vec3,n:Vec3,t:Vec3,lod:u8){
 let f=Frame{p,t,n,s:1.};
 let s=hull(m,f,&CARGO,lod,STEEL|0x335b67,0.57);
 deck(m,f,&s,false,STEEL|0x78766b);
 // Aft accommodation and rounded wheelhouse, radar, funnels and safety rails.
 shiphouse(m,f,19.7,4.63,8.3,11.0,6.6,lod);
 if lod>0{
   rail(m,f,&s,lod,1.04,0.24);
   winch(m,f,vec3(0.,5.15,-25.0),lod);
   for d in [-1.,1.]{
      f.tube(m,vec3(d*3.0,4.62,25.0),vec3(d*3.0,5.78,25.0),0.22,0.18,STEEL|0xe6b03b,9);
      f.tube(m,vec3(d*1.82,4.94,-24.5),vec3(d*1.82,6.13,-24.5),0.21,0.18,STEEL|0xe5b63c,9);
      // Enclosed rescue craft with a smooth hull, cradle and davit members.
      let boat=Frame{p:f.at(d*4.3,8.4,18.2),t,n,s:0.28};
      hull(m,boat,&YACHT,lod.min(1),GEL|0xdf7637,0.88);
      cabin(m,boat,-4.0,4.0,1.9,1.5,1.4,lod.min(1),true);
      f.tube(m,vec3(d*3.7,8.0,15.9),vec3(d*3.7,11.0,15.9),0.075,0.075,METAL,6);
      f.tube(m,vec3(d*3.7,11.0,15.9),vec3(d*4.8,10.6,15.9),0.075,0.075,METAL,6);
   }
 }
}
pub(crate) fn tug(m:&mut Mesh,p:Vec3,n:Vec3,t:Vec3,lod:u8){
 let f=Frame{p,t,n,s:1.};
 let s=hull(m,f,&TUG,lod,STEEL|0x36576a,0.62);
 deck(m,f,&s,false,STEEL|0x727c76);
 shiphouse(m,f,0.9,2.62,5.6,6.3,2.75,lod);
 // Rounded heavy rubbing band follows the actual hull sheer.
 for side in [-1.,1.]{
    for q in s.windows(2){
      let a=q[0];let b=q[1];
      f.tube(m,vec3(side*a.w,a.deck-0.10,a.z),vec3(side*b.w,b.deck-0.10,b.z),0.16,0.16,BLACK,if lod==2{8}else{5});
    }
    if lod>0{
      for z in [-5.0,-1.1,3.4,7.3]{
        let a=s.iter().min_by(|a,b|(a.z-z).abs().total_cmp(&(b.z-z).abs())).unwrap();
        torus(m,f,vec3(side*(a.w+0.05),a.deck-0.69,a.z),0.46,0.14,Vec3::X*side,BLACK,lod.min(1));
      }
    }
 }
 if lod>0{
    rail(m,f,&s,lod,0.95,0.21);winch(m,f,vec3(0.,2.82,-7.3),lod);winch(m,f,vec3(0.,2.49,7.2),lod);
    for d in [-1.,1.]{
        cleat(m,f,vec3(d*2.45,3.12,-8.3),lod);
        cleat(m,f,vec3(d*2.45,2.49,8.3),lod);
    }
 }
}
// Same original ocean bob phase on every vertex. Distinct IDs keep modern
// marine paint/cloth/deck/metal shading while the legacy sea animation stays.
pub(crate) fn coastal_yacht(m:&mut Mesh,p:Vec3){
 let begin=m.0.len();
 yacht(m,p,Vec3::X,Vec3::Z,if p.z<0.{-1.}else{1.},1,0.485,true);
 let phase=((p.x*0.25+p.z*0.109).sin()*126.)as i8;
 for v in &mut m.0[begin..]{
    v.c[3]=match v.c[3]{195=>200,196=>201,197=>202,199=>203,186|193=>204,191=>205,_=>200};
    v.n[3]=phase;
 }
}
pub(crate) fn mooring(m:&mut Mesh,a:Vec3,b:Vec3,lod:u8){
 if lod==0{return}
 let count=if lod==2{9}else{4};
 let mut prev=a;
 for k in 1..=count{let u=k as f32/count as f32;let p=a.lerp(b,u)-Y*(4.*u*(1.-u)*0.42);
   m.pipe(prev,p,0.052,0.052,RIG,if lod==2{6}else{4});prev=p;
 }
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn lofts_and_canvas_are_smooth_finite_and_lod_bounded(){
   for (name,build,limit) in [("yacht",0usize,30000usize),("cargo",1,48000),("tug",2,36000),("motor yacht",3,30000)]{
      let mut counts=[0;3];
      for lod in 0..=2{
         let mut m=Mesh::default();
         match build{0=>yacht(&mut m,Vec3::ZERO,Vec3::Z,Vec3::X,-1.,lod,1.,true),
          1=>cargo(&mut m,Vec3::ZERO,Vec3::Z,Vec3::X,lod),2=>tug(&mut m,Vec3::ZERO,Vec3::Z,Vec3::X,lod),_=>motor_yacht(&mut m,Vec3::ZERO,Vec3::Z,Vec3::X,lod)}
         counts[lod as usize]=m.0.len();
         assert!(m.0.iter().all(|v|v.p.iter().all(|x|x.is_finite())&&v.n[..3].iter().any(|x|*x!=0)),"{name} lod={lod}");
      }
      assert!(counts[0]<counts[1]&&counts[1]<counts[2]&&counts[2]<limit,"{name} {counts:?}");
      eprintln!("{name}: source vertices {counts:?}");
   }
 }
 #[test]fn all_animated_boat_vertices_have_one_wave_phase(){
   let p=vec3(420.,0.,100.);let mut m=Mesh::default();coastal_yacht(&mut m,p);
   assert!(m.0.iter().all(|v|(200..=205).contains(&v.c[3])&&v.n[3]==m.0[0].n[3]));
 }
}
