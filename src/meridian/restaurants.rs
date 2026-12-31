//! Four commissioned modern hospitality destinations. All meshes, parking
//! reservations, lights and collision use one deterministic plot layout.
use super::*;
const STONE:u32=209<<24;
const WOOD:u32=210<<24;
const FABRIC:u32=211<<24;
const METAL:u32=212<<24;
const LIGHT:u32=213<<24;
const INSIDE:u32=214<<24;
const PAVERS:u32=215<<24;
const MARK:u32=(128<<24)|0xe9eee8;
const GLASS:u32=(facades::STORE_GLASS as u32)<<24|0x95adb2;
const DARK:u32=METAL|0x30383c;
const GOLD:u32=METAL|0xb59a65;
const WARM:u32=LIGHT|0xffce89;
const CURB:u32=STONE|0xa6a3a0;
const ADDRESSES:[(i32,i32);4]=[(-2,3),(3,0),(2,6),(6,3)];
const NAMES:[&str;4]=["LUMEN","TERRA","MAREA","AURA"];
const PALETTES:[(u32,u32,u32);4]=[
 (0xe4e4df,0x8c5c39,0xbcc1bc),(0xd9c8b0,0xb28b58,0x677c63),
 (0xe6e1d7,0xb78d60,0x2e737b),(0xcfd3d3,0x8e674f,0xb6a58c)];
