//! Real parcel setbacks drive geometry, collision and NPC gathering.
//! Modern lightweight public-space modules, no changes to other islands.
use super::*;
const STONE:u32=209<<24;
const WOOD:u32=210<<24;
const FABRIC:u32=211<<24;
const METAL:u32=212<<24;
const LIGHT:u32=213<<24;
const PAVERS:u32=215<<24;
const DARK:u32=METAL|0x353f43;
const EDGE:u32=STONE|0xc5c5b9;
const SOIL:u32=0x594c40;
const GREEN:u32=126<<24;
const WIDTH:f32=5.9;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Kind{Coffee,Market,Garden,Cycle}
#[derive(Clone,Copy,Debug)]
struct Place{p:Vec3,u:Vec3,n:Vec3,d:f32,kind:Kind,seed:u32}
impl Place{
 fn at(self,x:f32,y:f32,z:f32)->Vec3{self.p+self.u*x+Y*y+self.n*z}
 fn half(self)->Vec2{self.u.xz().abs()*WIDTH+self.n.xz().abs()*self.d}
 fn box_(self,m:&mut Mesh,x:f32,y:f32,z:f32,w:f32,h:f32,d:f32,col:u32){m.obb(self.at(x,y,z),self.u*w,Y*h,self.n*d,col);}
}
fn layout(s:&Site)->Vec<Place>{
 if !matches!(s.district,District::Core|District::Retail|District::Residential){return vec![]}
 let mut places:Vec<Place>=vec![];let faces=architecture::frontage_faces(s);
 for(k,n)in [X,Z,-X,-Z].into_iter().enumerate(){
  let extent=if n.x!=0.{72.}else{64.};
  let index=if n.x!=0.{s.i+i32::from(n.x>0.)}else{s.j+i32::from(n.z>0.)};
  let curb=extent-width(index);let mut options=vec![];
  for &(face,u,normal,w,seed) in &faces{
   if normal.dot(n)<0.99||w<WIDTH+1.0{continue}
   let gap=curb-(face.xz()-s.center).dot(n.xz());
   let d=((gap-6.5)*0.5).min(3.7);if d<2.15{continue}
   for sign in [1.,-1.]{
    let offset=sign*(w-WIDTH-0.7).clamp(0.,11.);
    let p=face+u*offset+n*(2.+d);let half=u.xz().abs()*WIDTH+n.xz().abs()*d;
    let local=(p.xz()-s.center).abs()+half;
    if local.x>72.-width(if p.x>s.center.x{s.i+1}else{s.i})-4.1 ||
       local.y>64.-width(if p.z>s.center.y{s.j+1}else{s.j})-4.1{continue}
    if !architecture::footprint_clear(s,p.xz(),half,1.65){continue}
    if places.iter().any(|v|((p.xz()-v.p.xz()).abs()-half-v.half()-Vec2::splat(2.)).max_element()<0.){continue}
    let hash=seed.rotate_left((k*7+if sign>0.{1}else{13})as u32);
    let kind=match s.district{
      District::Core=>[Kind::Coffee,Kind::Market,Kind::Garden,Kind::Cycle][(hash%4)as usize],
      District::Retail=>[Kind::Market,Kind::Coffee,Kind::Coffee,Kind::Garden][(hash%4)as usize],
      _=>[Kind::Garden,Kind::Garden,Kind::Cycle,Kind::Coffee][(hash%4)as usize],
    };
    options.push((hash,Place{p,u,n,d,kind,seed:hash}));
   }
  }
  options.sort_unstable_by_key(|p|p.0);if let Some((_,p))=options.first(){places.push(*p);}
 }
 places
}
fn corners(s:&Site,places:&[Place])->Vec<Place>{
 if !matches!(s.district,District::Core|District::Retail|District::Residential){return vec![]}
 let a=node(s.i,s.j)+vec2(width(s.i),width(s.j));let b=node(s.i+1,s.j+1)-vec2(width(s.i+1),width(s.j+1));
 let mut out=vec![];
 for(k,sign)in [vec2(-1.,-1.),vec2(1.,1.),vec2(-1.,1.),vec2(1.,-1.)].into_iter().enumerate(){
  if(k+s.seed as usize)%2!=0{continue}
  let edge=vec2(if sign.x<0.{a.x}else{b.x},if sign.y<0.{a.y}else{b.y});
  let pos=edge-sign*vec2(8.5,8.5);
  let u=if(k+s.seed as usize)%3==0{X}else{Z};let n=u.cross(Y);
  let half=u.xz().abs()*2.45+n.xz().abs()*1.55;
  if !architecture::footprint_clear(s,pos,half,1.8){continue}
  if places.iter().any(|p|((p.p.xz()-pos).abs()-half-p.half()-Vec2::splat(1.4)).max_element()<0.){continue}
  out.push(Place{p:lift(pos,6.18),u,n,d:1.55,kind:Kind::Garden,seed:s.seed.rotate_left((k*5)as u32)});
 }
 out
}
fn flat(m:&mut Mesh,p:Vec3,u:Vec3,v:Vec3,c:u32){m.quad(p-u-v,p+u-v,p+u+v,p-u+v,c);}
fn top(m:&mut Mesh,p:Vec3,u:Vec3,n:Vec3,w:f32,d:f32,c:u32){flat(m,p,u*w*0.5,-n*d*0.5,c);}
fn label(m:&mut Mesh,p:Vec3,u:Vec3,name:&str,size:f32,color:u32){
 let left=-(name.chars().count()as f32*6.-1.)*size*0.5;
 for(i,ch)in name.chars().enumerate(){for(row,bits)in warehouse::glyph(ch).into_iter().enumerate(){
  let mut x=0;while x<5{if bits&(1<<(4-x))==0{x+=1;continue}
   let a=x;while x<5&&bits&(1<<(4-x))!=0{x+=1}
   flat(m,p+u*(left+(i as f32*6.+(a+x)as f32*0.5)*size)+Y*((3.-row as f32)*size),u*((x-a)as f32*size*0.5),Y*(size*0.46),color);
  }
 }}
}
fn corner_garden(m:&mut Mesh,p:Place,lod:u8){
 p.box_(m,0.,0.21,0.,4.78,0.42,2.82,STONE|0x9ca49e);
 p.box_(m,0.,0.445,0.,4.89,0.10,2.93,EDGE);top(m,p.at(0.,0.502,0.),p.u,p.n,4.53,2.59,SOIL);
 p.box_(m,0.,0.56,1.28,3.86,0.10,0.47,WOOD|0xb98c5c);
 if lod==2{
  for x in [-1.64,-0.82,0.,0.82,1.64]{m.oval(p.at(x,0.76,-0.4),vec3(0.53,0.33,0.59),GREEN|tint(0x5d8050,0.96+x.abs()*0.045),5);}
  for x in [-1.55,-0.78,0.,0.78,1.55]{let col=[0xcb8ba0,0xe0c689,0xc99073][(p.seed%3)as usize];m.oval(p.at(x,0.72,0.45),vec3(0.37,0.24,0.35),tint(col,0.92+x.abs()*0.05),5);}
 }else{m.oval(p.at(0.,0.73,-0.3),vec3(1.95,0.38,0.80),GREEN|0x5d8050,5);}
}
fn bench(m:&mut Mesh,p:Place,x:f32,z:f32,lod:u8){
 p.box_(m,x,0.22,z,1.76,0.42,0.45,DARK);p.box_(m,x,0.46,z,2.05,0.10,0.55,WOOD|0xb68b5b);
 p.box_(m,x,0.80,z-0.25,2.05,0.35,0.09,WOOD|0xb68b5b);
 if lod==2{for a in [-0.8,0.8]{p.box_(m,x+a,0.67,z,0.07,0.50,0.44,DARK);}for z2 in [-0.17,0.,0.17]{top(m,p.at(x,0.517,z+z2),p.u,p.n,1.99,0.013,DARK);}}
}
fn planter(m:&mut Mesh,p:Place,x:f32,z:f32,w:f32,d:f32,lod:u8){
 p.box_(m,x,0.27,z,w,0.54,d,EDGE);p.box_(m,x,0.55,z,w+0.08,0.09,d+0.08,STONE|0x939a94);
 top(m,p.at(x,0.604,z),p.u,p.n,w-0.16,d-0.16,SOIL);
 // At 184m and beyond, one rounded silhouette preserves the planting
 // without drawing overlapping leaf shells at subpixel size.
 let count=if lod==2{3}else{1};for j in 0..count{
  let a=(j as f32+0.5)/count as f32;let q=p.at(x+(a-0.5)*(w-0.25),0.82+0.06*(j%2)as f32,z);
  m.oval(q,vec3(w/count as f32*0.58,0.30,d*0.43),GREEN|tint(0x547748,0.88+0.1*(j%3)as f32),if lod==2{5}else{4});
 }
}
fn umbrella(m:&mut Mesh,p:Place,x:f32,z:f32,lod:u8){
 let centre=p.at(x,2.66,z);let k=if lod==2{10}else{6};
 m.pipe(p.at(x,0.02,z),centre,0.036,0.032,DARK,6);
 for j in 0..k{
  let q=|i|{let a=TAU*i as f32/k as f32;p.at(x+a.cos()*1.52,2.29,z+a.sin()*1.52)};
  let a=q(j);let b=q(j+1);let col=FABRIC|tint(if p.seed&1==0{0xe6d7c0}else{0x556c65},if j%2==0{1.0}else{0.92});
  m.tri(centre,b,a,col);m.quad(b,a,a-Y*0.12,b-Y*0.12,col);
 }
}
fn table(m:&mut Mesh,p:Place,x:f32,z:f32,lod:u8){
 m.pipe(p.at(x,0.04,z),p.at(x,0.72,z),0.055,0.055,DARK,6);
 m.pipe(p.at(x,0.72,z),p.at(x,0.78,z),0.48,0.48,WOOD|0xae865c,if lod==2{12}else{8});
 for side in [-1.,1.]{
  let xx=x+side*0.93;
  if lod==2{p.box_(m,xx,0.22,z,0.39,0.42,0.40,DARK);}
  p.box_(m,xx,0.45,z,0.47,0.09,0.48,FABRIC|0x75827a);
  p.box_(m,xx+side*0.22,0.75,z,0.075,0.40,0.47,FABRIC|0x75827a);
 }
 if lod==2{m.pipe(p.at(x+0.22,0.79,z+0.13),p.at(x+0.22,0.90,z+0.13),0.038,0.042,STONE|0xf4e9d7,6);}
}
fn kiosk(m:&mut Mesh,p:Place,lod:u8){
 let x=-3.45;let z=-p.d+1.28;let color=if p.seed&1==0{0xbba787}else{0x718781};
 p.box_(m,x,0.12,z,3.18,0.24,2.33,STONE|0x8f8e85);
 p.box_(m,x,1.43,z,3.02,2.51,2.13,METAL|0x515957);
 p.box_(m,x,2.75,z+0.09,3.36,0.19,2.67,WOOD|0x9a7556);p.box_(m,x,2.86,z+0.09,3.41,0.055,2.72,DARK);
 p.box_(m,x,1.72,z+1.074,2.73,1.08,0.035,(110<<24)|0x6f8990);
 p.box_(m,x,1.09,z+1.16,2.83,0.11,0.31,STONE|0xd8cfc0);p.box_(m,x,2.45,z+1.09,2.83,0.33,0.09,METAL|color);
 if lod==2{
  label(m,p.at(x,2.45,z+1.14),p.u,if p.kind==Kind::Coffee{"CAFE"}else{"MARKET"},0.034,LIGHT|0xffe3b8);
  for a in [-1.32,0.,1.32]{p.box_(m,x+a,1.72,z+1.11,0.048,1.12,0.06,DARK);}
  for a in -3..=3{p.box_(m,x-1.52,1.45,z+a as f32*0.27,0.06,2.32,0.075,WOOD|0xa77e54);}
  flat(m,p.at(x,2.647,z+1.29),p.u*1.38,p.n*0.022,LIGHT|0xffdba0);
 }
}
fn tyre(m:&mut Mesh,p:Place,c:Vec3,r:f32){
 // Closed torus, shared continuous normals. No overlapping end caps.
 let at=|i:u32,j:u32|{
    let a=TAU*i as f32/12.;let b=TAU*j as f32/6.;
    let radial=p.n*a.cos()+Y*a.sin();
    let normal=radial*b.cos()+p.u*b.sin();
    (c+radial*r+normal*0.033,normal)
 };
 for i in 0..12{for j in 0..6{
    let v=[at(i,j),at(i,j+1),at(i+1,j+1),at(i+1,j)];
    m.smooth(v.map(|v|v.0),v.map(|v|v.1),0x23292c);
 }}
}
fn bike_rack(m:&mut Mesh,p:Place,x:f32,z:f32,lod:u8){
 for i in -1..=1{
  let x=x+i as f32*0.75;let a=p.at(x,0.04,z-0.37);let b=p.at(x,0.69,z-0.37);let c=p.at(x,0.78,z-0.26);
  let d=p.at(x,0.78,z+0.26);let e=p.at(x,0.69,z+0.37);let f=p.at(x,0.04,z+0.37);
  for(a,b)in[(a,b),(b,c),(c,d),(d,e),(e,f)]{m.pipe(a,b,0.038,0.038,DARK,if lod==2{6}else{4});}
 }
 if lod<2{return}
 for k in [-1.,1.]{
  let x=x+k*0.71;let r=0.32;let color=if k<0.{METAL|0x803f33}else{METAL|0x5f8b92};
  for z0 in [-0.48,0.48]{let c=p.at(x,r+0.02,z+z0);
   tyre(m,p,c,r);
   for i in 0..3{let a=i as f32*TAU/6.;let d=p.n*(r*0.90*a.cos())+Y*(r*0.90*a.sin());m.pipe(c-d,c+d,0.008,0.008,EDGE,4);}
  }
  let a=p.at(x,0.34,z-0.48);let b=p.at(x,0.34,z+0.48);let br=p.at(x,0.35,z-0.03);let seat=p.at(x,0.75,z-0.19);let head=p.at(x,0.76,z+0.29);
  for(a,b)in[(a,br),(a,seat),(br,seat),(br,head),(seat,head),(head,b)]{m.pipe(a,b,0.025,0.028,color,5);}
  p.box_(m,x,0.81,z-0.19,0.17,0.06,0.28,DARK);m.pipe(head,p.at(x,0.92,z+0.34),0.024,0.024,DARK,5);
  m.pipe(p.at(x-0.22,0.92,z+0.34),p.at(x+0.22,0.92,z+0.34),0.022,0.022,DARK,5);
 }
}
fn obstacles(p:Place)->Vec<(f32,f32,f32,f32)>{
 let z=-p.d+0.72;let mut r=vec![(4.5,z,0.65,0.57),(-4.65,p.d-0.64,0.78,0.55)];
 match p.kind{
  Kind::Coffee|Kind::Market=>{r.push((-3.45,-p.d+1.28,1.67,1.36));r.push((3.35,-0.10,1.43,0.72));}
  Kind::Garden=>{r.push((-3.35,z,1.42,0.60));r.push((3.35,0.,1.12,0.37));}
  Kind::Cycle=>{r.push((-3.45,0.,1.14,0.92));r.push((3.35,0.,1.12,0.37));}
 }r
}
pub(super) fn solids(s:&Site,w:&mut World){
 let places=layout(s);
 for p in corners(s,&places){w.walls(p.p.xz(),p.u.xz()*2.45,p.n.xz()*1.55);}
 for p in places{for(x,z,a,b)in obstacles(p){w.walls(p.at(x,0.,z).xz(),p.u.xz()*a,p.n.xz()*b);}}
}
pub(super) fn gathering(s:&Site)->Vec<(Vec2,Vec2,Vec2,u32)>{
 layout(s).into_iter().map(|p|(p.at(0.,0.,0.35).xz(),p.u.xz(),p.n.xz(),p.seed)).collect()
}
pub(super) fn build(s:&Site,lod:u8,m:&mut Mesh){
 if lod==0{return}
 let places=layout(s);for p in corners(s,&places){corner_garden(m,p,lod);}
 for p in places{
  top(m,p.at(0.,0.012,0.),p.u,p.n,WIDTH*2.,p.d*2.,PAVERS|0xb8ad9d);
  for sign in [-1.,1.]{
   top(m,p.at(0.,0.018,sign*(p.d-0.25)),p.u,p.n,WIDTH*1.96,0.11,STONE|0x707a78);
   top(m,p.at(sign*(WIDTH-0.27),0.018,0.),p.u,p.n,0.11,p.d*1.83,STONE|0x707a78);
  }
  let z=-p.d+0.72;planter(m,p,4.5,z,1.2,0.99,lod);planter(m,p,-4.65,p.d-0.64,1.45,0.95,lod);
  match p.kind{
   Kind::Coffee|Kind::Market=>{kiosk(m,p,lod);table(m,p,3.35,-0.10,lod);umbrella(m,p,3.35,-0.10,lod);}
   Kind::Garden=>{planter(m,p,-3.35,z,2.65,0.99,lod);bench(m,p,3.35,0.,lod);}
   Kind::Cycle=>{bike_rack(m,p,-3.45,0.,lod);bench(m,p,3.35,0.,lod);}
  }
 }
}
#[cfg(target_os="linux")]
pub(super) fn preview(kind:usize)->(Vec2,f32){
 let desired=[Kind::Coffee,Kind::Market,Kind::Garden,Kind::Cycle][kind%4];let mut sites=(0..196).map(address).collect::<Vec<_>>();
 sites.sort_unstable_by(|a,b|a.center.distance_squared(PIN).total_cmp(&b.center.distance_squared(PIN)));
 for s in sites{for p in layout(&s){
  if p.kind!=desired{continue}
  let extent=if p.n.x!=0.{72.}else{64.};let index=if p.n.x!=0.{s.i+i32::from(p.n.x>0.)}else{s.j+i32::from(p.n.z>0.)};
  let delta=extent-width(index)-(p.p.xz()-s.center).dot(p.n.xz());let pos=p.p.xz()+p.n.xz()*(delta+3.4)-p.u.xz()*4.8;
  return(pos,heading((p.p.xz()-pos).normalize()));
 }}panic!("no city plaza")
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn layout_uses_real_setbacks_and_reserves_clear_corridors(){
  let mut totals=[0;4];let mut added=0;let mut gardens=0;
  for id in 0..196{
   let s=address(id);let list=layout(&s);
   if !matches!(s.district,District::Core|District::Retail|District::Residential){assert!(list.is_empty());}
   assert!(list.len()<=4);
   for(i,p)in list.iter().enumerate(){
    totals[p.kind as usize]+=1;added+=1;let h=p.half();
    assert!(architecture::footprint_clear(&s,p.p.xz(),h,1.65));
    let a=node(s.i,s.j)+vec2(width(s.i),width(s.j));let b=node(s.i+1,s.j+1)-vec2(width(s.i+1),width(s.j+1));
    assert!((p.p.xz()-h-a).min_element()>=4.09&&(b-p.p.xz()-h).min_element()>=4.09);
    assert!(list[..i].iter().all(|v|((p.p.xz()-v.p.xz()).abs()-h-v.half()).max_element()>1.99));
    for(x,z,a,b)in obstacles(*p){assert!(x.abs()+a<WIDTH&&z.abs()+b<=p.d+0.2);assert!(((vec2(x,z)-vec2(0.,0.35)).abs()-vec2(a,b)).max_element()>1.);}
   }
   for p in corners(&s,&list){gardens+=1;let h=p.u.xz().abs()*2.45+p.n.xz().abs()*1.55;assert!(architecture::footprint_clear(&s,p.p.xz(),h,1.8));assert!(list.iter().all(|v|((p.p.xz()-v.p.xz()).abs()-h-v.half()).max_element()>=1.4));}
   let mut m=Mesh::default();build(&s,2,&mut m);assert!(m.0.len()<=25_000,"sector {id} {}",m.0.len());assert!(m.0.iter().all(|v|v.p.iter().all(|f|f.is_finite())));
  }
  println!("City life places {added}, coffee/market/garden/cycle {totals:?}, corner gardens {gardens}");
  assert!(gardens>80&&added>120&&totals.iter().all(|&n|n>10));
 }
}
