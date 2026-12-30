// Nordvik: isolated northern climate sector, in metres. No global winter
// replacement of the original islands. Shared contact and rendered terrain.
use glam::{vec2,Vec2};
use crate::{road::{smooth,World},terrain::Surface};
pub const BRIDGE_ROUTE:usize=19;
pub const FIRST_ROUTE:usize=20;
pub const CENTER:Vec2=Vec2::new(3470.,980.);
pub const PIN:Vec2=Vec2::new(3040.,980.);
pub const LAKE:Vec2=Vec2::new(3480.,985.);
pub const ORIGIN:Vec2=Vec2::new(2820.,355.);
pub const NX:usize=421;
pub const NZ:usize=391;
pub const STEP:f32=3.;
pub const BRIDGE:&[(f32,f32)]=&[(1770.,205.),(1825.,240.),(1910.,365.),(2050.,540.),(2215.,650.),(2380.,645.),(2530.,705.),(2685.,830.),(2830.,935.),(2950.,980.),(3040.,980.)];
pub const OUTER:&[(f32,f32)]=&[(3040.,980.),(3070.,822.),(3210.,690.),(3410.,605.),(3630.,650.),(3800.,772.),(3865.,935.),(3830.,1105.),(3730.,1230.),(3540.,1325.),(3320.,1320.),(3130.,1195.)];
pub const RIDGE:&[(f32,f32)]=&[(3210.,690.),(3245.,775.),(3350.,812.),(3475.,776.),(3610.,795.),(3720.,850.),(3865.,935.)];
pub const LAKE_ACCESS:&[(f32,f32)]=&[(3040.,980.),(3150.,995.),(3290.,970.),(3385.,985.),(3480.,985.),(3600.,985.),(3695.,975.),(3830.,1105.)];
pub const FOREST:&[(f32,f32)]=&[(3130.,1195.),(3230.,1152.),(3330.,1155.),(3460.,1198.),(3580.,1150.),(3680.,1185.),(3730.,1230.)];
pub const SLALOM:&[(f32,f32)]=&[(3410.,605.),(3400.,698.),(3475.,776.),(3460.,875.),(3480.,985.),(3460.,1090.),(3460.,1198.),(3540.,1325.)];
pub const EAST:&[(f32,f32)]=&[(3630.,650.),(3660.,748.),(3720.,850.),(3695.,975.),(3680.,1185.)];
pub fn grid(p:usize)->Vec2{ORIGIN+vec2((p%NX)as f32,(p/NX)as f32)*STEP}
pub fn contains(p:Vec2)->bool{p.cmpge(ORIGIN).all()&&p.cmple(grid(NX*NZ-1)).all()}
pub fn climate(p:Vec2)->f32{smooth((p.x-2450.)/530.)}
pub fn radius(p:Vec2)->f32{
 let v=(p-CENTER)/vec2(535.,455.);
 v.length()+0.025*(p.x*0.034+p.y*0.025).sin()+0.022*(p.x*0.018-p.y*0.042).cos()
}
pub fn lake_radius(p:Vec2)->f32{((p-LAKE)/vec2(100.,76.)).length()+0.025*(p.x*0.09+p.y*0.08).sin()}
pub fn grade(p:Vec2)->f32{
 let shoulder=smooth((p.x-3015.)/230.);
 let hill=16.+shoulder*(18.+9.*(p.x*0.009+p.y*0.008).sin()+7.*(p.x*0.006-p.y*0.016).cos()
   +3.2*(p.x*0.021+p.y*0.011).sin()
   +25.*(-((p.x-3650.)/170.).powi(2)-((p.y-730.)/155.).powi(2)).exp());
 let pool=1.-smooth((lake_radius(p)-0.83)/0.85);
 hill+(20.-hill)*pool
}
pub fn route_height(route:usize,p:Vec2)->f32{
 if route==BRIDGE_ROUTE{
   let a=crate::taiga::grade(vec2(1770.,205.));
   let h=a+(22.-a)*smooth((p.x-1770.)/240.);
   let h=h+7.*smooth((p.x-2100.)/170.)-7.*smooth((p.x-2450.)/200.);
   h+(grade(PIN)-h)*smooth((p.x-2880.)/160.)
 }else {grade(p)}
}
pub fn half_width(route:usize,x:f32)->f32{
 if route==BRIDGE_ROUTE{6.25+4.75*smooth((x-1770.)/70.)*(1.-smooth((x-2900.)/140.))}
 else if route==23||route==25{4.8}else{6.5}
}
pub fn natural(p:Vec2)->f32{
 let r=radius(p);
 let lake=1.-smooth((lake_radius(p)-0.80)/0.27);
 let irregular=2.1*(p.x*0.045+p.y*0.062).sin()+1.3*(p.x*0.071-p.y*0.054).cos();
 let ridge=6.*(p.x*0.028+p.y*0.024).sin().abs();
 let h=grade(p)+(irregular+ridge)*(1.-lake);
 let shore=smooth((r-0.84)/0.23);
 (h*(1.-shore)-6.*shore)*(1.-lake)+20.*lake
}
#[derive(Clone,Copy,Debug)]
pub struct Cover{pub powder:f32,pub packed:f32,pub ice:f32,pub track:f32,pub cold:f32}
pub fn cover(w:&World,p:Vec2,d:f32)->Cover{
 let cold=climate(p);
 let mut road=0.;let mut track=0.;let mut narrow=0.;
 if d<18. {
   let q=w.nearest(p);
   if q.route>=BRIDGE_ROUTE{
     let width=half_width(q.route,p.x);
     road=1.-smooth((d-width+1.0)/2.8);
     let lateral=(p-q.pos).dot(crate::road::right(q.dir)).abs();
     let lanes=if q.route==BRIDGE_ROUTE { [2.0,4.5,7.0,9.5] } else { [1.1,3.1,1.1,3.1] };
     let near=lanes.iter().map(|x|(lateral-x).abs()).fold(10.,f32::min);
     track=(1.-smooth(near/0.48))*road;
     narrow=if q.route==23||q.route==25 {0.38}else{0.};
   }
 }
 let lake=(1.-smooth((lake_radius(p)-0.77)/0.25))*if p.x>2950.{1.}else{0.};
 let patch=0.5+0.5*(p.x*0.056+p.y*0.043).sin()*(p.y*0.072-p.x*0.031).cos();
 let crust=smooth((patch-0.64)/0.28)*road*(0.36+0.27*track);
 let ice=(lake*(0.83+0.17*patch)+(1.-lake)*crust)*cold;
 let packed=road*(0.63+0.26*track-narrow)*(1.-lake)*cold;
 let powder=(1.-road*(0.79+0.17*track))*(1.-lake)*cold;
 let scale=cold/(powder+packed+ice).max(cold).max(0.00001);
 Cover{powder:powder*scale,packed:packed*scale,ice:ice*scale,track,cold}
}
pub fn surface(w:&World,p:Vec2,d:f32)->Surface{
 let c=cover(w,p,d);
 Surface::winter(c.powder,c.packed,c.ice,c.cold,w.wet)
}
pub fn ground_height(w:&World,p:Vec2,d:f32)->f32{
 let h=natural(p);
 if d<20.{
   let q=w.nearest(p);
   if q.route==BRIDGE_ROUTE && p.x<2945. {return h.min(-2.);}
   if q.route>=BRIDGE_ROUTE {
      let width=half_width(q.route,p.x);
      let e=smooth((d-width+0.8)/9.);
      let c=cover(w,p,d);
      let rut=-0.035*c.track;
      let drift=0.18*smooth((d-width+1.2)/2.0)*(1.-smooth((d-width-2.0)/3.0));
      return (q.height+rut)*(1.-e)+h*e+drift;
   }
 }
 h
}
