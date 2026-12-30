// The second expansion is a separately shaped island. Metres, deterministic.
// The quarry is a cut within its own coastal heightfield, not a decorative mesh.
use glam::{Vec2, vec2};
use crate::road::smooth;
pub const CENTER:Vec2=Vec2::new(1450.,210.);
pub const QUARRY:Vec2=Vec2::new(1450.,210.);
pub const LAKE:Vec2=Vec2::new(1467.,243.);
pub const PIN:Vec2=Vec2::new(1100.,175.);
pub const QUARRY_PIN:Vec2=Vec2::new(1432.,203.);
pub const BRIDGE_ROUTE:usize=10;
pub const BRIDGE_START:f32=855.;
pub const BRIDGE_END:f32=1055.;
pub const BRIDGE_Z:f32=175.;
pub const BRIDGE:&[(f32,f32)]=&[(817.,182.),(839.,179.),(855.,175.),(905.,175.),(970.,175.),(1020.,175.),(1055.,175.),(1100.,175.)];
pub const OUTER:&[(f32,f32)]=&[(1100.,175.),(1130.,90.),(1230.,15.),(1350.,-50.),(1510.,-44.),(1660.,0.),(1760.,82.),(1770.,205.),(1725.,315.),(1655.,415.),(1510.,465.),(1370.,466.),(1230.,398.),(1130.,318.)];
pub const WEST:&[(f32,f32)]=&[(1230.,15.),(1260.,82.),(1280.,133.),(1290.,215.),(1275.,298.),(1230.,398.)];
// A broad haul road descends around the excavated perimeter. Each height is
// graded along distance instead of inheriting the steep quarry bench faces.
pub const RAMP:&[(f32,f32)]=&[(1290.,215.),(1320.,187.),(1346.,143.),(1399.,114.),(1468.,111.),(1528.,136.),(1570.,183.),(1570.,245.),(1522.,291.),(1454.,303.),(1394.,279.),(1368.,238.),(1390.,205.),(1432.,203.)];
pub const FLOOR:&[(f32,f32)]=&[(1432.,203.),(1479.,201.),(1507.,221.),(1507.,267.),(1480.,285.),(1437.,277.),(1412.,252.),(1410.,223.)];
pub const EAST:&[(f32,f32)]=&[(1660.,0.),(1632.,85.),(1658.,160.),(1650.,235.),(1622.,335.),(1655.,415.)];
pub const COAST:&[(f32,f32)]=&[(1130.,90.),(1090.,135.),(1080.,225.),(1110.,267.),(1130.,318.)];
pub const NORTH:&[(f32,f32)]=&[(1350.,-50.),(1365.,21.),(1445.,51.),(1530.,40.),(1660.,0.)];
pub const SOUTH:&[(f32,f32)]=&[(1230.,398.),(1310.,372.),(1435.,392.),(1535.,370.),(1655.,415.)];
pub fn radius(p:Vec2)->f32 {
 let q=(p-CENTER)/vec2(460.,382.);
 q.length()+0.022*(p.x*0.053+p.y*0.021).sin()+0.014*(p.y*0.069-p.x*0.031).cos()
}
pub fn pit_radius(p:Vec2)->f32{
 let q=(p-QUARRY)/vec2(167.,135.);
 q.length()+0.021*(p.x*0.082+p.y*0.049).sin()+0.018*(p.y*0.087-p.x*0.037).cos()
}
pub fn lake_radius(p:Vec2)->f32{((p-LAKE)/vec2(25.,23.)).length()+0.045*(p.x*0.39+p.y*0.21).sin()}
pub fn bridge_span(p:Vec2)->bool{(BRIDGE_START..=BRIDGE_END).contains(&p.x)&&(p.y-BRIDGE_Z).abs()<25.}
fn forest_elevation(p:Vec2)->f32 {
 let west=smooth((p.x-1055.)/280.);
 let ridge=8.4*(p.x*0.007+p.y*0.005).sin()+5.3*(p.x*0.010-p.y*0.013).cos()+2.6*(p.x*0.027+p.y*0.022).sin();
 let knoll=15.*(-((p.x-1690.)/165.).powi(2)-((p.y-77.)/177.).powi(2)).exp();
 12.0+west*(27.+ridge+knoll)+3.7*(p.y*0.016).sin()*smooth((p.x-1090.)/105.)
}
pub fn grade(p:Vec2)->f32 {
 let x=p.x;
 if x<1055. {
   // 200m suspended crossing and smooth touchdown on the wooded shore.
   let deck=10.3+3.2*smooth((x-855.)/73.)-1.5*smooth((x-980.)/75.);
   return deck;
 }
 let r=pit_radius(p);
 let h=forest_elevation(p);
 let quarry=9.+10.*smooth((r-0.44)/0.095)+9.*smooth((r-0.66)/0.092)+9.*smooth((r-0.85)/0.102);
 let surface=quarry+(h-quarry)*smooth((r-0.98)/0.30);
 surface+(12.-surface)*(1.-smooth((x-1108.)/180.))
}
pub fn ramp_height(p:Vec2)->f32{
 let start=grade(vec2(1290.,215.));
 let end=grade(QUARRY_PIN);
 let heights=[start,start-2.0,start-5.0,start-8.4,start-11.7,start-15.0,start-18.2,start-21.4,start-24.0,start-26.0,start-27.3,start-27.7,end+1.6,end];
 let mut best=f32::MAX; let mut y=start;
 for (i,s) in RAMP.windows(2).enumerate(){
   let a=vec2(s[0].0,s[0].1);let b=vec2(s[1].0,s[1].1);let d=b-a;
   let t=((p-a).dot(d)/d.length_squared()).clamp(0.,1.);
   let dist=p.distance_squared(a+d*t);
   if dist<best{best=dist;y=heights[i]+(heights[i+1]-heights[i])*smooth(t);}
 }
 y
}
fn west_height(p:Vec2)->f32 {
 let mut closest=f32::MAX;let mut y=grade(p);
 for s in WEST.windows(2){
   let a=vec2(s[0].0,s[0].1);let b=vec2(s[1].0,s[1].1);let d=b-a;
   let t=((p-a).dot(d)/d.length_squared()).clamp(0.,1.);
   let dist=p.distance_squared(a+d*t);
   if dist<closest{closest=dist;y=grade(a)+(grade(b)-grade(a))*smooth(t);}
 }
 y
}
pub fn sample_height(route:usize,p:Vec2)->f32{
 if route==12{west_height(p)}else if route==13{ramp_height(p)}else if route==14{grade(QUARRY_PIN)}else{grade(p)}
}
pub fn natural(p:Vec2)->f32 {
 let r=radius(p);let q=pit_radius(p);
 let relief=(p.x*0.143+p.y*0.091).sin()*(p.x*0.094-p.y*0.127).cos();
 let pit=if q<1.12 {0.5*relief+0.35*(p.x*0.35+p.y*0.32).sin()}else{1.55*relief};
 let lake=1.-smooth((lake_radius(p)-0.68)/0.42);
 let land=grade(p)+pit-12.6*lake;
 let sea=smooth((r-0.84)/0.19);
 land*(1.-sea)-6.*sea
}
pub fn quarry_weight(p:Vec2)->f32{1.-smooth((pit_radius(p)-0.95)/0.22)}
pub fn forest_allowed(p:Vec2)->bool{radius(p)<0.88&&pit_radius(p)>1.12&&p.x>1080.}
pub fn profile_route(route:usize,p:Vec2,old:f32)->f32{
 if route<=10 && p.x<855.{return old+(grade(p)-old)*smooth((p.x-817.)/38.);}
 sample_height(route,p)
}
pub fn lower_surface(p:Vec2)->f32{(0.80+0.2*(p.x*0.046+p.y*0.061).sin())*quarry_weight(p)}
// One common gradient for slope checks, planting and terrain validation.
pub fn slope(w:&crate::road::World,p:Vec2)->f32 {
 let dx=w.ground(p+Vec2::X)-w.ground(p-Vec2::X);
 let dz=w.ground(p+Vec2::Y)-w.ground(p-Vec2::Y);
 vec2(dx,dz).length()*0.5
}
