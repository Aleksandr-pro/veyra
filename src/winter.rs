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
pub struct Cover{pub powder:f32,pub packed:f32,pub ice:f32,pub track:f32,pub cold:f32,pub lateral:f32}
pub fn cover(w:&World,p:Vec2,d:f32)->Cover{
 let cold=climate(p);
 let mut road=0.;let mut track=0.;let mut narrow=0.;let mut lateral=12.;
 if d<18. {
   let q=w.nearest(p);
   if q.route>=BRIDGE_ROUTE{
     let width=half_width(q.route,p.x);
     road=1.-smooth((d-width+1.0)/2.8);
     lateral=d.clamp(0.,12.);
     let a=(lateral-1.15).abs();let b=(lateral-3.05).abs();
     let minor=(lateral-4.75).abs();
     track=if q.route==BRIDGE_ROUTE{
        let near=[2.0f32,4.5,7.0,9.5].iter().map(|x|(lateral-x).abs()).fold(10.,f32::min);
        (1.-smooth(near/0.48))*road
     }else{
        ((1.-smooth(a.min(b)/0.48)).max((1.-smooth(minor/0.45))*0.52))*road
     };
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
 Cover{powder:powder*scale,packed:packed*scale,ice:ice*scale,track,cold,lateral}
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
      // The old three-metre grid only represented the mean snow height.
      // Directional ruts, plowed drifts and clumpy verge are now represented
      // at sub-metre scale. Keep the route grade and frozen lake unchanged.
      let lake=smooth((lake_radius(p)-0.95)/0.38);
      let shoreline=smooth((p.x-2950.)/55.);
      let profile=lake*shoreline;
      let rut=-0.025*c.track-0.024*c.track*profile;
      let edge=d-width;
      let wind=0.5+0.5*(p.x*0.38+p.y*0.29).sin()*(p.y*0.49-p.x*0.21).cos();
      let clump=0.5+0.5*(p.x*2.17+p.y*1.89).sin()*(p.y*2.28-p.x*1.48).cos();
      let windrow=smooth((edge+0.70)/1.08)*(1.-smooth((edge-0.72)/2.25));
      let drift=(0.18+profile*(0.18+0.24*wind+0.07*clump))*windrow;
      let crumb=profile*(0.038*clump+0.018*(p.x*3.19-p.y*3.14).sin())*
          smooth((edge+0.6)/1.4)*(1.-smooth((edge-2.2)/3.0));
      // Subtle crown, wide safe shoulders, real shallow rut height.
      let crown=profile*0.035*(1.-smooth(d/width));
      return (q.height+rut+crown)*(1.-e)+h*e+drift+crumb;
   }
 }
 h
}

// Sparse sub-metre road/snow-bank contact field. It replaces coarse
// triangles only around the road, not the whole 1km² island. The rendered
// mesh and physics use the exact same diagonal and heights.
pub const DETAIL_SUB:usize=4;
pub const DETAIL_STEP:f32=STEP/DETAIL_SUB as f32;
const SIDE:usize=DETAIL_SUB+1;
const NIL:u32=u32::MAX;
#[derive(Default)]
pub struct RoadDetail {
    index:Vec<u32>,
    cells:Vec<[f32;SIDE*SIDE]>,
}
impl RoadDetail {
    fn k(i:usize,j:usize)->usize{j*(NX-1)+i}
    pub fn build(w:&World)->Self {
        let mut index=vec![NIL;(NX-1)*(NZ-1)];
        let mut cells=Vec::new();
        // Keep a clean ice arena and the tall bridge independent of road cuts.
        for j in 0..NZ-1 {for i in 0..NX-1 {
            let p=grid(i+j*NX)+Vec2::splat(1.5);
            let d=w.road_distance(p);
            if p.x<2955.||d>14.5||radius(p)>1.04||lake_radius(p)<1.06{continue}
            let q=w.nearest(p);
            if q.route<BRIDGE_ROUTE||d>half_width(q.route,p.x)+4.6{continue}
            index[Self::k(i,j)]=cells.len()as u32;
            cells.push([0.;SIDE*SIDE]);
        }}
        let selected=|i:i32,j:i32|i>=0&&j>=0&&i<(NX-1)as i32&&j<(NZ-1)as i32&&index[Self::k(i as usize,j as usize)]!=NIL;
        for j in 0..NZ-1 {for i in 0..NX-1 {
            let at=index[Self::k(i,j)];if at==NIL{continue;}
            let origin=grid(i+j*NX);
            let a=w.winter_bed[i+j*NX];let b=w.winter_bed[i+(j+1)*NX];
            let c=w.winter_bed[i+1+(j+1)*NX];let d=w.winter_bed[i+1+j*NX];
            let mut cell=[0.;SIDE*SIDE];
            for z in 0..=DETAIL_SUB{for x in 0..=DETAIL_SUB{
                let u=x as f32/DETAIL_SUB as f32;let v=z as f32/DETAIL_SUB as f32;
                // All common edges between fine cells have identical samples.
                // An outer edge is exactly the old coarse linear edge; no T-junction gap.
                let h=if x==0&&z==0{a}else if x==DETAIL_SUB&&z==0{d}
                else if x==0&&z==DETAIL_SUB{b}else if x==DETAIL_SUB&&z==DETAIL_SUB{c}
                else if x==0&&!selected(i as i32-1,j as i32){a+(b-a)*v}
                else if x==DETAIL_SUB&&!selected(i as i32+1,j as i32){d+(c-d)*v}
                else if z==0&&!selected(i as i32,j as i32-1){a+(d-a)*u}
                else if z==DETAIL_SUB&&!selected(i as i32,j as i32+1){b+(c-b)*u}
                else{let p=origin+vec2(x as f32,z as f32)*DETAIL_STEP;ground_height(w,p,w.road_distance(p))};
                cell[z*SIDE+x]=h;
            }}
            cells[at as usize]=cell;
        }}
        Self{index,cells}
    }
    pub fn cell(&self,i:usize,j:usize)->Option<&[f32;SIDE*SIDE]>{
        if i>=NX-1||j>=NZ-1{return None}
        let at=*self.index.get(Self::k(i,j))?;
        self.cells.get(at as usize)
    }
    pub fn len(&self)->usize{self.cells.len()}
    pub fn sample(&self,p:Vec2)->Option<f32>{
        if !contains(p){return None}
        let q=(p-ORIGIN)/STEP;
        let i=(q.x as usize).min(NX-2);let j=(q.y as usize).min(NZ-2);
        let cell=self.cell(i,j)?;
        let local=(q-vec2(i as f32,j as f32))*DETAIL_SUB as f32;
        let x=(local.x as usize).min(DETAIL_SUB-1);let z=(local.y as usize).min(DETAIL_SUB-1);
        let u=local.x-x as f32;let v=local.y-z as f32;let k=x+z*SIDE;
        let a=cell[k];let b=cell[k+SIDE];let c=cell[k+SIDE+1];let d=cell[k+1];
        Some(a*(1.-u.max(v))+c*u.min(v)+b*(v-u).max(0.)+d*(u-v).max(0.))
    }
}
