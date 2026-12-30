// Taiga - designed as a drivable environment: collision-backed trunks, rocks,
// bridge barriers, cleared tracks and quarry berms. All geometry original.
use super::*;
use crate::taiga as t;
const CEMENT:u32=(24<<24)|0x9ca7a8;
const STEEL:u32=(48<<24)|0x51616a;
const RUST:u32=(48<<24)|0x775d49;
const WARNING:u32=0xd39b43;
fn bridge(b:&mut Builder,w:&mut World){
 // Elegant steel tied arch; each arch and hanger is outside the road envelope.
 // Segment batches keep individual member visibility bounded on mobile.
 for x in [861.,902.,1008.,1047.]{
  let y=road_y(vec2(x,175.));
  let m=b.here(vec3(x,y,175.),false);
  for z in [-5.15,5.15]{let p=vec3(x,-6.5,175.+z);
   m.pipe(p,p+Y*(y+5.6),1.42,1.0,CEMENT,10);
  }
  m.block(vec3(x,y-1.6,175.),vec3(3.7,1.6,15.1),CEMENT);
 }
 let a=867.;let d=177.;
 let arch=|x:f32,s:f32|{let f=((x-a)/d).clamp(0.,1.);vec3(x,road_y(vec2(x,175.))+0.8+4.*f*(1.-f)*29.,175.+s*8.4)};
 for s in [-1.,1.]{
  for j in 0..44{
   let x=a+d*j as f32/44.;let n=a+d*(j+1) as f32/44.;
   let p=arch(x,s);let q=arch(n,s);
   let m=b.here(p,false);m.pipe(p,q,0.63,0.63,0x657f85,8);
   if j%3==0{
    let foot=vec3(x,road_y(vec2(x,175.))-0.33,175.+s*7.6);
    m.pipe(foot,p,0.078,0.078,0xb9c8cd,5);
    m.block(foot,vec3(0.4,0.75,0.45),STEEL);
   }
   if j%6==3&&s<0.{
    // Cross bracing high above vehicles, actual spans never enter roadway.
    let r=arch(x,1.);
    m.pipe(p,r,0.27,0.27,0x849aa1,6);
    let n=arch(x+d*3./44.,1.);
    m.pipe(p,n,0.09,0.09,0x849aa1,5);
   }
  }
 }
 for x in (872..1044).step_by(21){
  for s in [-1.,1.]{
   let p=vec3(x as f32,road_y(vec2(x as f32,175.)),175.+s*7.2);
   let head=p+Y*7.-Z*s*1.5;
   let m=b.here(p,false);
   m.pipe(p,p+Y*6.45,0.105,0.055,0x414a50,7);
   m.pipe(p+Y*6.45,head,0.064,0.048,0x414a50,6);
   m.block(head,vec3(0.35,0.13,0.72),HEAD|0xffecc4);w.lamps.push(head-Y*0.1);
  }
 }
 // Abutments, expansion joints, and amber markers at the entrance.
 for x in [856.,1054.]{
  let y=road_y(vec2(x,175.));let c=vec3(x,y-0.62,175.);
  let m=b.here(c,false);m.block(c-Y*2.,vec3(3.4,4.,16.1),CEMENT);
  for dz in [-7.4,7.4]{m.block(c+Y*0.83+Z*dz,vec3(0.36,0.5,0.22),HEAD|0xffbb46);}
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
