//! Deterministic, spatially indexed pedestrian population. No global per-frame
//! AI tick, no physics bodies, no per-person pathfinding. Routes are checked
//! against authored road geometry and barriers once when the world loads.
use crate::{mesh::Rng, road::{self,World}, visibility::Frustum};
use glam::{Mat4,Vec2,Vec3,Vec3Swizzles};
use std::collections::BTreeMap;

pub const MODELS:usize=7;
pub const FRAMES:[usize;3]=[12,6,8]; // walk, idle, conversation
pub const FRAMES_PER_MODEL:usize=26;
const BASE_CITY_LIMIT:usize=16;
const CITY_LIMIT:usize=if cfg!(feature="city-life"){20}else{BASE_CITY_LIMIT};
const COAST_LIMIT:usize=10;
const VILLAGE_LIMIT:usize=12;
const CELL:f32=48.;
const RANGE:f32=86.;
const MAX_TRIANGLES:usize=45_000;
pub const SHADOW_LIMIT:usize=6;
const TRIANGLES:[usize;MODELS]=[2912,2524,2899,3097,2482,2521,2464];
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Region{City,Coast,Village}
fn region(p:Vec2)->Option<Region>{
    if crate::meridian::island(p){Some(Region::City)}
    else if p.x>550.&&p.x<835.&&(-30. ..385.).contains(&p.y)&&road::island_radius(p)<0.92{Some(Region::Village)}
    else if p.x<255.&&p.x> -335.&&p.y.abs()<345.{Some(Region::Coast)}
    else{None}
}
#[derive(Clone,Copy)]
struct Person{
    a:Vec2,b:Vec2,region:Region,
    yaw:f32, model:usize, speed:f32, offset:f32, scale:f32, group:u32, talk:bool,
}
#[derive(Clone,Copy,Debug)]
pub struct VisiblePedestrian{
    pub pos:Vec3,pub yaw:f32,pub model:usize,pub clip:usize,pub phase:f32,
    pub scale:f32,pub distance:f32,
}
impl VisiblePedestrian {
    pub fn matrix(self)->Mat4{
        Mat4::from_translation(self.pos)*Mat4::from_rotation_y(-self.yaw)*Mat4::from_scale(Vec3::splat(self.scale))
    }
    pub fn mesh_frame(self)->usize {
        let n=FRAMES[self.clip];
        self.model*FRAMES_PER_MODEL+FRAMES[..self.clip].iter().sum::<usize>()+
            ((self.phase.rem_euclid(1.)*n as f32).floor() as usize).min(n-1)
    }
}
fn cell(p:Vec2)->(i32,i32){((p.x/CELL).floor() as i32,(p.y/CELL).floor() as i32)}
fn distance_segment(p:Vec2,a:Vec2,b:Vec2)->f32{
    let d=b-a; p.distance(a+d*((p-a).dot(d)/d.length_squared().max(1e-7)).clamp(0.,1.))
}
fn clear(w:&World,p:Vec2,r:Region)->bool{
    if region(p)!=Some(r){return false;}
    // The authored wall/curb/post geometry is independent of render LOD.
    if w.barriers(p).iter().any(|b|!b.upper&&distance_segment(p,b.a,b.b)<b.radius+0.28){return false;}
    if r==Region::City {
        #[cfg(feature="meridian-greenway")]
        if crate::meridian::greenway::pedestrian_walkway(p){return true;}
        w.ground(p)>6.1
    } else {
        let d=w.road_distance(p);
        (7.15..11.5).contains(&d)&&w.ground(p)>2.
    }
}
fn safe(w:&World,a:Vec2,b:Vec2,r:Region)->bool{
    let n=(a.distance(b)*2.).ceil().max(1.) as usize;
    (0..=n).all(|j|clear(w,a.lerp(b,j as f32/n as f32),r))
}
fn walker(a:Vec2,b:Vec2,r:Region,seed:u32,group:u32)->Person{
    let mut rng=Rng(seed|1);
    Person{a,b,region:r,yaw:road::heading((b-a).normalize_or_zero()),model:(rng.next_f()*MODELS as f32) as usize,
        speed:rng.range(0.95,1.48),offset:rng.range(0.,117.),scale:rng.range(0.96,1.04),group,talk:false}
}
fn still(p:Vec2,yaw:f32,r:Region,seed:u32,group:u32,talk:bool)->Person{
    let mut v=walker(p,p,r,seed,group);
    v.yaw=yaw;v.talk=talk;v
}
/// Conservative mobile-only crowd governor. Only farthest NPCs are removed;
/// not a single existing world material, geometry LOD, light or resolution
/// changes. Hysteresis avoids repeated density changes during a drive.
#[derive(Clone,Copy,Debug)]
pub struct MobileBudget{limit:usize,over:u8,under:u8}
impl Default for MobileBudget{
    fn default()->Self{Self{limit:BASE_CITY_LIMIT,over:0,under:0}}
}
impl MobileBudget{
    #[cfg(any(target_os="android",test))]
    pub fn observe(&mut self,ms:Option<f32>){
        let Some(ms)=ms.filter(|v|v.is_finite())else{return};
        if ms>50.{
            self.under=0;self.over=self.over.saturating_add(1);
            if self.over>=12{self.limit=self.limit.saturating_sub(2).max(8);self.over=0;}
        }else if ms<30.{
            self.over=0;self.under=self.under.saturating_add(1);
            if self.under>=90{self.limit=(self.limit+1).min(CITY_LIMIT);self.under=0;}
        }else{self.over=0;self.under=0;}
    }
}
#[derive(Default)]
pub struct Crowd{
    people:Vec<Person>,
    bins:BTreeMap<(i32,i32),Vec<usize>>,
    pub home_population:Vec<usize>,
    pub enabled:bool,
    pub budget:MobileBudget,
}
impl Crowd{
    #[cfg(target_os="android")]
    pub fn observe_gpu(&mut self,player:Vec2,ms:Option<f32>){if region(player).is_some(){self.budget.observe(ms);}}
    pub fn new(w:&World)->Self{
        let mut c=Self::default();c.enabled=true;let mut group=0u32;
        // City: actual pedestrian pavement only, not intersection or parking
        // lanes. Route segments retain the existing geometry's curb widths.
        for(a,b,inward,density,seed)in crate::meridian::pedestrian_segments(){
            group=group.wrapping_add(1);
            if seed%4==0 && density>=2 {
                let centre=a.lerp(b,0.5)+inward*2.65;
                let along=(b-a).normalize();
                let count=if density==3&&seed%3==0{3}else{2};
                let points=[centre-along*0.76,centre+along*0.76,centre+inward*0.88];
                if points[..count].iter().all(|&p|clear(w,p,Region::City)){
                    for (j,&p) in points[..count].iter().enumerate(){
                        c.add(still(p,road::heading((centre-p).normalize()),Region::City,seed.wrapping_add(j as u32*571),group,true));
                    }
                    continue;
                }
            }
            if safe(w,a,b,Region::City){
                let mut p=walker(a,b,Region::City,seed,group);
                if seed%7==0 {p=still(a.lerp(b,0.55),road::heading(inward),Region::City,seed,group,false);}
                c.add(p);
                // Walking companions have individual animations but same
                // pace/phase and a safe offset within the wider sidewalk.
                if density==3&&seed%6==0{
                    let aa=a+inward*0.67;let bb=b+inward*0.67;
                    if safe(w,aa,bb,Region::City){
                        let mut q=walker(aa,bb,Region::City,seed.wrapping_add(793),group);
                        q.speed=p.speed;q.offset=p.offset;c.add(q);
                    }
                }
            } else {
                // Street furniture can block a long segment. Retain only a
                // separately validated short stretch, never cross a barrier.
                for k in 0..3 {
                    let aa=a.lerp(b,k as f32/3.);let bb=a.lerp(b,(k as f32+0.85)/3.);
                    if aa.distance(bb)>3.5&&safe(w,aa,bb,Region::City){
                        c.add(walker(aa,bb,Region::City,seed.wrapping_add(k as u32*613),group));break;
                    }
                }
            }
        }
        for (centre,dir,seed) in crate::meridian::pedestrian_waiting(){
            let tangent=road::right(dir.normalize());
            let members=if seed%3==0{3}else{2};
            let points=[centre-tangent*0.67,centre+tangent*0.67,centre+dir.normalize()*0.82];
            if points[..members].iter().all(|&p|clear(w,p,Region::City)) {
                group+=1;
                for (j,&p) in points[..members].iter().enumerate(){
                    c.add(still(p,road::heading((centre-p).normalize()),Region::City,seed.wrapping_add(j as u32*1039),group,true));
                }
            }
        }
        // Costa Luce's authored raised sidewalk beside the spawn; the road
        // mesh uses the same -right offset and 0.14 m height.
        let path=&w.paths[0];
        for (i,pts) in path.windows(5).enumerate().step_by(6){
            let a=pts[0].xz();let b=pts[4].xz();
            if a.x<180.||b.x<180.||!(48. ..163.).contains(&a.y)||!(48. ..163.).contains(&b.y){continue;}
            let d=(b-a).normalize_or_zero();let side=-road::right(d)*7.62;
            let aa=a+side;let bb=b+side;
            if !safe(w,aa,bb,Region::Coast){continue;}
            group+=1;
            let seed=91631u32.wrapping_add(i as u32*397);
            if i%18==0 {
                let m=aa.lerp(bb,0.55);let points=[m-d*0.66,m+d*0.66];
                if points.iter().all(|&p|clear(w,p,Region::Coast)){
                    for (j,&p) in points.iter().enumerate(){c.add(still(p,road::heading((m-p).normalize()),Region::Coast,seed.wrapping_add(j as u32*761),group,true));}
                    continue;
                }
            }
            c.add(walker(aa,bb,Region::Coast,seed,group));
        }
        // Each real Berezovka home receives 2 or 3 residents, on a short
        // roadside shoulder route or a conversational pocket near its gate.
        for (i,&home) in w.pedestrian_homes.iter().enumerate(){
            let nearest=w.nearest(home);let side=(home-nearest.pos).normalize_or_zero();
            let along=nearest.dir;let seed=71337u32.wrapping_add(i as u32*2689);
            let count=2+(seed%2) as usize;
            group+=1;let mut made=0;
            // Natural conversational pair, facing one another 1.3m apart.
            // A third resident, if present, uses a separate walking segment.
            for shift in [0.,3.,-3.,6.,-6.,9.,-9.] {
                let middle=nearest.pos+side*8.8+along*shift;
                let points=[middle-along*0.68,middle+along*0.68];
                if points.iter().all(|&p|clear(w,p,Region::Village)&&c.people.iter().all(|v|v.region!=Region::Village||v.a.distance(p)>1.15&&v.b.distance(p)>1.15)){
                    for (j,&p) in points.iter().enumerate(){
                        c.add(still(p,road::heading((middle-p).normalize()),Region::Village,seed.wrapping_add(j as u32*419),group,true));
                    }
                    made=2;break;
                }
            }
            for pass in 0..9 {
                if made>=count{break;}
                let shift=[0.,3.,-3.,6.,-6.,9.,-9.,12.,-12.][pass];
                let p=nearest.pos+side*8.7+along*shift;
                let q=p+along*4.;
                let apart=|p:Vec2|c.people.iter().all(|v|v.region!=Region::Village||distance_segment(p,v.a,v.b)>1.0);
                if safe(w,p,q,Region::Village)&&apart(p)&&apart(q){
                    c.add(walker(p,q,Region::Village,seed.wrapping_add(made as u32*449),group));made+=1;
                } else if clear(w,p,Region::Village) && apart(p){
                    let facing=if made%2==0 {along}else{-along};
                    c.add(still(p,road::heading(facing),Region::Village,seed.wrapping_add(made as u32*449),group,true));made+=1;
                }
            }
            c.home_population.push(made);
        }
        // Append after original populations; other islands' group IDs stay identical.
        #[cfg(feature="city-life")]
        for (centre,tangent,normal,seed) in crate::meridian::pedestrian_plazas(){
            let count=if seed%4==0{3}else{2};
            let spots=[centre-tangent*0.68,centre+tangent*0.68,centre+normal*0.86];
            if spots[..count].iter().all(|&p|clear(w,p,Region::City)) {
                group+=1;
                for (j,&p) in spots[..count].iter().enumerate(){
                    c.add(still(p,road::heading((centre-p).normalize()),Region::City,seed.wrapping_add(j as u32*1237),group,true));
                }
            }
        }
        #[cfg(feature="meridian-greenway")]
        for (a,b,seed) in crate::meridian::greenway::walking_routes(){
            if safe(w,a,b,Region::City){
                group=group.wrapping_add(1);
                c.add(walker(a,b,Region::City,seed,group));
            }
        }
        c
    }
    #[cfg(feature="meridian-greenway")]
    pub(crate) fn bicycle_limit(&self)->usize{
        if !self.enabled{0}else if self.budget.limit<=10{2}else if self.budget.limit<=14{3}else{5}
    }
    fn add(&mut self,mut p:Person){
        // No identical avatars standing next to each other in one group.
        // Members are emitted consecutively, so this is a bounded scan.
        let group=self.people.iter().rev().take_while(|q|q.group==p.group);
        let mut used=0u16;for q in group{used|=1u16<<q.model;}
        while used&(1u16<<p.model)!=0{p.model=(p.model+1)%MODELS;}
        let mid=(p.a+p.b)*0.5;
        self.bins.entry(cell(mid)).or_default().push(self.people.len());
        self.people.push(p);
    }
    /// Analytic clock-driven behavior avoids simulating the entire city or
    /// rebuilding routes on each frame. No updates on excluded islands.
    pub fn visible(&self,w:&World,player:Vec2,eye:Vec3,frustum:&Frustum,time:f32)->Vec<VisiblePedestrian>{
        if !self.enabled{return Vec::new();}
        let Some(r)=region(player)else{return Vec::new()};
        let limit=match r{Region::City=>CITY_LIMIT,Region::Coast=>COAST_LIMIT,Region::Village=>VILLAGE_LIMIT}.min(self.budget.limit);
        let mut out=Vec::with_capacity(limit*2);let (cx,cz)=cell(eye.xz());
        for z in cz-3..=cz+3{for x in cx-3..=cx+3{
            let Some(bin)=self.bins.get(&(x,z))else{continue};
            for &idx in bin {
                let p=&self.people[idx];if p.region!=r{continue;}
                let len=p.a.distance(p.b);
                let (mut pos,yaw,mut clip,phase)=if len>0.2{
                    let leg=len/p.speed;let turn=1.15;let t=(time+p.offset).rem_euclid(2.*(leg+turn));
                    let mut yaw=p.yaw;
                    let (d,clip)=if t<leg {(t*p.speed,0)} else if t<leg+turn {
                        yaw+=std::f32::consts::PI*road::smooth((t-leg)/turn);(len,1)
                    } else if t<2.*leg+turn {yaw+=std::f32::consts::PI;(len-(t-leg-turn)*p.speed,0)}
                    else{yaw+=std::f32::consts::PI*(1.+road::smooth((t-2.*leg-turn)/turn));(0.,1)};
                    let travelled=if t<leg{d}else{len-d};
                    let phase=if clip==0{travelled/1.25+p.offset*0.07}else{time*0.40+p.offset*0.1};
                    (p.a.lerp(p.b,(d/len).clamp(0.,1.)),yaw,clip,phase)
                }else{
                    let speaking=p.talk&&((time*0.18+(p.group%17)as f32*0.15+p.offset*0.017).fract()<0.52);
                    (p.a,p.yaw,if speaking{2}else{1},time*if speaking{0.36}else{0.45}+p.offset*0.11)
                };
                // A nearby off-road car makes the person hesitate and
                // lean toward a free shoulder; no force is applied to the car.
                let sep=pos-player;let d=sep.length();
                if d<2.8 && d>0.02 {
                    let away=sep/d;
                    let q=pos+away*(0.65*road::smooth((2.8-d)/2.2));
                    if clear(w,q,r){pos=q;clip=1;}
                }
                let dist=pos.distance(eye.xz()); if dist>RANGE{continue;}
                let h=match r{Region::City=>6.185,Region::Coast=>road::road_y(pos)+0.145,Region::Village=>w.ground(pos)+0.025};
                #[cfg(feature="meridian-greenway")]
                let h=if r==Region::City&&crate::meridian::greenway::pedestrian_walkway(pos){6.077}else{h};
                let pos=road::lift(pos,h);
                if !frustum.sphere(pos+Vec3::Y*0.91,1.18){continue;}

                out.push(VisiblePedestrian{pos,yaw,model:p.model,clip,phase,scale:p.scale,distance:dist});
            }
        }}
        out.sort_unstable_by(|a,b|a.distance.total_cmp(&b.distance));
        let mut tris=0;out.truncate(limit);
        let cap=if r==Region::City && limit>BASE_CITY_LIMIT {
            MAX_TRIANGLES+(limit-BASE_CITY_LIMIT)*3100
        }else{MAX_TRIANGLES};
        out.retain(|p|{let t=TRIANGLES[p.model];if tris+t>cap{false}else{tris+=t;true}});
        out
    }
    #[cfg(test)]
    fn totals(&self)->[usize;3]{
        let mut n=[0;3];for p in &self.people{n[match p.region{Region::City=>0,Region::Coast=>1,Region::Village=>2}]+=1;}n
    }
}

