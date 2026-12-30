// Taiga - designed as a drivable environment: collision-backed trunks, rocks,
// bridge barriers, cleared tracks and quarry berms. All geometry original.
use super::*;
use crate::taiga as t;
const CEMENT:u32=(92<<24)|0x9ca7a8;
const STEEL:u32=(48<<24)|0x51616a;
const RUST:u32=(48<<24)|0x775d49;
const WARNING:u32=0xd39b43;
// Original welded-box tied arch. The existing road strip/deck and collision
// rails are supplied by russian::bridge_segment; do not duplicate these.
// The arch thrust is closed by the longitudinal tension ties, not the
// approach piers. All tall structure is beyond the existing edge barrier.
fn bridge(b:&mut Builder,w:&mut World){
 const START:f32=855.; const END:f32=1055.;
 const SPRING_W:f32=871.; const SPRING_E:f32=1039.;
 const SPAN:f32=SPRING_E-SPRING_W; const Z0:f32=175.;
 const EDGE:f32=7.87; // steel projects beyond the concrete fascia
 const PAINT:u32=(93<<24)|0x6f959f;
 const JOINT:u32=(93<<24)|0x55717b;
 const TIE:u32=(93<<24)|0x5a747e;
 const CABLE:u32=(93<<24)|0xa5b1b5;
 const BEARING:u32=(93<<24)|0x41494c;
 const GALV:u32=(93<<24)|0x9aa5a6;
 const N:usize=56;
 let deck=|x:f32|road_y(vec2(x,Z0));
 let axis=|x:f32,s:f32|vec3(x,deck(x)-1.22,Z0+s*EDGE);
 let arch=|x:f32,s:f32| {
  let f=((x-SPRING_W)/SPAN).clamp(0.,1.);
  axis(x,s)+Y*(0.22+4.*f*(1.-f)*33.0)
 };
 // Full-depth, octagonal welded box cross-sections. Identical ring at
 // segment boundaries avoids cap overlap, sharp elbows or cracked seams.
 let section=|p:Vec3,tangent:Vec3,width:f32,height:f32| {
  let n=vec3(-tangent.y,tangent.x,0.).normalize();
  let h=height*0.5;let q=width*0.5; let c=0.095;
  [(h-c,-q),(h,-q+c),(h,q-c),(h-c,q),(-h+c,q),(-h,q-c),(-h,-q+c),(-h+c,-q)]
   .map(|(yy,zz)|p+n*yy+Z*zz)
 };
 let sweep=|m:&mut Mesh,p:[Vec3;8],q:[Vec3;8],col:u32|{
  for i in 0..8{let j=(i+1)%8;
   m.quad(p[i],p[j],q[j],q[i],col);
  }
 };
 let tangent=|x:f32,s:f32,curve:bool| {
  if curve{(arch(x+0.05,s)-arch(x-0.05,s)).normalize()}
  else{(axis(x+0.05,s)-axis(x-0.05,s)).normalize()}
 };
 // Concrete river piers at true main-span bearings, no false midspan
 // columns in the navigable channel. Caps transfer load to both bearings;
 // tapered shafts, plinth, waterline stain and a steel bearing stack.
 for x in [SPRING_W,SPRING_E]{
  let y=deck(x);let cap=y-3.12;
  let m=b.here(vec3(x,y,Z0),false);
  m.block(vec3(x,cap-0.38,Z0),vec3(4.4,1.55,17.25),CEMENT);
  for z in [-5.2,5.2]{
   let p=vec3(x,0.,Z0+z);
   m.pipe(p-Y*6.8,p+Y*(cap-0.9),1.60,1.15,CEMENT,12);
   m.pipe(p-Y*1.0,p+Y*0.34,1.39,1.36,(92<<24)|0x717e7c,12);
   m.block(p-Y*5.85,vec3(4.20,1.15,4.2),CEMENT);
  }
  for s in [-1.,1.] {
   let p=axis(x,s);
   m.block(vec3(x,cap+0.53,p.z),vec3(2.25,0.30,2.0),CEMENT);
   m.block(vec3(x,cap+0.83,p.z),vec3(1.73,0.28,1.46),BEARING);
   m.pipe(vec3(x,cap+0.96,p.z),vec3(x,cap+1.26,p.z),0.60,0.60,GALV,16);
   m.block(vec3(x,cap+1.34,p.z),vec3(1.67,0.22,1.23),BEARING);
   // Wide arch spring box transfers compression and tension through
   // the end diaphragm without protruding into the traffic corridor.
   m.block(p+Y*0.12,vec3(2.6,1.55,1.32),JOINT);
   for k in [-1.,1.] {m.block(p+X*k*0.86+Y*0.12,vec3(0.16,1.68,1.40),PAINT);}
  }
 }
 // Continuous side steel ties below the deck. Cross-beams connect both
 // ties to the supported deck; approaches use shorter girder spans.
 for s in [-1.,1.] {
  let tie_ring=|x:f32|section(axis(x,s),tangent(x,s,false),0.76,1.30);
  for j in 0..100 {
   let x=START+(END-START)*j as f32/100.;
   let q=START+(END-START)*(j+1)as f32/100.;
   let m=b.here(axis((x+q)*0.5,s),false);
   sweep(m,tie_ring(x),tie_ring(q),TIE);
  }
  let rib_ring=|x:f32|{
   let f=(x-SPRING_W)/SPAN;
   let depth=1.33+0.30*(2.*f-1.).abs();
   section(arch(x,s),tangent(x,s,true),1.04,depth)
  };
  for j in 0..N{
   let x=SPRING_W+SPAN*j as f32/N as f32;
   let q=SPRING_W+SPAN*(j+1)as f32/N as f32;
   let m=b.here(arch((x+q)*0.5,s),false);
   sweep(m,rib_ring(x),rib_ring(q),PAINT);
   if j%4==0&&j>0 {
    let p=arch(x,s);let n=tangent(x,s,true);
    // Raised transverse welded-section collar, kept at panel stations.
    let d=1.52+0.30*(2.*(x-SPRING_W)/SPAN-1.).abs();
    sweep(m,section(p-n*0.07,n,1.10,d),section(p+n*0.07,n,1.10,d),JOINT);
   }
  }
  // Vertical steel tension hangers at 7 m floor-beam stations.
  for j in 1..24 {
   let x=SPRING_W+7.*j as f32;let foot=axis(x,s)+Y*0.52;let top=arch(x,s)-Y*0.51;
   let m=b.here((foot+top)*0.5,false);
   m.pipe(foot,top,0.079,0.079,CABLE,8);
   for (p,dir) in [(foot,1.),(top,-1.)]{
    m.pipe(p,p+Y*dir*0.68,0.15,0.105,GALV,8);
    // Clevis ears + transverse pin, fixed to structural end diaphragm.
    for z in [-0.135,0.135]{
     m.block(p+Z*z+Y*dir*0.16,vec3(0.40,0.52,0.09),JOINT);
    }
    m.pipe(p-Z*0.25+Y*dir*0.17,p+Z*0.25+Y*dir*0.17,0.095,0.095,GALV,8);
   }
   let m=b.here(foot,true);
   for dx in [-0.27,0.27]{for dz in [-0.23,0.23] {
    m.pipe(foot+vec3(dx,-0.01,dz),foot+vec3(dx,0.075,dz),0.055,0.055,GALV,6);
   }}
  }
 }
 for j in 0..25 {
  let x=SPRING_W+7.*j as f32;
  let y=deck(x)-1.55;let p=vec3(x,y,Z0);
  let m=b.here(p,false);
  // Welded transverse I-beam: separate flanges and web without coplanar
  // surfaces; each extends into the tie rather than ending unsupported.
  m.block(p+Y*0.42,vec3(0.52,0.16,15.74),TIE);
  m.block(p,vec3(0.19,0.69,15.74),JOINT);
  m.block(p-Y*0.42,vec3(0.62,0.16,15.74),PAINT);
  for s in [-1.,1.]{
   m.block(p+Z*s*7.37,vec3(0.61,1.0,0.11),JOINT);
  }
 }
 // Three under-deck longitudinal stringers. Sweep their profile, matching
 // the actual vertical road grade at every joint, no asphalt intersection.
 for s in [-3.8,0.,3.8]{
  for j in 0..50{
   let x=START+4.*j as f32;let q=x+4.;
   let p=vec3(x,deck(x)-1.32,Z0+s);let r=vec3(q,deck(q)-1.32,Z0+s);
   let m=b.here((p+r)*0.5,false);
   m.beam(p,r,0.62,0.69,TIE);
  }
 }
 // High wind frame / K-bracing. Lowest portal lies above ~8 m; every
 // diaphragm and diagonal is well above vehicle and truck headroom.
 for j in 0..9{
  let x=SPRING_W+18.+16.5*j as f32;
  let p=arch(x,-1.);let q=arch(x,1.);
  let m=b.here((p+q)*0.5,false);
  m.beam(p,q,0.74,0.82,PAINT);
  if j<8 {
   let u=arch(x+16.5,-1.);let v=arch(x+16.5,1.);
   let c=(p+q+u+v)*0.25;
   for a in [p,q,u,v]{
    m.pipe(a,c,0.135,0.135,JOINT,6);
   }
   m.block(c,vec3(0.65,0.22,0.65),JOINT);
  }
  for a in [p,q]{m.block(a,vec3(1.00,0.98,1.16),JOINT);}
 }
 // Tapered street lights staggered between hanger stations. Low-profile
 // lamp heads contain actual emissive undersides; poles live BEHIND rails.
 for (j,x) in [863.,884.,905.,926.,947.,968.,989.,1010.,1023.,1050.].into_iter().enumerate(){
  let s=if j%2==0{-1.}else{1.};
  let p=vec3(x,deck(x)+0.09,Z0+s*7.44);
  let m=b.here(p,false);
  m.block(p+Y*0.075,vec3(0.32,0.15,0.31),GALV);
  m.pipe(p+Y*0.14,p+Y*5.8,0.10,0.055,STEEL,8);
  m.pipe(p+Y*5.8,p+Y*6.6-Z*s*1.10,0.055,0.045,0x566167,8);
  let h=p+Y*6.6-Z*s*1.32;
  m.block(h+Y*0.07,vec3(0.32,0.15,0.74),0x4d585d);
  m.block(h-Y*0.023,vec3(0.25,0.035,0.54),HEAD|0xffecc4);
  w.lamps.push(h-Y*0.12);
 }
 // Expansion joints are integrated in the asphalt material in world.frag.
 // Do not place narrow coplanar metal planes on top of the highway.
 // Bank abutments, stepped retaining wings and maintenance catwalk
 // edge markers. Tops stop at the deck soffit; no change to drivable grade.
 for (x,dir) in [(856.2,-1.),(1053.8,1.)]{
  let y=deck(x);let c=vec3(x,y-0.95,Z0);let m=b.here(c,false);
  let base=w.ground(vec2(x,Z0)).min(y-6.0)-0.9;
  let h=c.y-base;
  m.block(vec3(x,base+h*0.5,Z0),vec3(3.40,h,16.16),CEMENT);
  m.block(c-Y*0.42,vec3(4.0,0.56,16.5),(24<<24)|0xb3b9b4);
  for s in [-1.,1.]{
   let p=vec3(x,deck(x)+0.13,Z0+s*7.44);
   m.block(p+Y*0.40,vec3(0.38,0.8,0.26),0x474f52);
   m.block(p-X*dir*0.203+Y*0.54,vec3(0.025,0.23,0.19),HEAD|0xffb43e);
   let a=vec3(x+dir*0.2,y-2.8,Z0+s*7.62);
   let q=vec3(x+dir*4.2,y-2.8,Z0+s*10.05);
   m.beam(a,q,0.6,3.1,CEMENT);
  }
 }
 // Small approach and pier navigation reflectors outside collision rails.
 for x in [SPRING_W,SPRING_E]{
  for s in [-1.,1.]{
   let p=vec3(x,deck(x)-2.34,Z0+s*8.30);
   let m=b.here(p,false);
   m.block(p,vec3(0.45,0.34,0.17),0x495254);
   m.block(p+Z*s*0.10,vec3(0.30,0.18,0.035),HEAD|if s>0.{0x6acb94}else{0xff6a52});
  }
 }
}