pub(super) fn index(s:&Site)->Option<usize>{ADDRESSES.iter().position(|&p|p==(s.i,s.j))}
pub(super) fn address_for(i:usize)->Site{let (x,z)=ADDRESSES[i%4];super::site(x,z)}
// Centres use the opposite half of the parking block from the main two
// parking rows; the 14m through aisle and all existing street entrances stay open.
const PLAZA_Z:f32=31.;
const PLAZA_X:f32=27.;
const PLAZA_HALF_Z:f32=22.;
fn origin(s:&Site)->Vec3{lift(s.center,6.)+Z*PLAZA_Z}
pub(super) fn blocked_bay(s:&Site,x:f32,z:f32)->bool{
 index(s).is_some()&&x.abs()<PLAZA_X+3.&&z+3.1>PLAZA_Z-PLAZA_HALF_Z&&z-3.1<PLAZA_Z+PLAZA_HALF_Z
}
pub(super) fn guest_bay(s:&Site,x:f32,z:f32)->bool{
 index(s).is_some()&&x.abs()<9.5&&(z+14.).abs()<0.1
}
pub(super) fn solids(s:&Site,w:&mut World){
 if index(s).is_none(){return}
 let p=origin(s);
 // The real planter/kerb edges protect furniture and the pedestrian
 // area. Front opening is guarded by the building's own walls.
 w.walls(p.xz(),vec2(PLAZA_X,0.),vec2(0.,PLAZA_HALF_Z));
 for x in [-53.,53.]{
    w.walls(s.center+vec2(x,-45.),vec2(2.5,0.),vec2(0.,3.0));
 }
}
pub(super) fn fixtures(s:&Site,list:&mut Vec<Vec3>){
 if index(s).is_none(){return}
 let p=origin(s);
 for x in [-12.,0.,12.]{
    list.push(p+vec3(x,4.6,-11.5));
    list.push(p+vec3(x,4.2,12.7));
 }
 for x in [-24.,24.] {list.push(p+vec3(x,5.1,-16.));}
}
fn panel(m:&mut Mesh,p:Vec3,u:Vec3,v:Vec3,col:u32){
 m.quad(p-u-v,p+u-v,p+u+v,p-u+v,col);
}
fn box_(m:&mut Mesh,p:Vec3,dx:f32,dy:f32,dz:f32,c:u32){m.block(p,vec3(dx,dy,dz),c)}
fn bar(m:&mut Mesh,a:Vec3,b:Vec3,r:f32,c:u32,lod:u8){
 if a.distance_squared(b)<1e-6{return}
 // Embedded tubes terminate inside their adjoining members: capless,
 // smoothly shaded tubes avoid thousands of hidden triangles.
 let axis=(b-a).normalize_or_zero();
 let u=axis.cross(if axis.y.abs()>0.93{X}else{Y}).normalize_or_zero();
 let v=axis.cross(u);
 let steps=if lod==2{7}else{4};
 for i in 0..steps{
   let at=|k|{let q=TAU*k as f32/steps as f32;u*q.cos()+v*q.sin()};
   let q=at(i);let w=at(i+1);
   m.smooth([a+r*q,a+r*w,b+r*w,b+r*q],[q,w,w,q],c);
 }
}
fn rounded(w:f32,d:f32,r:f32,steps:i32)->Vec<Vec2>{
 let mut points=Vec::new();
 for (j,(sx,sz)) in [(1.,1.),(-1.,1.),(-1.,-1.),(1.,-1.)].into_iter().enumerate() {
  for k in 0..=steps {
   let a=(j as f32+k as f32/steps as f32)*TAU/4.;
   points.push(vec2(sx*(w/2.-r)+r*a.cos(),sz*(d/2.-r)+r*a.sin()));
  }
 }
 points
}
fn slab(m:&mut Mesh,p:Vec3,outline:&[Vec2],bottom:f32,top:f32,col:u32,face:u32){
 for i in 0..outline.len(){
   let a=outline[i];let b=outline[(i+1)%outline.len()];
   let lo=p+lift(a,bottom);let hi=p+lift(b,bottom);
   m.quad(hi,lo,lo+Y*(top-bottom),hi+Y*(top-bottom),col);
   m.tri(p+Y*top,p+lift(b,top),p+lift(a,top),face);
   m.tri(p+Y*bottom,p+lift(a,bottom),p+lift(b,bottom),face);
 }
}
fn label(m:&mut Mesh,p:Vec3,axis:Vec3,text:&str,size:f32,col:u32){
 let left=-(text.chars().count() as f32*6.-1.)*size*0.5;
 for (i,ch) in text.chars().enumerate(){
  for (row,bits) in warehouse::glyph(ch).into_iter().enumerate(){
   let mut x=0;while x<5{
    if bits&(1<<(4-x))==0{x+=1;continue}
    let a=x;while x<5&&bits&(1<<(4-x))!=0{x+=1}
    let center=left+(i as f32*6.+(a+x) as f32*0.5)*size;
    panel(m,p+axis*center+Y*((3.-row as f32)*size),axis*((x-a) as f32*size*0.5),Y*(size*0.47),col);
   }
  }
 }
}
fn chair(m:&mut Mesh,p:Vec3,f:Vec3,col:u32,lod:u8){
 let t=Y.cross(f);
 let seat=p+Y*0.46;
 m.obb(seat,t*0.53,Y*0.115,f*0.53,col);
 for side in [-1.,1.]{for end in [-1.,1.]{
  bar(m,p+t*(0.23*side)+f*(0.22*end),seat+t*0.19*side+f*0.19*end,0.023,DARK,lod);
 }}
 let back=seat-f*0.24;
 m.obb(back+Y*0.29-f*0.034,t*0.52,Y*0.43,f*0.09,col);
 for side in [-1.,1.]{bar(m,back+t*(0.21*side),back+t*(0.21*side)+Y*0.50-f*0.07,0.023,DARK,lod);}
}
fn table(m:&mut Mesh,p:Vec3,style:usize,lod:u8,inside:bool){
 let top=p+Y*0.76;
 let base_col=if inside{INSIDE|0xc9ad84}else{WOOD|0xac8258};
 m.pipe(p+Y*0.035,p+Y*0.073,0.29,0.28,DARK,if lod==2{14}else{8});
 m.pipe(p+Y*0.07,top,0.064,0.052,DARK,if lod==2{7}else{5});
 m.pipe(top,top+Y*0.07,0.65,0.64,base_col,if lod==2{18}else{10});
 for k in 0..4{
  let a=TAU*k as f32/4.+if style%2==0{0.}else{TAU/8.};
  let f=vec3(a.cos(),0.,a.sin());
  if lod==2||k%2==0{chair(m,p+f*0.97,-f,if inside{INSIDE|0xab987a}else{FABRIC|PALETTES[style].2},lod);}
  if lod==2 {
    let q=top+Y*0.084+f*0.33;
    m.pipe(q,q+Y*0.018,0.112,0.104,STONE|0xeeeae1,10);
    if k%2==0{m.pipe(q+f*0.18,q+f*0.18+Y*0.10,0.037,0.043,GLASS,6);}
  }
 }
 if lod==2{
   m.pipe(top+Y*0.07,top+Y*0.22,0.07,0.055,DARK,8);
   m.pipe(top+Y*0.22,top+Y*0.28,0.075,0.056,WARM,10);
 }
}
fn umbrella(m:&mut Mesh,p:Vec3,style:usize,lod:u8){
 let c=p+Y*3.02;let n=if lod==2{14}else{8};
 bar(m,p,c,0.041,WOOD|0xb69b76,lod);
 let edge=p+Y*2.47;
 for i in 0..n{
   let a=TAU*i as f32/n as f32;let b=TAU*(i+1)as f32/n as f32;
   let u=vec3(a.cos(),0.,a.sin());let v=vec3(b.cos(),0.,b.sin());
   let col=FABRIC|tint(PALETTES[style].0,if i%2==0{0.99}else{0.91});
   m.tri(c,edge+u*1.85,edge+v*1.85,col);
   m.quad(edge+u*1.85,edge+v*1.85,edge+v*1.81-Y*0.14,edge+u*1.81-Y*0.14,col);
   if lod==2{bar(m,c-Y*0.045,edge+u*1.83-Y*0.04,0.017,DARK,lod);}
 }
}
fn planter(m:&mut Mesh,p:Vec3,_style:usize,lod:u8){
 m.pipe(p+Y*0.015,p+Y*0.63,0.46,0.61,STONE|0x98948b,if lod==2{14}else{7});
 m.pipe(p+Y*0.63,p+Y*0.65,0.55,0.55,INSIDE|0x4e4237,if lod==2{12}else{6});
 let n=if lod==2{5}else{3};
 for i in 0..n{
   let a=TAU*i as f32/n as f32;
   let q=p+vec3(a.cos()*0.31,0.75+(i%3) as f32*0.15,a.sin()*0.31);
   m.oval(q,vec3(0.38,0.39,0.35), (126<<24)|tint(0x577a43,0.88+0.06*(i%4) as f32),if lod==2{7}else{5});
 }
}
fn railing(m:&mut Mesh,p:Vec3,u:Vec3,n:Vec3,len:f32,lod:u8){
 let pieces=(len/2.15).ceil() as usize;
 for i in 0..pieces{
   let a=p+u*(len*i as f32/pieces as f32-len/2.);
   let b=p+u*(len*(i+1)as f32/pieces as f32-len/2.);
   if lod==2{
    panel(m,(a+b)/2.+Y*0.66,(b-a)*0.46,Y*0.51,GLASS);
    bar(m,a+Y*0.12,a+Y*1.22,0.036,DARK,lod);
   }
   bar(m,a+Y*1.23,b+Y*1.23,0.045,GOLD,lod);
   box_(m,a+n*0.03+Y*0.075,0.14,0.13,0.14,DARK);
 }
}
pub(super) fn build(s:&Site,lod:u8,m:&mut Mesh){
 let Some(style)=index(s)else{return};
 let o=origin(s);let (stone,wood,_cloth)=PALETTES[style];
 let wall=STONE|stone;let timber=WOOD|wood;
 let floor=PAVERS|0xd5c6b1;
 // Low paver podium (no extra road decal); its real kerb is the car barrier.
 slab(m,o,&rounded(PLAZA_X*2.,PLAZA_HALF_Z*2.,1.2,if lod==2{4}else{2}),0.015,0.18,CURB,floor);
 let p=o-Z*3.;let w=if style==1{27.}else if style==3{24.}else{29.};
 let d=if style==3{15.5}else{14.};
 let h=if style==1{4.6}else if style==3{5.9}else{5.1};
 let radius=if style==2{2.2}else if style==0{0.8}else if style==3{1.5}else{0.34};
 let outline=rounded(w,d,radius,if lod==2{5}else{2});
 let roof=rounded(w+3.6,d+3.8,radius+0.65,if lod==2{6}else{2});
 slab(m,p,&outline,0.18,0.43,wall,WOOD|wood);
 slab(m,p,&roof,h,h+0.36,wall,STONE|tint(stone,0.88));
 slab(m,p,&roof,h-0.14,h, DARK,DARK);
 if lod==0{
    // Continuous reflective glazing for the skyline; skip furniture entirely.
    slab(m,p,&outline,0.45,h-0.13,(129<<24)|0x647f8b,(129<<24)|0x647f8b);
    return
 }
 // Real glass panes, mullions and open interior. No opaque box behind glass.
 for i in 0..outline.len(){
   let a=p+lift(outline[i],0.);let b=p+lift(outline[(i+1)%outline.len()],0.);
   let u=(b-a).normalize();let len=a.distance(b);let count=(len/2.45).ceil().max(1.) as i32;
   for k in 0..count{
    let l=a.lerp(b,k as f32/count as f32);let r=a.lerp(b,(k+1) as f32/count as f32);
    let mid=(l+r)/2.;let span=r.distance(l);
    // Rear service wall is solid only across one portion; everything else has depth.
    let service=(mid.z-p.z)>d*0.47&&(mid.x-p.x)< -w*0.16;
    if service{m.obb(mid+Y*((h+0.43)*0.5),u*span,Y*(h-0.43),Y.cross(u)*0.19,wall);}
    else {
      let col=GLASS;
      panel(m,mid+Y*((h+0.48)*0.5),u*(span*0.5-0.045).max(0.025),Y*((h-0.48)*0.5-0.04),col);
      if lod==2&&span>1.0{panel(m,mid+Y*0.69,u*(span*0.5-0.05),Y*0.027,GOLD);}
    }
    bar(m,l+Y*0.44,l+Y*(h-0.14),if lod==2{0.036}else{0.055},DARK,lod);
   }
   bar(m,a+Y*0.43,b+Y*0.43,0.06,DARK,lod);
 }
 // Architecture varies: Lumen has emphatic metal fascia, Terra a timber
 // screen, Marea rounded roof and Aura high floating glass ribbon.
 let front=p-Z*(d/2.+0.12);
 let banner=p-Z*(d/2.+1.94)+Y*(h+0.16);
 box_(m,banner,10.1,0.83,0.18,if style==1{timber}else{DARK});
 label(m,banner-Z*0.10,-X,NAMES[style],0.111,WARM);
 // A real glazed entry with recessed pedestrian doorway, pull handles,
 // double leaf frame and a contrasting stone threshold.
 let door=front+Y*0.44;
 for x in [-1.45,0.,1.45]{
    box_(m,door+X*x+Y*1.48,0.074,2.96,0.085,DARK);
 }
 box_(m,door+Y*2.98,2.99,0.09,0.18,DARK);
 box_(m,door-Z*0.23,3.3,0.065,0.51,STONE|0xaaa9a1);
 for x in [-0.13,0.13]{
    bar(m,door+X*x-Z*0.11+Y*1.19,door+X*x-Z*0.11+Y*1.62,0.021,GOLD,lod);
 }
 if style==1||style==3{
    for k in -7..=7{
      let at=p+X*(k as f32*1.77)+Z*(d*0.5+0.42);
      box_(m,at+Y*(h*0.52),0.14,h-0.75,0.26,timber);
    }
 }
 if style==0||style==2{
    for x in [-w*0.34,w*0.34]{
      let c=p+X*x-Z*(d*0.5+1.31);
      m.pipe(c+Y*0.18,c+Y*(h-0.14),0.13,0.11,GOLD,if lod==2{14}else{7});
    }
 }
 // Actual timber canopy over the waterfront terrace, with recessed warm
 // fixtures and modular 3D louvres. Rear half opens toward the landscape.
 let terrace=o+Z*13.;
 for x in [-12.,12.]{
    for z in [-5.,5.]{
       let q=terrace+X*x+Z*z;
       box_(m,q+Y*2.19,0.16,4.02,0.16,DARK);
    }
 }
 for z in [-5.,5.] {box_(m,terrace+Y*4.16+Z*z,24.5,0.25,0.20,DARK);}
 for x in [-12.,12.] {box_(m,terrace+Y*4.16+X*x,0.20,0.25,10.3,DARK);}
 let count=if lod==2{26}else{13};
 for i in 0..count{
    let x=-11.8+23.6*i as f32/(count-1) as f32;
    box_(m,terrace+vec3(x,4.19,0.),0.17,0.19,10.1,timber);
 }
 for x in [-11.,0.,11.]{
    box_(m,terrace+vec3(x,4.02,-1.),0.23,0.08,0.48,WARM);
    box_(m,p+vec3(x*0.82,h-0.22,-4.),0.36,0.12,0.68,WARM);
 }
 // Warm interior, separate kitchen wall, bar, backlit display and pendants.
 box_(m,p+vec3(-8.,1.02,4.8),8.1,1.24,1.26,INSIDE|wood);
 box_(m,p+vec3(-8.,1.69,4.8),8.3,0.10,1.48,STONE|0xe7e2d5);
 box_(m,p+vec3(-8.,2.03,6.26),8.4,3.32,0.27,INSIDE|0x51463a);
 for y in [1.9,2.5,3.1]{
   box_(m,p+vec3(-8.,y,5.92),8.0,0.085,0.5,INSIDE|0xab8a69);
   if lod==2{
    for j in 0..10{
     let q=p+vec3(-11.6+j as f32*0.76,y+0.08,5.87);
     m.pipe(q,q+Y*0.27,0.062,0.054,INSIDE|[0x6e8b74,0xd9b775,0x6f3830][j%3],6);
    }
   }
 }
 for x in [-9.,-3.,3.,9.] {
   for z in [-3.,1.4]{
      if lod==2||z<0.{table(m,p+vec3(x,0.43,z),style,lod,true);}
   }
   let q=p+vec3(x,h-0.2,-2.5);
   bar(m,q,q-Y*0.87,0.018,DARK,lod);
   m.pipe(q-Y*0.90,q-Y*0.58,0.24,0.09,if style==1{timber}else{GOLD},if lod==2{14}else{8});
   m.pipe(q-Y*0.94,q-Y*0.9,0.18,0.18,WARM,10);
 }
 // Terrace dining: cloth seats, round tables and folded/pitched sun shades.
 for x in [-9.,-3.,3.,9.]{
   let q=terrace+vec3(x,0.18,0.);
   table(m,q,style,lod,false);
 }
 for x in [-19.,19.]{
   for z in [-1.,8.]{
    let q=o+vec3(x,0.18,z);
    table(m,q,style,lod,false);
    umbrella(m,q+X*1.48,style,lod);
   }
 }
 if lod==2{
   railing(m,terrace+Z*8.+Y*0.18,X,Z,24.,lod);
   for x in [-23.,23.]{
     for z in [-17.,-7.,15.]{
       planter(m,o+vec3(x,0.18,z),style,lod);
     }
   }
   for x in [-10.4,10.4]{
      let q=o+vec3(x,0.18,-15.3);
      // Low sculptural stone planter with a timber bench edge.
      slab(m,q,&rounded(7.4,1.62,0.56,4),0.,0.48,STONE|stone,STONE|stone);
      let soil=rounded(6.9,1.14,0.40,3);
      slab(m,q,&soil,0.48,0.51,INSIDE|0x514139,INSIDE|0x514139);
      for k in [-1.9,0.,1.9] {
        m.oval(q+vec3(k,0.83,0.),vec3(0.58,0.53,0.48),(126<<24)|0x577b47,9);
      }
      box_(m,q-Z*0.78+Y*0.49,7.1,0.11,0.40,timber);
   }
   // Clearly marked pedestrian plaza boundary: low curb and spaced bollards.
   for x in [-24.,-18.,-12.,12.,18.,24.]{
     let q=o+vec3(x,0.18,-21.6);
     m.pipe(q,q+Y*0.92,0.08,0.065,DARK,10);
     m.pipe(q+Y*0.69,q+Y*0.77,0.085,0.085,WARM,10);
   }
 }
 // Two low lights illuminating the approach and parking bays.
 for x in [-24.,24.]{
   let q=o+vec3(x,0.18,-16.);
   bar(m,q,q+Y*4.92,0.06,DARK,lod);
   box_(m,q+Y*4.94,0.68,0.10,0.32,WARM);
 }
 // Six unoccupied visitor bays directly opposite the entrance.
 // Thin paint follows the existing physical pavement; planters outside
 // the manoeuvring area have independent edge collisions.
 let center=lift(s.center,6.);
 if lod==2{
   for k in -3..3{
      let x=(k as f32+0.5)*3.12;
      let q=center+vec3(x,0.023,-14.);
      let accent=(128<<24)|0xb9d3cd;
      panel(m,q+Z*2.54,X*1.38,-Z*0.085,accent);
      for side in [-1.,1.]{panel(m,q+X*side*1.43,X*0.044,-Z*2.54,accent);}
      panel(m,q-Z*2.40,X*0.48,-Z*0.055,MARK);
   }
   for x in [-53.,53.]{
      let q=center+vec3(x,0.,-45.);
      slab(m,q,&rounded(5.,6.,0.45,3),0.012,0.32,CURB,STONE|0xa89f8b);
      for z in [-1.75,0.,1.75]{planter(m,q+vec3(0.,0.32,z),style,lod);}
   }
   for x in [-24.3,24.3]{
      let q=o+vec3(x,0.18,-20.7);
      box_(m,q+Y*1.0,0.10,1.97,0.10,DARK);
      box_(m,q+Y*1.85,0.65,0.65,0.085,DARK);
      // A recognisable parking P, in raised high-contrast enamel strokes.
      let r=q+Y*1.85-Z*0.052;
      panel(m,r-X*0.09,Y*0.22,X*0.044,WARM);
      panel(m,r+Y*0.19,X*0.14,Y*0.038,WARM);
      panel(m,r+Y*0.015,X*0.14,Y*0.038,WARM);
      panel(m,r+X*0.13+Y*0.10,Y*0.09,X*0.035,WARM);
   }
 }
 // Directional pedestrian entrance markings, flush with the asphalt.
 for x in -4..=4{
    panel(m,o+vec3(x as f32*0.60,0.024,-26.),X*0.16,-Z*1.25,MARK);
 }
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test] fn four_distinct_hospitality_plots_have_glazing_and_lods(){
   for (i,&(x,z)) in ADDRESSES.iter().enumerate(){
      let s=super::super::site(x,z);
      assert_eq!(s.district,District::Parking);
      assert_eq!(index(&s),Some(i));
      let mut lights=vec![];fixtures(&s,&mut lights);assert_eq!(lights.len(),8);
      let near=super::super::sector(((z+7)*14+x+7)as usize,2);
      let mid=super::super::sector(((z+7)*14+x+7)as usize,1);
      let far=super::super::sector(((z+7)*14+x+7)as usize,0);
      let count=|m:&Mesh,k:u8|m.0.iter().filter(|v|v.c[3]==k).count();
      assert!(count(&near,170)>100&&count(&near,213)>100&&count(&near,210)>100);
      assert!(count(&mid,170)>0&&count(&far,170)==0);
      for tri in near.0.chunks_exact(3){assert!(tri.iter().all(|v|v.p.iter().all(|v|v.is_finite())));}
      eprintln!("Restaurant {} near/middle/far: {}/{}/{}",NAMES[i],near.0.len(),mid.0.len(),far.0.len());
      let mut own=Mesh::default();build(&s,2,&mut own);
      eprintln!("Restaurant alone {} vertices",own.0.len());
      assert!(own.0.len()<90000&&near.0.len()<135000&&mid.0.len()<45000&&far.0.len()<9000);
      assert!(street::parking(&s).iter().all(|p|{let v=p.pos-s.center;!blocked_bay(&s,v.x,v.y)&&!guest_bay(&s,v.x,v.y)}));
   }
 }
 #[test] fn all_four_guest_bays_can_be_entered_and_stopped_with_real_car(){
   use crate::physics::{Car,Input,DT};
   let w=World::new();
   for i in 0..4{
     let s=address_for(i);
     let start=s.center+vec2(1.56,0.);
     let target=s.center+vec2(1.56,-14.);
     let mut c=Car::on_surface(&w,start,0.);
     let mut peak=0f32;
     for _ in 0..(25./DT)as usize{
        let remaining=(c.pos.y-target.y).max(0.);
        let speed=(remaining*2.6).sqrt().clamp(0.,4.5);
        let err=speed-c.speed();
        let stop=remaining<0.45;
        c.step(&w,Input{gas:if stop{0.}else{(err*0.37+0.03).clamp(0.,0.55)},brake:if stop{1.}else{(-err*0.24).clamp(0.,0.85)},..Default::default()});
        peak=peak.max(c.impact);
        if stop&&c.speed()<0.15{break;}
     }
     eprintln!("{} guest parking: distance {:.2}m speed {:.2}m/s impact {:.3}",NAMES[i],c.pos.distance(target),c.speed(),peak);
     assert!(peak<0.06&&c.pos.distance(target)<0.85&&c.speed()<0.30,"parking {} {:?}",i,c.pos);
   }
 }
 #[test] fn restaurant_parking_drivable_and_no_blocked_through_lane(){
   let w=World::new();
   for i in 0..4{
      let s=address_for(i);
      for x in -68..=68{
        let p=s.center+vec2(x as f32,0.);
        assert!((w.ground(p)-6.).abs()<0.01);
        for b in w.barriers(p){
          let ab=b.b-b.a;let t=((p-b.a).dot(ab)/ab.length_squared().max(0.00001)).clamp(0.,1.);
          assert!(p.distance(b.a+ab*t)>2.+b.radius,"blocked aisle {i} {p:?}");
        }
      }
      for x in [-40.,40.]{
        for z in [-31.,-14.,14.,31.]{
          assert!(!blocked_bay(&s,x,z));
          assert!((w.ground(s.center+vec2(x,z))-6.).abs()<0.01);
        }
      }
   }
 }
}
