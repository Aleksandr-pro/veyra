//! Coastal visual geography. The familiar collision heightfields and
//! road geometry are never displaced by visual rock relief.
use crate::{mesh::{Mesh,Vertex},road::{self,World,GRID_X,GRID_Z,STEP,lift,smooth}};
use glam::{vec2,vec3,Vec2,Vec3};
use std::f32::consts::TAU;
pub(crate) const SHORE:u32=206<<24;
pub(crate) const STONE:u32=207<<24;
const ISLAND:u32=208<<24;
fn hash(x:i32,z:i32,seed:u32)->u32{
    let mut h=(x as u32).wrapping_mul(0x9e3779b1)^(z as u32).wrapping_mul(0x85ebca77)^seed;
    h^=h>>16;h=h.wrapping_mul(0x7feb352d);h^=h>>15;h=h.wrapping_mul(0x846ca68b);h^(h>>16)
}
fn unit(h:u32)->f32{(h>>8)as f32*(1./16777216.)}
fn noise(p:Vec2,seed:u32)->f32{
    let q=p.floor();let f=p-q;let u=f*f*(Vec2::splat(3.)-2.*f);
    let a=unit(hash(q.x as i32,q.y as i32,seed));
    let b=unit(hash(q.x as i32+1,q.y as i32,seed));
    let c=unit(hash(q.x as i32,q.y as i32+1,seed));
    let d=unit(hash(q.x as i32+1,q.y as i32+1,seed));
    (a+(b-a)*u.x)*(1.-u.y)+(c+(d-c)*u.x)*u.y
}
#[derive(Clone,Copy)]
struct Isle{center:Vec2,r:Vec2,height:f32,twist:f32,seed:u32,n:usize}
const ISLES:[Isle;17]=[
 Isle{center:Vec2::new(-825.,65.),r:Vec2::new(255.,365.),height:171.,twist:-0.34,seed:13,n:36},
 Isle{center:Vec2::new(-1230.,-440.),r:Vec2::new(295.,225.),height:216.,twist:0.58,seed:26,n:32},
 Isle{center:Vec2::new(-770.,725.),r:Vec2::new(249.,255.),height:148.,twist:0.41,seed:71,n:32},
 Isle{center:Vec2::new(-175.,890.),r:Vec2::new(274.,225.),height:136.,twist:0.18,seed:41,n:36},
 Isle{center:Vec2::new(425.,1110.),r:Vec2::new(330.,245.),height:220.,twist:-0.26,seed:87,n:36},
 Isle{center:Vec2::new(1000.,1195.),r:Vec2::new(255.,220.),height:152.,twist:0.48,seed:91,n:32},
 Isle{center:Vec2::new(1510.,1120.),r:Vec2::new(255.,210.),height:198.,twist:-0.52,seed:125,n:32},
 Isle{center:Vec2::new(2070.,1250.),r:Vec2::new(220.,180.),height:96.,twist:0.23,seed:155,n:28},
 Isle{center:Vec2::new(2080.,-680.),r:Vec2::new(240.,190.),height:175.,twist:0.21,seed:162,n:32},
 Isle{center:Vec2::new(1450.,-810.),r:Vec2::new(235.,178.),height:133.,twist:-0.15,seed:194,n:32},
 Isle{center:Vec2::new(690.,-760.),r:Vec2::new(235.,185.),height:107.,twist:0.32,seed:211,n:32},
 Isle{center:Vec2::new(-520.,-855.),r:Vec2::new(230.,190.),height:167.,twist:-0.26,seed:241,n:32},
 Isle{center:Vec2::new(-1660.,-2200.),r:Vec2::new(390.,310.),height:210.,twist:0.46,seed:255,n:32},
 Isle{center:Vec2::new(-1250.,-3640.),r:Vec2::new(250.,230.),height:148.,twist:0.2,seed:290,n:28},
 Isle{center:Vec2::new(-405.,-3920.),r:Vec2::new(360.,235.),height:209.,twist:-0.4,seed:317,n:32},
 Isle{center:Vec2::new(860.,-3820.),r:Vec2::new(310.,225.),height:181.,twist:0.34,seed:432,n:32},
 Isle{center:Vec2::new(1790.,-1920.),r:Vec2::new(290.,310.),height:184.,twist:-0.38,seed:491,n:32},
];
fn isle_coord(isle:Isle,q:Vec2)->Vec2{
    let (s,c)=isle.twist.sin_cos();let p=q*isle.r;
    isle.center+vec2(c*p.x-s*p.y,s*p.x+c*p.y)
}
fn height(isle:Isle,q:Vec2)->f32{
    let seed=isle.seed;
    let warp=vec2(noise(q*2.2+vec2(5.7,8.1),seed),noise(q*2.4+vec2(-4.8,2.3),seed^971));
    let u=q+(warp-0.5)*0.19;
    let radius=u.length()+0.11*(noise(u*4.9,seed^89)-0.5);
    let envelope=1.-smooth((radius-0.16)/0.89);
    if envelope<=0.00001{return -5.5;}
    // An eroded ridgeline with secondary spurs and gullies. Heights fade
    // below water on every side; there is no open, camera-facing mountain card.
    let spine=(u.x*2.56+seed as f32*0.036).sin()*0.28;
    let ridge=(-((u.y-spine)*2.7).powi(2)).exp();
    let rolling=noise(u*2.5+vec2(2.,-3.),seed^592);
    let narrow=1.-(2.*noise(u*6.1+vec2(7.,-4.),seed^831)-1.).abs();
    let broken=1.-(2.*noise(u*12.6,seed^445)-1.).abs();
    let tributary=1.-(2.*noise(u*4.3+vec2(-3.1,6.3),seed^543)-1.).abs();
    let texture=0.25+0.17*rolling+0.27*ridge+0.15*narrow+0.07*broken+0.09*tributary;
    -5.5+isle.height*envelope.powf(1.26)*texture
}
pub(crate) fn distant(meshes:&mut [Mesh]){
    assert!(meshes.len()>=ISLES.len()*4);
    for (index,isle) in ISLES.into_iter().enumerate(){
        let n=isle.n;let stride=n+1;
        let at=|x:usize,z:usize|{
            let q=vec2(x as f32/n as f32,z as f32/n as f32)*2.45-Vec2::splat(1.225);
            lift(isle_coord(isle,q),height(isle,q))
        };
        let positions:Vec<_>=(0..=n).flat_map(|z|(0..=n).map(move|x|at(x,z))).collect();
        let mut verts=Vec::with_capacity(positions.len());
        for z in 0..=n{for x in 0..=n{
            let p=positions[z*stride+x];
            let along=positions[z*stride+(x+1).min(n)]-positions[z*stride+x.saturating_sub(1)];
            let across=positions[(z+1).min(n)*stride+x]-positions[z.saturating_sub(1)*stride+x];
            let mut normal=across.cross(along).normalize_or_zero();if normal.y<0.{normal=-normal;}
            let mineral=noise(p.xz()*0.021,isle.seed^56);
            let color=crate::mesh::tint(0x929c87,0.87+mineral*0.24);
            verts.push(Vertex::new(p,normal,ISLAND|color));
        }}
        for z in 0..n{for x in 0..n{
            let i=z*stride+x;
            let ids=[i,i+stride,i+stride+1,i+1];
            if ids.iter().all(|&i|positions[i].y< -1.8){continue;}
            let t=(x>=n/2)as usize+2*(z>=n/2)as usize;
            let m=&mut meshes[index*4+t];
            m.0.extend([verts[ids[0]],verts[ids[1]],verts[ids[2]],verts[ids[0]],verts[ids[2]],verts[ids[3]]]);
        }}
    }
}
// Two chamfer-distance sweeps over the existing terrain bed provide a cheap,
// continuous strip of natural coastline. The original heights stay intact.
pub(crate) fn shoreline(w:&World)->Vec<f32>{
    let mut d:Vec<f32>=w.bed.iter().map(|&h|if h<=0.30{0.0}else{9999.}).collect();
    let n=GRID_X;
    for z in 0..GRID_Z{for x in 0..n{
        let i=z*n+x;let mut a=d[i];
        if x>0{a=a.min(d[i-1]+STEP);}
        if z>0{
            a=a.min(d[i-n]+STEP);
            if x>0{a=a.min(d[i-n-1]+4.243);}
            if x+1<n{a=a.min(d[i-n+1]+4.243);}
        }
        d[i]=a;
    }}
    for z in (0..GRID_Z).rev(){for x in (0..n).rev(){
        let i=z*n+x;let mut a=d[i];
        if x+1<n{a=a.min(d[i+1]+STEP);}
        if z+1<GRID_Z{
            a=a.min(d[i+n]+STEP);
            if x>0{a=a.min(d[i+n-1]+4.243);}
            if x+1<n{a=a.min(d[i+n+1]+4.243);}
        }
        d[i]=a;
    }}
    for (i,a) in d.iter_mut().enumerate(){
        let h=w.bed[i];let p=road::grid_point(i);
        if *a>24.||h>11.5||h< -2.3||p.y< -318.&&(p.x-100.).abs()<26.||
           p.x>1750.||road::quarry_fine(p)||crate::taiga::quarry_weight(p)>0.06{
           *a=0.;continue;
        }
        // No material changes on lanes, road shoulders or garage access.
        let road_guard=smooth((w.road_distance(p)-11.)/7.);
        *a=(1.-smooth((*a-3.)/21.))*(1.-smooth((h-5.5)/6.))*road_guard;
    }
    d
}
// Rounded, irregular weathered rock cut from a nonuniform lathe. Surface
// remains truly three-dimensional, with gently broken bedding and smooth
// tangents, not a uniformly colored sphere or triangular spike.
pub(crate) fn boulder(m:&mut Mesh,p:Vec3,dim:Vec3,seed:u32,detail:u8){
    let n=match detail{2.. =>20,1=>16,_=>9};
    let profile:[(f32,f32);8]=[(-0.42,0.57),(-0.20,0.85),(0.03,1.),(0.24,0.94),(0.52,0.82),(0.75,0.62),(0.91,0.31),(0.96,0.09)];
    let phase=unit(hash(7,11,seed))*TAU;
    let tilt=vec2(unit(hash(8,11,seed))-0.5,unit(hash(9,11,seed))-0.5)*0.38;
    let at=|k:usize,j:usize|{
        let a=TAU*j as f32/n as f32+phase;
        let (h,r)=profile[k];
        let (sn,cs)=a.sin_cos();
        let q=vec2(cs,sn);
        let uneven=noise(q*2.9+vec2(h*2.1,0.),seed^829)-0.5;
        let w=1.+0.19*(3.*a+seed as f32%17.).sin()+0.11*(5.*a-seed as f32%11.+k as f32*0.2).cos()+0.26*uneven;
        let lift=(0.13*(2.*a+seed as f32%21.).sin()+0.11*uneven)*((1.-h.abs()).max(0.));
        p+vec3((cs*r*w+h*tilt.x)*dim.x,(h+lift)*dim.y,(sn*r*w+h*tilt.y)*dim.z)
    };
    let normal=|k:usize,j:usize|{
        let angular=at(k,(j+1)%n)-at(k,(j+n-1)%n);
        let vertical=at((k+1).min(profile.len()-1),j)-at(k.saturating_sub(1),j);
        let mut n=vertical.cross(angular).normalize_or_zero();
        let actual=at(k,j)-p;
        if n.dot(vec3(actual.x,actual.y*0.3,actual.z))<0.{n=-n;}n
    };
    let paint=STONE|crate::mesh::tint(0xa8a497,0.86+unit(hash(4,3,seed))*0.23);
    for k in 0..profile.len()-1{for j in 0..n{
        let next=(j+1)%n;
        let pts=[at(k,j),at(k,next),at(k+1,next),at(k+1,j)];
        let ns=[normal(k,j),normal(k,next),normal(k+1,next),normal(k+1,j)];
        if (pts[1]-pts[0]).cross(pts[3]-pts[0]).dot(ns.iter().copied().sum::<Vec3>())>0.{m.smooth(pts,ns,paint)}
        else{m.smooth([pts[3],pts[2],pts[1],pts[0]],[ns[3],ns[2],ns[1],ns[0]],paint)}
    }}
    let c=p+vec3(dim.x*tilt.x*0.99,dim.y*0.99,dim.z*tilt.y*0.99);
    for j in 0..n{
        let a=at(profile.len()-1,j);let b=at(profile.len()-1,(j+1)%n);
        if (b-a).cross(c-a).y>0.{m.tri(a,b,c,paint)}else{m.tri(b,a,c,paint)}
    }
}
// Deterministic shoreline scatter. Only exposed locations with an entirely
// underwater/non-drivable footprint receive physical-looking decorative rock.
// Never creates invisible obstacles in the actual driving surface.
pub(crate) fn stones(w:&World,weights:&[f32],mut add:impl FnMut(Vec3,Vec3,u32,u8)){
    let mut count=0;
    for i in 0..weights.len(){
        if weights[i]<0.58 || w.bed[i]>0.20||w.bed[i]< -0.9{continue;}
        let q=road::grid_point(i);
        if q.distance(vec2(307.,-35.))<49.{continue;}
        let seed=hash(i as i32,73,0x7da2d4b1);
        if unit(seed)>0.27{continue;}
        let p=q+vec2(unit(hash(1,7,seed))-0.5,unit(hash(3,6,seed))-0.5)*1.45;
        let r=0.42+unit(hash(2,5,seed)).powf(1.9)*1.36;
        if w.road_distance(p)<20.||road::bridge_span(p){continue;}
        if (0..8).any(|k|w.ground(p+road::forward(TAU*k as f32/8.)*(r*1.23))>0.64){continue;}
        let h=w.ground(p);
        add(lift(p,h-0.10),vec3(r,r*(0.52+unit(hash(15,9,seed))*0.39),r*(0.69+unit(hash(11,2,seed))*0.31)),seed,if r>0.85{1}else{0});
        count+=1;if count>=360{break;}
    }
}
use glam::Vec3Swizzles;
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn every_scenic_island_is_closed_at_waterline_and_smooth(){
     let mut meshes=(0..72).map(|_|Mesh::default()).collect::<Vec<_>>();
     distant(&mut meshes);
     let mut vertices=0;
     for m in &meshes{vertices+=m.0.len();assert!(m.0.iter().all(|v|v.p.iter().all(|x|x.is_finite())&&v.n[..3].iter().any(|x|*x!=0)));}
     for s in ISLES{
        for i in 0..=s.n{let u=i as f32/s.n as f32*2.45-1.225;
          for q in [vec2(u,-1.225),vec2(u,1.225),vec2(-1.225,u),vec2(1.225,u)]{assert!(height(s,q)<0.,"open edge {:?}",q);}
        }
     }
     assert!(vertices<110000,"{vertices}");
     eprintln!("Closed scenic mountain mesh: {vertices} vertices");
 }
 #[test]fn coast_visuals_leave_drivable_ground_untouched(){
   let w=World::new();let weights=shoreline(&w);
   assert_eq!(weights.len(),w.bed.len());assert!(weights.iter().all(|&x|(0.0..=1.0).contains(&x)));
   let mut count=0;stones(&w,&weights,|p,dim,seed,lod|{
      assert!(w.road_distance(p.xz())>=20.);
      let mut m=Mesh::default();boulder(&mut m,p,dim,seed,lod);assert!(m.0.iter().all(|v|v.p.iter().all(|v|v.is_finite())));
      count+=1;
   });
   assert!(count>35&&count<=360,"{count}");
 }
}