fn tree_simple(b:&mut Builder,w:&mut World,p:Vec2,rng:&mut Rng){
 let spruce=rng.next_f()<0.47;let h=if spruce{rng.range(11.8,20.5)}else{rng.range(14.5,23.5)};
 let root=lift(p,w.ground(p)-0.27);let m=b.here(root,false);
 let rad=rng.range(0.19,0.35);let lean=lift(forward(rng.range(0.,TAU)),0.)*rng.range(0.,0.6);
 let top=root+Y*h+lean;
 // 3D taper plus layered alpha-tested conifer branches, not opaque cones.
 m.pipe(root,top,rad,0.032,(36<<24)|0x725946,5);
 let col=(33<<24)|tint(if spruce{0x47623d}else{0x526f3c},rng.range(0.68,1.14));let rot=rng.range(0.,TAU);
 for j in 0..if spruce{8}else{6}{
  let f=j as f32/if spruce{7.}else{5.};let c=root+Y*h*(if spruce{0.14+0.79*f}else{0.33+0.60*f})+lean*f;
  flora::spray(m,c,h*(0.20-0.14*f)*rng.range(0.82,1.12),h*(0.16-0.085*f),rot+j as f32*1.36,tint(col,0.78+f*0.29));
 }
 w.post(p,rad,Material::Wood);
}
fn forest(b:&mut Builder,w:&mut World){
 let mut rng=Rng(0x84d1a4);
 // Jittered regular cells avoid unrealistically uniform planting and cap
 // density. Clearing masks guarantee usable road shoulders and quarry.
 for iz in -21..75{
  for ix in 130..236{
   let p=vec2(ix as f32*8.15,iz as f32*8.15)+vec2(rng.range(-3.75,3.75),rng.range(-3.75,3.75));
   if !t::forest_allowed(p)||w.ground(p)<3.0||t::slope(w,p)>0.86{continue;}
   let dist=w.plant_clearance(p,w.road_distance(p));
   if dist<9.0||w.nearby(p).iter().any(|o|p.distance(o.center)<o.radius+1.95){continue;}
   let density=(0.70+0.21*(p.x*0.025+p.y*0.033).sin()*(p.y*0.027-p.x*0.021).cos()).clamp(0.45,0.94);
   if dist>14.&&rng.next_f()>density{continue;}
   let roll=rng.next_f();
   if roll<0.18{let species=if roll<0.085{2}else{0};let size=rng.range(1.13,1.47);flora::tree_scaled(b,w,p,species,size,&mut rng)}
   else{tree_simple(b,w,p,&mut rng);}
   w.taiga_tree_count+=1;
  }
 }
 // Shrubs, forest litter, small mossy rocks, logs and stumps are local detail.
 for _ in 0..4600{
  let p=vec2(rng.range(1060.,1850.),rng.range(-145.,565.));
  if !t::forest_allowed(p)||w.road_distance(p)>52.||w.plant_clearance(p,w.road_distance(p))<8.3||w.ground(p)<3.||t::slope(w,p)>0.9{continue;}
  if w.nearby(p).iter().any(|o|p.distance(o.center)<o.radius+1.1){continue;}
  let root=lift(p,w.ground(p));let m=b.here(root,true);let r=rng.next_f();
  if r<0.12{
   let len=rng.range(1.5,4.5);let ax=lift(forward(rng.range(0.,TAU)),0.);
   let q=p+ax.xz()*len; if w.plant_clearance(q,w.road_distance(q))<8.8{continue;}
   let end=lift(q,w.ground(q)+0.24);let at=root+Y*0.23;
   m.pipe(at,end,0.22,0.14,(36<<24)|0x735d48,7);
   m.pipe(end-ax*0.02,end+ax*0.024,0.14,0.14,0xb09b76,7);
   w.barrier(p,q,0.18,Material::Wood);
  }else if r<0.30{
   let size=rng.range(0.35,0.88);
   m.oval(root-Y*0.10,vec3(1.1,0.67,0.83)*size,ROCK|0x6b7165,6);
   if size>0.65{w.post(p,size*0.66,Material::Rock);}
  }else{
   let size=rng.range(0.50,1.45);let theta=rng.range(0.,TAU);
   flora::spray(m,root+Y*size*0.5,size,size*0.62,theta,(35<<24)|tint(0x71834a,rng.range(0.68,1.15)));
  }
 }
}
fn excavator(b:&mut Builder,w:&mut World){
 // Find an actual level bench to place an original tracked excavator.
 let mut at=None;let mut dist=f32::MAX;
 for z in (130..300).step_by(4){for x in (1370..1580).step_by(4){
   let p=vec2(x as f32,z as f32);let d=w.road_distance(p);
   if t::pit_radius(p)>0.95||t::lake_radius(p)<1.45||d<10.5||d>24.||t::slope(w,p)>0.17||w.ground(p)<3. {continue;}
   if w.nearby(p).iter().any(|o|p.distance(o.center)<o.radius+4.6){continue;}
   let score=p.distance_squared(vec2(1515.,254.));
   if score<dist{dist=score;at=Some(p);}
 }}
 let Some(p)=at else{return};
 let root=lift(p,w.ground(p)+0.27);let m=b.here(root,false);
 let yellow=(48<<24)|0xc6a044;let dark=0x33393a;let track=0x3a4242;let glass=(52<<24)|0x79919a;
 // Independent steel caterpillars, sprockets, rollers and individual tread pads.
 for s in [-1.,1.]{
  let tr=root+X*s*1.17;
  m.block(tr+Y*0.42,vec3(0.78,0.64,4.28),track);
  for j in 0..12{
   let z=-1.96+j as f32*0.356;
   for yy in [0.105,0.76]{
    m.block(tr+vec3(0.,yy,z),vec3(0.96,0.10,0.31),tint(track,if j%2==0{1.17}else{0.89}));
   }
  }
  for z in [-1.63,-0.98,-0.32,0.32,0.98,1.63]{
   let roller=tr+Y*0.43+Z*z;
   m.pipe(roller-X*0.37,roller+X*0.37,if z.abs()>1.5{0.40}else{0.29},if z.abs()>1.5{0.40}else{0.29},0x454b4b,12);
   m.pipe(roller+X*s*0.4,roller+X*s*0.48,0.14,0.14,0x838a87,8);
  }
 }
 m.block(root+Y*0.80,vec3(2.30,0.32,2.68),dark);
 m.pipe(root+Y*0.95,root+Y*1.25,0.95,0.95,dark,16);
 // Rotating house, engine counterweight, radiator louvres and cabin windows.
 m.block(root+vec3(0.42,1.68,0.59),vec3(1.97,1.03,2.45),yellow);
 m.oval(root+vec3(0.20,1.66,1.65),vec3(1.40,0.63,0.65),yellow,10);
 for j in 0..8{m.block(root+vec3(1.425,1.87,0.03+j as f32*0.19),vec3(0.075,0.25,0.085),dark);}
 let c=root+vec3(-0.86,2.34,-0.75);
 m.block(c,vec3(1.08,2.06,1.65),dark);
 m.block(c+Z*(-0.85)+Y*0.23,vec3(0.96,1.17,0.065),glass);
 m.block(c-X*0.56+Y*0.19,vec3(0.065,1.19,1.45),glass);
 m.block(c+Z*0.85+Y*0.23,vec3(0.95,1.15,0.065),glass);
 m.block(c+Y*1.10,vec3(1.19,0.17,1.75),yellow);
 for y in [-0.72,0.78]{m.block(c-X*0.60+Y*y,vec3(0.08,0.075,1.61),0x282d31);}
 m.block(c-X*0.60,vec3(0.075,1.55,0.068),dark);
 m.pipe(root+vec3(0.8,2.08,1.20),root+vec3(0.8,3.15,1.20),0.066,0.06,0x353c3c,8);
 // Articulated boom, dipper, real cylindrical hydraulic housings and rods.
 let a=root+vec3(0.45,1.55,-0.73);let j=root+vec3(0.45,5.3,-2.48);let k=root+vec3(0.45,2.20,-5.35);
 let beam=|m:&mut Mesh,p:Vec3,q:Vec3,w:f32,depth:f32,col:u32|{
  let d=(q-p).normalize();let s=Vec3::X*w;let n=d.cross(Vec3::X).normalize()*depth;
  m.obb((p+q)*0.5,s,n,q-p,col);
 };
 beam(m,a,j,0.48,0.53,yellow);beam(m,j,k,0.34,0.36,yellow);
 for (p,q) in [(a,j),(j,k)]{m.pipe(p-X*0.29,p+X*0.29,0.25,0.25,dark,10);m.pipe(q-X*0.24,q+X*0.24,0.18,0.18,0x9d8d62,10);}
 for s in [-1.,1.]{
  let begin=a+X*s*0.27+Y*0.14;let end=a.lerp(j,0.67)+X*s*0.27-Z*0.20;
  let split=begin.lerp(end,0.64);m.pipe(begin,split,0.13,0.13,0x7d7858,10);m.pipe(split,end,0.072,0.072,0xbec4be,10);
 }
 let begin=j+Z*0.22;let end=j.lerp(k,0.57)+Z*0.26;
 m.pipe(begin,begin.lerp(end,0.56),0.135,0.135,yellow,10);m.pipe(begin.lerp(end,0.56),end,0.071,0.071,0xc3cbca,10);
 // Curved bucket heel, cutting edge and individual teeth, resting low.
 let bucket=k-Y*1.10;for s in [-1.,1.]{
  let a=bucket+X*s*0.57+Y*0.78+Z*0.35;let b=bucket+X*s*0.57-Y*0.14+Z*0.45;let c=bucket+X*s*0.57-Y*0.24-Z*0.55;
  m.tri(a,b,c,0x5c625e);m.tri(a,c,bucket+X*s*0.57+Y*0.48-Z*0.52,0x565c56);
 }
 m.block(bucket+Y*0.10+Z*0.34,vec3(1.14,0.86,0.14),0x5f665e);
 m.block(bucket-Y*0.18,vec3(1.14,0.15,1.06),0x555b55);
 for i in -2..=2{m.block(bucket+vec3(i as f32*0.22,-0.19,-0.64),vec3(0.16,0.12,0.31),0x7c7f72);}
 // Fully collidable lower machine and bucket exclusion envelope.
 w.walls(p,Vec2::X*1.68,Vec2::Y*2.18);w.reserve(p,2.52);
 w.barrier(p+Vec2::NEG_Y*4.9,p+Vec2::NEG_Y*5.9,0.65,Material::Rock);
}
fn quarry(b:&mut Builder,w:&mut World){
 let mut rng=Rng(0x19ac45);
 // Boulders and scree deliberately avoid the grade of every haul path.
 for _ in 0..4500{
  let p=vec2(rng.range(1275.,1625.),rng.range(58.,361.));
  let q=t::pit_radius(p);let lake=t::lake_radius(p);
  if q>1.12||lake<1.10||w.ground(p)<1.2||w.road_distance(p)<6.6{continue;}
  let grade=t::slope(w,p);let r=rng.next_f();
  if r>0.28+0.7*smooth((grade-0.18)/0.9){continue;}
  let root=lift(p,w.ground(p)-0.17);let size=if r<0.065{rng.range(0.8,2.30)}else{rng.range(0.22,0.63)};
  let col=ROCK|tint([0x897a68,0xb0a593,0x7d776e,0xb0a288][(rng.next_f()*4.) as usize],rng.range(0.72,1.16));
  let m=b.here(root,size<0.8);
  m.oval(root,vec3(1.3,0.83,0.92)*size,col,if size>0.8{8}else{5});
  if size>0.85{w.post(p,size*0.91,Material::Rock);}
 }
 // Abandoned processing area: corrugated shed + hopper, concrete footings,
 // load ramps, guard rails and reflective hazard markers.
 for (p,dim) in [(vec2(1342.,217.),vec3(9.4,4.7,5.8)),(vec2(1550.,305.),vec3(6.4,3.35,4.2))]{
  if w.road_distance(p)<9.0{continue;}
  let h=w.ground(p);let o=lift(p,h);let m=b.here(o,false);
  m.block(o+Y*0.18,vec3(dim.x+0.9,0.42,dim.z+0.8),CEMENT);
  m.block(o+Y*(dim.y*0.5),dim,(39<<24)|0x899190);
  m.block(o+Y*(dim.y+0.13),vec3(dim.x+0.8,0.45,dim.z+0.9),RUST);
  for j in [-1.,0.,1.]{m.block(o+X*dim.x*j*0.27+Z*(dim.z*0.5+0.025)+Y*(dim.y*0.68),vec3(dim.x*0.20,0.88,0.09),(52<<24)|0x74929f);}
  m.block(o+Z*(dim.z*0.5+0.055)+Y*1.05,vec3(1.18,2.1,0.10),0x464f52);
  w.walls(p,Vec2::X*(dim.x*0.5),Vec2::Y*(dim.z*0.5));w.reserve(p,vec2(dim.x,dim.z).length()*0.5);
 }
 // Road-edge guide posts and warning beacons at the entry. They are solid,
 // with enough clearance to the center line for full speed drifting.
 let path=w.paths[13].clone();
 for (j,v) in path.iter().enumerate().step_by(12){
  let d=(path[(j+1).min(path.len()-1)]-path[j.saturating_sub(1)]).xz().normalize_or_zero();
  for s in [-1.,1.]{
   let p=v.xz()+right(d)*s*4.65;
   let o=lift(p,w.ground(p));if t::slope(w,p)>1.25{continue;}
   let m=b.here(o,false);
   m.block(o+Y*0.57,vec3(0.12,1.14,0.12),0xd6d4c3);
   m.block(o+Y*0.88,vec3(0.14,0.20,0.14),0x373c40);
   m.block(o+Y*0.93,vec3(0.15,0.11,0.15),HEAD|WARNING);
   w.post(p,0.075,Material::Post);
  }
 }
}
pub(super) fn build(b:&mut Builder,w:&mut World){bridge(b,w);forest(b,w);excavator(b,w);quarry(b,w);}