/// Compact, indexed animation poses. Model topology and vertex colors are
/// shared on disk; each pose is a 16-bit millimetre position and 8-bit normal.
/// Uploaded once to immutable device-local buffers, never skinned on CPU
/// during gameplay and never reallocates a vertex buffer per frame.
pub(crate) fn geometries()->Vec<crate::indexed::Geometry>{
    use crate::{indexed::Geometry,mesh::Vertex};
    macro_rules! model {
        ($name:literal)=>{(
            include_bytes!(concat!("../assets/pedestrians/",$name,".topo.z")).as_slice(),
            [include_bytes!(concat!("../assets/pedestrians/",$name,".walk.z")).as_slice(),
             include_bytes!(concat!("../assets/pedestrians/",$name,".idle.z")).as_slice(),
             include_bytes!(concat!("../assets/pedestrians/",$name,".talk.z")).as_slice()]
        )};
    }
    let all=[model!("f-young-caucasian"),model!("f-young-asian"),model!("f-middle-african"),
        model!("m-middle-asian"),model!("m-old-caucasian"),model!("m-young-african"),model!("m-young-caucasian")];
    let mut result=Vec::with_capacity(MODELS*FRAMES_PER_MODEL);
    let u16_at=|b:&[u8],i|u16::from_le_bytes([b[i],b[i+1]]) as usize;
    for (model,(top,clips)) in all.iter().enumerate(){
        let top=miniz_oxide::inflate::decompress_to_vec_zlib(top).expect("validated local pedestrian topology");
        assert_eq!(&top[..4],b"PED1");
        let n=u16_at(&top,4);let ni=u16_at(&top,6);
        assert_eq!(ni,TRIANGLES[model]*3);assert_eq!(top.len(),8+n*3+ni*2);
        let indices=(0..ni).map(|i|u16_at(&top,8+n*3+i*2) as u32).collect::<Vec<_>>();
        assert!(indices.iter().all(|&i|i<n as u32));
        for (clip,bytes) in clips.iter().enumerate(){
            let b=miniz_oxide::inflate::decompress_to_vec_zlib(bytes).expect("validated local pedestrian clip");
            assert_eq!(&b[..4],b"PCL1");assert_eq!(u16_at(&b,4),n);
            let frames=u16_at(&b,6);assert_eq!(frames,FRAMES[clip]);
            assert_eq!(b.len(),12+frames*n*9);
            let decode=|off|i16::from_le_bytes([b[off],b[off+1]]) as f32*0.001;
            for f in 0..frames {
                let p=12+f*n*9;let normal=p+n*6;
                let vertices=(0..n).map(|v|{
                    let x=p+v*6;let a=normal+v*3;let c=8+v*3;
                    Vertex{p:[decode(x),decode(x+2),decode(x+4)],n:[b[a] as i8,b[a+1] as i8,b[a+2] as i8,0],
                        c:[top[c],top[c+1],top[c+2],0]}
                }).collect();
                result.push(Geometry{vertices,indices:indices.clone()});
            }
        }
    }
    result
}
#[cfg(test)]
mod tests{
    use super::*;
    use glam::vec3;
    #[test]
    fn mobile_budget_hysteresis_only_reduces_new_actor_count(){
        let mut b=MobileBudget::default();
        for _ in 0..11{b.observe(Some(70.));}assert_eq!(b.limit,BASE_CITY_LIMIT);
        b.observe(Some(70.));assert_eq!(b.limit,BASE_CITY_LIMIT-2);
        for _ in 0..100{b.observe(Some(80.));}assert_eq!(b.limit,8);
        for _ in 0..89{b.observe(Some(20.));}assert_eq!(b.limit,8);
        b.observe(Some(20.));assert_eq!(b.limit,9);
        for _ in 0..100{b.observe(Some(40.));}assert_eq!(b.limit,9);
        for _ in 0..2400{b.observe(Some(20.));}assert_eq!(b.limit,CITY_LIMIT);
    }
    #[test]
    fn original_cc0_poses_are_bounded_and_animated(){
        let g=geometries();assert_eq!(g.len(),MODELS*FRAMES_PER_MODEL);
        let mut bytes=0;for mesh in &g{
            assert!(mesh.indices.len()<=3100*3);
            assert!(mesh.vertices.iter().all(|v|v.p.iter().all(|f|f.is_finite()) && v.p[1]>=-0.002&&v.p[1]<2.4));
            bytes+=mesh.vertices.len()*20+mesh.indices.len()*2;
        }
        assert!(bytes<14_000_000,"NPC immutable GPU geometry {bytes}");
        assert!(g[0].vertices.iter().zip(&g[6].vertices).any(|(a,b)|a.p!=b.p));
        println!("NPC baked {} indexed poses, {} bytes",g.len(),bytes);
    }
    #[test]
    fn population_stays_on_real_pavement_and_excludes_taiga_and_winter(){
        let game=crate::Game::new();let c=&game.crowd;let w=&game.world;
        let n=c.totals();
        println!("NPC population city={} coast={} village={} homes={:?}", n[0],n[1],n[2],c.home_population);
        assert!(n[0]>n[2]&&n[2]>n[1]&&n[1]>0);
        assert_eq!(c.home_population.len(),w.pedestrian_homes.len());
        assert!(c.home_population.iter().all(|&a|(2..=3).contains(&a)), "every real village home needs 2-3 residents: {:?}",c.home_population);
        assert!(c.people.iter().all(|p|safe(w,p.a,p.b,p.region)));
        for (i,p) in c.people.iter().enumerate(){
            assert!(!c.people[..i].iter().rev().take_while(|q|q.group==p.group).any(|q|q.model==p.model));
        }
        assert!(region(crate::taiga::PIN).is_none()&&region(crate::taiga::QUARRY_PIN).is_none()&&region(crate::winter::PIN).is_none());
        let f=Frustum::from_matrix(Mat4::perspective_rh(1.4,2.,0.2,165.)*Mat4::look_at_rh(vec3(106.,9.,-1894.),vec3(106.,8.,-1940.),Vec3::Y));
        let list=c.visible(w,crate::meridian::PIN,vec3(106.,9.,-1894.),&f,4.);
        assert!(list.len()<=CITY_LIMIT);
        assert!(list.iter().map(|p|TRIANGLES[p.model]).sum::<usize>()<=MAX_TRIANGLES);
        for p in &list{assert!(p.mesh_frame()<MODELS*FRAMES_PER_MODEL);}
        assert!(c.visible(w,crate::taiga::PIN,crate::taiga::PIN.extend(0.),&f,4.).is_empty());
    }
}
