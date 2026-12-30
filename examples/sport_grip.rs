// Deterministic open-loop full-pedal corner and release. Physics, not a phone benchmark.
#[allow(dead_code)]
#[path = "../tests/support/maneuvers.rs"] mod maneuvers;
use veyra::{physics::{Input,DT},road::World};
fn main(){
 for wet in [false,true] {
  let w=World::flat_test_track(wet);
  for speed in [25.,40.,60.,90.,120.,160.] {
   for gas in [0.,1.] {
    let mut c=maneuvers::rolling(&w,speed,true);
    let(mut peak,mut skid,mut g,mut steer,mut over,mut mean,mut n)=(0f32,0f32,0f32,0f32,0f32,0f32,0.);
    for i in 0..600 {
      let cmd=if i<60 {Input{gas,..Default::default()}}else if i<420 {Input{gas,steer:1.,..Default::default()}}else{Input{..Default::default()}};
      c.step(&w,cmd);
      if i>=60 && i<420{
       let a=c.slide.abs().to_degrees();peak=peak.max(a);skid=skid.max(c.skid);g=g.max(c.accel.x.abs()/9.81);steer=steer.max(c.steer.abs().to_degrees());over+=(a>10.)as u8 as f32*DT;mean+=a;n+=1.;
      }
    }
    println!("wet={wet} start={speed:3.0} gas={gas} peak={peak:5.2} mean={:5.2} drift_s={over:4.2} skid={skid:.2} g={g:.2} lock={steer:5.2} end={:5.1} recovery={:.2}",mean/n,c.speed()*3.6,c.slide.abs().to_degrees());
   }
  }
 }
}
