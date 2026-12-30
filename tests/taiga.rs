use glam::{vec2,Vec2,Vec3,Vec3Swizzles};
use veyra::{Game,scenery,road::{World,heading,forward},physics::{Car,Input},taiga as t};
#[test]
fn taiga_roads_connected_shaped_and_drivable(){
 let w=World::new();let mut length=0.;let mut grades=[0f32;9];
 for (id,path) in w.paths.iter().enumerate().take(19).skip(10){
  for v in path {
   assert!(w.drive_bounds(v.xz())&&w.terrain(v.xz())>3.,"route {id} at {v}");
   assert!(w.road_distance(v.xz())<0.03);
  }
  for s in path.windows(2){
   let n=s[0].distance(s[1]);length+=n;
   let g=(s[1].y-s[0].y).abs()/s[0].xz().distance(s[1].xz()).max(0.01);
   grades[id-10]=grades[id-10].max(g);
  }
  for endpoint in [path.first().unwrap(),path.last().unwrap()]{
   assert!(w.paths.iter().enumerate().any(|(j,r)|j!=id&&r.iter().any(|q|q.distance(*endpoint)<0.04)),"route {id} endpoint {endpoint} height mismatch");
  }
 }
 eprintln!("Taiga road length {length:.1}m; max grades {grades:?}");
 assert!(length>4000.);
 assert!(grades.iter().all(|&g|g<0.28));
 assert!(w.ground(t::LAKE)<0.);
 assert!(w.ground(vec2(1450.,80.))>w.ground(t::QUARRY_PIN)+16.);
 for x in [875.,910.,955.,995.,1020.]{
  let p=vec2(x,175.);assert!(w.ground(p)< -1.&&w.terrain(p)>8.);
 }
}
#[test]
fn taiga_quarry_materials_real_mesh_and_dense_forest_clearance(){
 let mut w=World::new();let map=scenery::build(&mut w);
 let mut roots=0;let mut faces=0;let mut rock=0;
 for tri in map.tiles.iter().zip(&map.blocks).filter(|(tile,_)|tile.lod==0||tile.lod==3).flat_map(|(_,m)|m.0.chunks_exact(3)){
  let a=Vec3::from(tri[0].p);if a.x<1060.{continue}
  if [90,91].contains(&tri[0].c[3]) {
   let p=(a+Vec3::from(tri[1].p)+Vec3::from(tri[2].p))/3.;
   assert!((w.ground(p.xz())-p.y).abs()<0.002);faces+=1;
   rock+=usize::from(tri[0].c[3]==90);
  }
 }
 for z in (-120..560).step_by(24){for x in (1080..1870).step_by(24){
  let p=vec2(x as f32,z as f32);
  for o in w.nearby(p){if o.center.distance(p)<12.&&t::forest_allowed(o.center)&&o.radius<0.65{
   roots+=1;assert!(w.road_distance(o.center)>5.0);
  }}
 }}
 eprintln!("quarry faces {rock}, taiga terrain {faces}, forest obstacle samples {roots}; map verts {}",map.count);
 eprintln!("Actual taiga trees: {}",w.taiga_tree_count);assert!(w.taiga_tree_count>2500&&roots>850&&faces>70000&&rock>5000);
}
fn drive(w:&World,course:&[Vec2],target_speed:f32)->(Car,f32,usize){
 let mut c=Car::on_surface(w,course[0],heading((course[1]-course[0]).normalize()));let mut seg:usize=0;let mut peak=0f32;
 for _ in 0..120*260{
  let mut best=f32::MAX;
  for j in seg.saturating_sub(1)..(seg+12).min(course.len()-1){
   let v=course[j+1]-course[j];let f=((c.pos-course[j]).dot(v)/v.length_squared()).clamp(0.,1.);
   let d=c.pos.distance_squared(course[j]+v*f);
   if d<best{seg=j;best=d;}
  }
  let mut j=seg+1;let mut remaining=4.+c.speed()*0.65;
  let mut target=course[j];
  while j<course.len()-1{
   let d=course[j+1]-course[j];if remaining<d.length(){target=course[j]+d.normalize()*remaining;break;}
   remaining-=d.length();j+=1;target=course[j];
  }
  let f=forward(c.yaw);let e=(target-c.pos).normalize_or_zero();let steer=(f.perp_dot(e)*2.15-c.spin*0.16).clamp(-1.,1.);
  let err=target_speed-c.speed();
  c.step(w,Input{gas:(0.12+err*0.18).clamp(0.,0.65),brake:(-err*0.16).clamp(0.,0.60),steer,..Default::default()});
  peak=peak.max(c.impact);
  assert!(c.pos.is_finite()&&c.ride.height.is_finite()&&w.terrain(c.pos)>2.0, "course departure {:?}, seg {seg}",c.pos);
  if c.pos.distance(*course.last().unwrap())<5. && seg>course.len()-5{break}
 }
 (c,peak,seg)
}
#[test]
fn bridge_and_quarry_haul_road_under_actual_power(){
 let mut w=World::new();let _=scenery::build(&mut w);
 for wet in [false,true]{
  w.wet=wet;
  let bridge=w.paths[10].iter().map(|x|x.xz()).collect::<Vec<_>>();
  let (c,peak,seg)=drive(&w,&bridge,if wet{13.}else{18.});
  eprintln!("bridge wet {wet} end {:?} seg {seg}/{} impact {peak:.4}",c.pos,bridge.len());
  assert!(c.pos.distance(*bridge.last().unwrap())<6.&&peak<0.02);
  let route=w.paths[13].iter().map(|x|x.xz()).collect::<Vec<_>>();
  let (c,peak,seg)=drive(&w,&route,if wet{5.4}else{7.});
  eprintln!("quarry wet {wet} end {:?} seg {seg}/{} impact {peak:.4}",c.pos,route.len());
  assert!(c.pos.distance(*route.last().unwrap())<6.&&peak<0.06);
 }
}
#[test]
fn map_fast_travel_into_new_island(){
 let mut g=Game::new();
 g.key(12,true);g.touch(1,190.,480.,true);g.touch(1,190.,480.,false);
 assert!(g.car.pos.distance(t::PIN)<0.1);
 g.key(12,false);g.key(12,true);g.touch(1,190.,537.,true);g.touch(1,190.,537.,false);
 assert!(g.car.pos.distance(t::QUARRY_PIN)<0.1);
}
#[test]
fn forest_loop_and_bridge_guardrail(){
 let mut w=World::new();let _=scenery::build(&mut w);
 let looped=w.paths[11].iter().map(|p|p.xz()).collect::<Vec<_>>();
 let (car,peak,seg)=drive(&w,&looped,12.5);
 eprintln!("forest full circuit end {:?}, segment {seg}/{}, peak {peak:.4}",car.pos,looped.len());
 assert!(seg>looped.len()-8&&car.pos.distance(looped[0])<9.&&peak<0.05);
 for s in [-1.,1.]{
  let mut car=Car::on_surface(&w,vec2(950.,175.+s*1.5),heading(Vec2::Y*s));
  car.vel=Vec2::Y*s*26.;let mut peak=0f32;
  for _ in 0..140{
   car.step(&w,Input::default());peak=peak.max(car.impact);
   assert!(car.pos.is_finite()&&car.ride.height>8.&&car.ride.height<19.&&car.pos.y>168.&&car.pos.y<182.);
  }
  assert!(peak>0.01);
 }
}
#[test]
fn quarry_has_offroad_grit_and_wet_traction(){
 let mut w=World::new();
 let p=(0..50).flat_map(|z|(0..70).map(move|x|vec2(1419.+x as f32,210.+z as f32))).find(|p|t::pit_radius(*p)<0.53&&t::lake_radius(*p)>1.2&&w.road_distance(*p)>7.&&w.terrain(*p)>4.).unwrap();
 let dry=w.surface_at(p,w.road_distance(p));
 w.wet=true;let wet=w.surface_at(p,w.road_distance(p));
 assert!(dry.soil>0.6&&dry.loose>0.4&&dry.dust>0.25&&wet.rolling>dry.rolling&&wet.rain>0.0);
}
#[test]
fn quarry_cut_geology_is_local_and_routes_stay_protected(){
 let mut steep=0;let mut maxdelta=0f32;
 for z in (40..385).step_by(2){for x in (1254..1645).step_by(2){
  let p=vec2(x as f32,z as f32);let g=t::geology(p);let q=t::pit_radius(p);
  assert!(g.displacement.is_finite()&&(0. ..=1.).contains(&g.moisture));
  if q>=1.17{assert_eq!(g.displacement,0.);}
  maxdelta=maxdelta.max(g.displacement.abs());
  if q<1.02&&q>0.40{
   let dx=t::natural(p+Vec2::X*0.5)-t::natural(p-Vec2::X*0.5);
   let dz=t::natural(p+Vec2::Y*0.5)-t::natural(p-Vec2::Y*0.5);
   if vec2(dx,dz).length()>1.0{steep+=1;}
  }
 }}
 let w=World::new();
 for (p,span,h) in t::STOCKPILES{
  assert!(t::stockpile(p)>h*0.88);
  assert!(w.road_distance(p)>span.max_element()+8.0,"pile near road {p}");
  let max_slope=(w.ground(p)-w.ground(p+Vec2::X*span.x)).abs();
  assert!(max_slope>h*0.35,"stockpile not represented in ground {p}");
 }
 eprintln!("new quarry facets {steep}, max geological adjustment {maxdelta:.3}m");
 assert!(steep>200&&maxdelta>2.&&maxdelta<7.0);
}
#[test]
fn quarry_angular_fragments_are_grounded_and_excavator_stays_offroad(){
 let mut w=World::new();let mesh=scenery::build(&mut w);
 let machine=w.quarry_machine.expect("excavator should be placed on a valid bench");
 assert!(w.road_distance(machine)>10.&&t::slope(&w,machine)<0.18);
 let mut n=0;let mut min=0f32;let mut max=0f32;
 for v in mesh.blocks.iter().flat_map(|m|m.0.iter()).filter(|v|v.c[3]==95){
  let p=Vec3::from(v.p);let q=p.xz();let h=p.y-w.ground(q);min=min.min(h);max=max.max(h);
  assert!(t::pit_radius(q)<1.14&&w.road_distance(q)>5.6&&h<1.7&&h> -0.5,"quarry fragment bounds {p} height offset {h}");
  n+=1;
 }
 eprintln!("quarry fragments {} triangles, offset [{min:.3},{max:.3}], tracked machine {machine}",n/3);
 assert!(n>35000&&n<500000&&min< -0.01&&max>0.50);
}
