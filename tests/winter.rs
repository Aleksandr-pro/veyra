use glam::{Vec2,Vec3,Vec3Swizzles};
use veyra::{physics::{Car,Input,DT,wheel_radius},terrain::Surface,road::{World,forward,heading},scenery,winter as n,Game};
#[test]
fn nordvik_is_offset_connected_and_detail_bounded(){
 let mut w=World::new();
 let map=scenery::build(&mut w);
 let bridge=&w.paths[n::BRIDGE_ROUTE];
 let length: f32=bridge.windows(2).map(|s|s[1].distance(s[0])).sum();
 let winter_len:f32=w.paths[n::FIRST_ROUTE..].iter().flat_map(|p|p.windows(2)).map(|s|s[1].distance(s[0])).sum();
 eprintln!("Nordvik bridge {length:.0}m, roads {winter_len:.0}m, trees {}, source vertices {}",w.winter_tree_count,map.count);
 assert!(length>1400.&&winter_len>3600.&&w.winter_tree_count>1500&&map.count<12_600_000&&w.winter_detail_cells()>6000&&w.winter_detail_cells()<22000);
 assert!(n::PIN.y>850.); // location is diagonally south of the old islands
 for (id,path) in w.paths.iter().enumerate().skip(n::BRIDGE_ROUTE){
  for q in path{
   let p=q.xz();assert!(w.drive_bounds(p)&&w.terrain(p)>2.0,"route {id} at {p}, height {}",w.terrain(p));
   assert!(w.road_distance(p)<0.025);
   assert!((w.terrain(p)-q.y).abs()<0.95,"route {id} point {p} road height {} actual {}",q.y,w.terrain(p));
  }
  for q in [path.first().unwrap(),path.last().unwrap()]{
   assert!(w.paths.iter().enumerate().any(|(j,r)|j!=id&&r.iter().any(|x|x.distance(*q)<0.2)),"route {id} endpoint {q}");
  }
 }
 let mut snow_tris=0;
 let(mut hi,mut low)=(0,0);
 for (tile,b) in map.tiles.iter().zip(&map.blocks){
  if tile.lod==7||tile.lod==11{hi+=tile.count;let other=if tile.lod==7{8}else{12};assert!(map.tiles.iter().any(|t|t.lod==other&&t.lod_center==tile.lod_center));}
  if tile.lod==8||tile.lod==12{low+=tile.count;continue;}
  if tile.lod==9{continue;}
  for tri in b.0.chunks_exact(3){
   if tri[0].c[3]!=100{continue}
   snow_tris+=1;
   assert!(tri.iter().all(|v|v.c[3]==100));
   let p=(Vec3::from(tri[0].p)+Vec3::from(tri[1].p)+Vec3::from(tri[2].p))/3.;
   if p.x>2960.{assert!((w.ground(p.xz())-p.y).abs()<0.005,"snow geometry / contact mismatch {p}");}
  }
 }
 assert!(snow_tris>200000&&low>0&&low<hi/3);
}
fn stop(surface:Surface)->f32{
 let w=World::flat_test_surface(false,surface);
 let mut c=Car::on_surface(&w,Vec2::ZERO,0.);
 let speed=40./3.6;c.vel=Vec2::NEG_Y*speed;
 for (i,a) in c.wheels.iter_mut().enumerate(){a.omega=speed/wheel_radius(i);}
 let mut d=0.;
 for _ in 0..120*25{
  c.step(&w,Input{brake:1.,..Default::default()});d+=c.speed()*DT;
  if c.speed()<0.48{break;}
  assert!(c.pos.is_finite()&&c.ride.height.is_finite());
 }
 d
}
#[test]
fn snow_ice_and_clear_asphalt_have_distinct_braking(){
 let bare=Surface::default();
 let packed=Surface::winter(0.,1.,0.,1.,false);
 let deep=Surface::winter(1.,0.,0.,1.,false);
 let ice=Surface::winter(0.,0.,1.,1.,false);
 let a=stop(bare);let b=stop(packed);let c=stop(deep);let d=stop(ice);
 eprintln!("40 km/h stops: asphalt {a:.2}, packed {b:.2}, powder {c:.2}, ice {d:.2}");
 assert!(b>a*1.8&&c>b*0.85&&d>b*1.65&&d<75.);
 assert!(deep.sinkage(4000.)>packed.sinkage(4000.)*3.&&ice.sinkage(4000.)==0.);
}
#[test]
fn snow_drift_not_asphalt_tire_force(){
 let snow=Surface::winter(0.22,0.70,0.08,1.,false);
 let w=World::flat_test_surface(false,snow);
 let run=|drift:bool|{
  let mut c=Car::on_surface(&w,Vec2::ZERO,0.);let speed=14.;
  c.vel=Vec2::NEG_Y*speed;for(i,w)in c.wheels.iter_mut().enumerate(){w.omega=speed/wheel_radius(i);}
  let mut angle=0f32;
  for i in 0..480{
   c.step(&w,Input{gas:if i<300{0.85}else{0.},steer:if i<120{0.70}else if i<240{-0.35}else{0.},hand:drift&&(65..91).contains(&i),drift,..Default::default()});
   angle=angle.max(c.slide.abs().to_degrees());assert!(c.vel.is_finite());
  }(angle,c.speed(),c.slide.abs().to_degrees())
 };
 let a=run(false);let b=run(true);
 eprintln!("snow sport {a:?}, drift {b:?}");
 assert!(a.0<25.&&b.0>a.0+3.&&b.0<100.);
}
#[test]
fn crossing_to_nordvik_is_physically_drivable(){
 let mut w=World::new();let _map=scenery::build(&mut w);
 let course=w.paths[n::BRIDGE_ROUTE].iter().map(|p|p.xz()).collect::<Vec<_>>();
 let mut c=Car::on_surface(&w,course[0],heading((course[1]-course[0]).normalize()));
 let mut seg=0usize;let mut max_impact=0f32;let mut max_error=0f32;
 for _ in 0..120*180{
  let mut best=f32::MAX;
  for j in seg.saturating_sub(2)..(seg+18).min(course.len()-1){
   let v=course[j+1]-course[j];let f=((c.pos-course[j]).dot(v)/v.length_squared()).clamp(0.,1.);
   let d=c.pos.distance_squared(course[j]+v*f);
   if d<best{seg=j;best=d;}
  }
  max_error=max_error.max(best.sqrt());
  let mut j=seg+1;let mut remaining=5.+c.speed()*0.85;let mut target=course[j];
  while j<course.len()-1{let d=course[j+1]-course[j];if remaining<d.length(){target=course[j]+d.normalize()*remaining;break;}remaining-=d.length();j+=1;target=course[j];}
  let f=forward(c.yaw);let e=(target-c.pos).normalize_or_zero();
  let steer=(f.perp_dot(e)*2.05-c.spin*0.14).clamp(-1.,1.);
  let target_speed=if c.pos.x>2550.{12.}else{18.};
  let error=target_speed-c.speed();
  c.step(&w,Input{gas:(0.12+error*0.14).clamp(0.,0.56),brake:(-error*0.13).clamp(0.,0.65),steer,..Default::default()});
  max_impact=max_impact.max(c.impact);
  assert!(w.terrain(c.pos)>1.5&&c.pos.is_finite(),"departed at {:?} seg {seg}",c.pos);
  if c.pos.distance(*course.last().unwrap())<6.&&seg>course.len()-6{break;}
 }
 eprintln!("crossing end {:?}; seg {seg}/{}; max error {max_error:.2}, impact {max_impact}",c.pos,course.len());
 assert!(c.pos.distance(n::PIN)<8.&&max_error<7.&&max_impact<0.12);
}
#[test]
fn nordvik_fast_travel_works(){
 let mut g=Game::new();g.key(12,true);g.touch(1,190.,594.,true);g.touch(1,190.,594.,false);
 assert!(g.car.pos.distance(n::PIN)<0.1&&!g.paused);
 assert!(g.world.terrain(g.car.pos)>10.);
}
#[test]
fn winter_outer_loop_is_continuous_under_real_power(){
 let mut w=World::new();let _=scenery::build(&mut w);w.wet=true;
 let course=w.paths[n::FIRST_ROUTE].iter().map(|p|p.xz()).collect::<Vec<_>>();
 let mut c=Car::on_surface(&w,course[0],heading((course[1]-course[0]).normalize()));
 let(mut seg,mut peak,mut error_peak)=(0usize,0f32,0f32);
 for _ in 0..120*350{
  let mut best=f32::MAX;
  for j in seg.saturating_sub(2)..(seg+14).min(course.len()-1){
   let v=course[j+1]-course[j];let f=((c.pos-course[j]).dot(v)/v.length_squared()).clamp(0.,1.);
   let d=c.pos.distance_squared(course[j]+v*f);
   if d<best{seg=j;best=d;}
  }
  error_peak=error_peak.max(best.sqrt());
  let mut j=seg+1;let mut rem=4.+c.speed()*0.80;let mut aim=course[j];
  while j<course.len()-1{let d=course[j+1]-course[j];if rem<d.length(){aim=course[j]+d.normalize()*rem;break;}rem-=d.length();j+=1;aim=course[j];}
  let f=forward(c.yaw);let steer=(f.perp_dot((aim-c.pos).normalize_or_zero())*2.35-c.spin*0.18).clamp(-1.,1.);
  let err=10.5-c.speed();
  c.step(&w,Input{gas:(0.13+err*0.18).clamp(0.,0.58),brake:(-err*0.15).clamp(0.,0.60),steer,..Default::default()});
  peak=peak.max(c.impact);
  assert!(w.terrain(c.pos)>2.&&c.pos.is_finite());
  if seg>course.len()-8&&c.pos.distance(course[0])<7.{break}
 }
 eprintln!("winter circuit seg {seg}/{} error {error_peak:.2}m impact {peak:.4}",course.len());
 assert!(seg>course.len()-8&&error_peak<5.5&&peak<0.1);
}


#[test]
fn fine_snow_ruts_and_windrows_are_real_contact_heights(){
 let w=World::new();
 let route=&w.paths[23];
 let mut grooves=0usize;let mut banks=0usize;
 for p in route.iter().step_by(5){
    let q=w.nearest(p.xz());if q.route!=23||n::lake_radius(q.pos)<1.35{continue;}
    let r=veyra::road::right(q.dir);
    for s in [-1.,1.]{
       let rut=q.pos+r*s*1.15;
       let a=q.pos+r*s*0.52;let b=q.pos+r*s*1.85;
       if (w.ground(a)+w.ground(b))*0.5-w.ground(rut)>0.011{grooves+=1;}
       let shoulder=q.pos+r*s*(n::half_width(q.route,q.pos.x)+0.65);
       let inner=q.pos+r*s*(n::half_width(q.route,q.pos.x)-1.10);
       if w.ground(shoulder)-w.ground(inner)>0.09{banks+=1;}
    }
 }
 eprintln!("fine cells {}; surveyed groove samples {grooves}, raised shoulder samples {banks}",w.winter_detail_cells());
 assert!(w.winter_detail_cells()>6000&&grooves>15&&banks>20);
}
