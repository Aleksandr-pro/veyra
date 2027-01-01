//! Meridian. Distances are metres. The approach is anchored at MAIN[8].
//! Addresses are shared by streaming, collision generation and the road atlas.
mod architecture;
#[cfg(feature="city-life")]
mod frontage;
mod warehouse;
mod containers;
mod crane;
mod stream_mesh;
mod facades;
#[allow(dead_code)]
mod automobiles;
mod bridge;
mod coast;
mod harbor;
mod greenery;
mod interchange;
#[cfg(feature="meridian-greenway")]
pub(crate) mod greenway;
#[cfg(feature="meridian-transit")]
pub(crate) mod transit;
#[cfg(feature="meridian-transit")]
pub(crate) mod bus_model;
pub(crate) mod render;
pub mod sky;
mod street;
mod restaurants;
pub(crate) mod traffic;
mod traffic_models;
use crate::{mesh::*, road::*};
pub use bridge::deck;
use glam::{vec2, vec3, Vec2, Vec3, Vec3Swizzles};
use std::f32::consts::TAU;
const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;
pub const PIN: Vec2 = Vec2::new(106., -1894.);
// Viewer uses actual marked parking placements, not a fabricated demo image.
pub fn parked_preview(index:usize)->(Vec2,f32){
    let cars=street::parking(&site(1,2));
    let car=*cars.iter().find(|c|c.id%3==index%3).unwrap_or(&cars[index%cars.len()]);
    (car.pos,car.yaw)
}
pub fn warehouse_preview(index:usize,close:bool)->(Vec2,f32){
    let (i,j)=[(-6,-1),(-5,-3),(-7,-4),(-4,-5)][index%4];
    architecture::warehouse_view(&site(i,j),close)
}
pub fn restaurant_preview(index:usize,terrace:bool)->(Vec2,f32){
    let s=restaurants::address_for(index);
    let (at,look)=if terrace{
        if index%4==3{(s.center+vec2(-38.,44.),s.center+vec2(2.,36.))}
        else if index%4==2{(s.center+vec2(-38.,24.),s.center+vec2(1.,44.))}
        else{(s.center+vec2(38.,34.),s.center+vec2(1.,44.))}
    }else{(s.center+vec2(-17.,1.),s.center+vec2(1.,31.))};
    (at,heading((look-at).normalize()))
}
pub fn restaurant_parking_preview(index:usize)->(Vec2,f32){
    let s=restaurants::address_for(index);(s.center+vec2(1.56,-14.),std::f32::consts::PI)
}
const ORIGIN: Vec2 = Vec2::new(100., -2304.);
const BLOCK: Vec2 = Vec2::new(144., 128.);
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum District {
    Core,
    Retail,
    Residential,
    Port,
    Park,
    Parking,
    Interchange,
}
#[derive(Clone, Copy)]
pub struct Site {
    pub i: i32,
    pub j: i32,
    pub center: Vec2,
    pub district: District,
    pub seed: u32,
}

fn width(i: i32) -> f32 {
    match i.abs() {
        0 => 12.,
        7 | 3 | 5 => 9.,
        _ => 6.,
    }
}
fn node(i: i32, j: i32) -> Vec2 {
    ORIGIN + vec2(i as f32, j as f32) * BLOCK
}
fn site(i: i32, j: i32) -> Site {
    let mut seed = (8 + i) as u32 * 137 + (j + 10) as u32 * 10701;
    seed = (seed ^ (seed >> 9)).wrapping_mul(0x9e3779b9);
    seed ^= seed >> 16;
    let district = match (i, j) {
        (_, -2) => District::Interchange,
        (2, 6) | (6, 3) | (-2, 3) | (1, 2) | (3, 0) | (-4, 4) | (5, -5) | (-6, -4) | (0, -4) | (4, 4) | (-3, -1) => {
            District::Parking
        }
        (-7..=-4, -7..=0) => District::Port,
        (-2..=-1, 1) | (1..=2, -4) | (4..=5, 2) | (-5, 3..=5) | (-1, 5) | (-3, -6) | (3, 5) => {
            District::Park
        }
        (-2..=1, -1..=2) | (2, 0..=1) | (-1, -3) => District::Core,
        (-1 | 0, _) | (_, 0) | (_, 3) | (-3, _) | (3, _) => District::Retail,
        _ if seed % 11 == 0 => District::Park,
        _ => District::Residential,
    };
    Site {
        i,
        j,
        center: node(i, j) + BLOCK * 0.5,
        district,
        seed,
    }
}
pub fn island(p: Vec2) -> bool {
    ((p - ORIGIN).abs() - BLOCK * 7.).max_element() <= 9.
}
pub fn approach(p: Vec2) -> bool {
    p.y <= -316. && p.y >= -1399. && (p.x - 100.).abs() <= 9.55
}
pub fn in_world(p: Vec2) -> bool {
    p.y <= -316. && (approach(p) || island(p))
}
pub fn ground(p: Vec2) -> Option<f32> {
    if p.y > -316. {
        return None;
    }
    if approach(p) {
        let h = deck(p.y);
        return Some(if p.y >= -322. {
            road_y(p)
        } else if p.y > -334. {
            h + (road_y(p) - h) * smooth((p.y + 334.) / 12.)
        } else {
            h
        });
    }
    if !island(p) {
        return if p.y < -432. { Some(-6.) } else { None };
    }
    let addr = ((p - ORIGIN) / BLOCK)
        .floor()
        .clamp(Vec2::splat(-7.), Vec2::splat(6.));
    let (i, j) = (addr.x as i32, addr.y as i32);
    if matches!(
        site(i, j).district,
        District::Interchange | District::Parking
    ) {
        return Some(6.);
    }
    let d = p - node(i, j);
    let margin = (d - vec2(width(i), width(j)))
        .min(BLOCK - d - vec2(width(i + 1), width(j + 1)))
        .min_element();
    Some(6. + 0.18 * smooth(margin / 0.65))
}
pub fn upper(p: Vec2, ride: f32) -> Option<f32> {
    if (p.y + 2496.).abs() > 45. {
        return None;
    }
    interchange::elevated(p).filter(|h| ride > *h - 3.5)
}
pub fn tunnel(p: Vec2) -> bool {
    (p.x - 100.).abs() < 15. && (p.y + 2496.).abs() < 48.
}
pub(crate) fn roads() -> Vec<Vec<Vec3>> {
    let mut ret = vec![(0..=137)
        .map(|n| {
            let z = (-316. - 8. * n as f32).max(-1408.);
            vec3(100., ground(vec2(100., z)).unwrap(), z)
        })
        .collect()];
    for i in -7..=7 {
        for (a, b) in [(node(i, -7), node(i, 7)), (node(-7, i), node(7, i))] {
            let n = (a.distance(b) / 8.) as usize;
            ret.push(
                (0..=n)
                    .map(|k| lift(a.lerp(b, k as f32 / n as f32), 6.))
                    .collect(),
            );
        }
    }
    for id in 0..196 {
        let s = address(id);
        if s.district == District::Parking {
            ret.push(
                (-9..=9)
                    .map(|k| lift(s.center + vec2(k as f32 * 8., 0.), 6.))
                    .collect(),
            );
        }
    }
    ret.extend(interchange::routes());
    ret
}
// Real sidewalks: identical lane widths, raised pavement and district
// eligibility as sector(), minus parking lots, junctions and carriageways.
#[cfg(feature="npc-test")]
pub(crate) fn pedestrian_segments() -> Vec<(Vec2,Vec2,Vec2,usize,u32)> {
    let mut result=Vec::new();
    for id in 0..196 {
        let s=address(id);
        let density=match s.district {
            District::Core|District::Retail=>3,
            District::Residential|District::Park=>2,
            District::Port=>1,
            District::Parking|District::Interchange=>continue,
        };
        let a=node(s.i,s.j)+vec2(width(s.i),width(s.j));
        let b=node(s.i+1,s.j+1)-vec2(width(s.i+1),width(s.j+1));
        for (start,end,inward) in [
            (vec2(a.x,a.y+8.),vec2(a.x,b.y-8.),Vec2::X),
            (vec2(b.x,b.y-8.),vec2(b.x,a.y+8.),Vec2::NEG_X),
            (vec2(b.x-8.,a.y),vec2(a.x+8.,a.y),Vec2::Y),
            (vec2(a.x+8.,b.y),vec2(b.x-8.,b.y),Vec2::NEG_Y),
        ] {
            let a=start+inward*0.95;
            let b=end+inward*0.95;
            // Routes cannot cross junctions. More seed points in central blocks.
            let d=b-a;
            for j in 0..density {
                let p=a+d*((j as f32+0.18)/density as f32);
                let q=a+d*((j as f32+0.82)/density as f32);
                result.push((p,q,inward,density,s.seed.wrapping_add((result.len() as u32).wrapping_mul(193))));
            }
        }
    }
    result
}
// Corner waiting pockets: safely inside the raised sidewalk, facing
// the street, never on a pedestrian crossing or the road.
#[cfg(feature="npc-test")]
pub(crate) fn pedestrian_waiting() -> Vec<(Vec2,Vec2,u32)> {
    let mut ret=Vec::new();
    for id in 0..196{
        let s=address(id);
        if !matches!(s.district,District::Core|District::Retail){continue;}
        let a=node(s.i,s.j)+vec2(width(s.i),width(s.j));
        let b=node(s.i+1,s.j+1)-vec2(width(s.i+1),width(s.j+1));
        for (j,(corner,dir)) in [
            (a,vec2(1.,1.)),(b,vec2(-1.,-1.)),
            (vec2(a.x,b.y),vec2(1.,-1.)),(vec2(b.x,a.y),vec2(-1.,1.))
        ].into_iter().enumerate(){
            let seed=s.seed.wrapping_add(j as u32*19231);
            if seed%4==0{continue;}
            let centre=corner+dir*3.15;
            ret.push((centre,dir,seed));
        }
    }
    ret
}
#[cfg(feature="city-life")]
pub(crate) fn pedestrian_plazas() -> Vec<(Vec2,Vec2,Vec2,u32)> {
    (0..196).flat_map(|id|frontage::gathering(&address(id))).collect()
}
#[cfg(all(feature="city-life",target_os="linux"))]
pub(crate) fn frontage_preview(index:usize)->(Vec2,f32){frontage::preview(index)}
pub(crate) fn address(id: usize) -> Site {
    site(id as i32 % 14 - 7, id as i32 / 14 - 7)
}
pub(crate) fn populate(w: &mut World) {
    for id in 0..196 {
        let s = address(id);
        street::solids(&s, w);
        architecture::solids(&s, w);
        restaurants::solids(&s,w);
        #[cfg(feature="city-life")]
        frontage::solids(&s,w);
    }
    bridge::solids(w);
    coast::solids(w);
    interchange::solids(w);
    #[cfg(feature="meridian-greenway")]
    greenway::solids(w);
}
// UVs are stored in the otherwise-unused RGB channels of sign-only
// vertices. A flat atlas index in B identifies the original graphic.
const SIGN: u8=132;
const SHELTER_GLASS:u8=130;
fn sign_panel(m:&mut Mesh,p:Vec3,u:Vec3,v:Vec3,id:u8){
    let n=u.cross(v).normalize_or_zero();
    let points=[p-u-v,p+u-v,p+u+v,p-u+v];
    let uv=[[0,0],[255,0],[255,255],[0,255]];
    for i in [0,1,2,0,2,3]{
        let mut vert=Vertex::new(points[i],n,0);
        vert.c=[uv[i][0],uv[i][1],id,SIGN];m.0.push(vert);
    }
}
const SECTORS: usize = 196 + 13;
fn center(id: usize) -> Vec2 {
    if id < 196 {
        address(id).center
    } else {
        vec2(100., -358. - 84. * (id - 196) as f32)
    }
}
fn sector(id: usize, lod: u8) -> Mesh {
    let mut m = Mesh::default();
    if id >= 196 {
        bridge::section((id - 196) as i32, lod, &mut m);
        return m;
    }
    let s = address(id);
    let Site { i, j, .. } = s;
    let a = node(i, j);
    let b = a + BLOCK;
    let lo = a - vec2(if i == -7 { 9. } else { 0. }, if j == -7 { 9. } else { 0. });
    let hi = b + vec2(if i == 6 { 9. } else { 0. }, if j == 6 { 9. } else { 0. });
    m.quad(
        lift(lo, 6.),
        vec3(lo.x, 6., hi.y),
        lift(hi, 6.),
        vec3(hi.x, 6., lo.y),
        ROAD | 0x4b4b4d,
    );
    if !matches!(s.district, District::Parking | District::Interchange) {
        let u = a + vec2(width(i), width(j));
        let v = b - vec2(width(i + 1), width(j + 1));
        m.block(
            lift((u + v) * 0.5, 6.08),
            lift(v - u, 0.20),
            (127 << 24) | 0xb0aca0,
        );
        if lod == 2 {
            // Flush tactile paving on the four corners, with separate
            // surface material. No raised obstacles on the driving lane.
            for sx in [-1.,1.]{for sz in [-1.,1.]{
                let q=vec3(if sx<0.{u.x+0.79}else{v.x-0.79},6.184,if sz<0.{u.y+0.79}else{v.y-0.79});
                m.quad(q-X*0.46-Z*0.46,q+X*0.46-Z*0.46,q+X*0.46+Z*0.46,q-X*0.46+Z*0.46,(133<<24)|0xcab16d);
            }}
            for axis in [X, Z] {
                let t = Y.cross(axis);
                let d = lift(v - u, 0.);
                for side in [-1., 1.] {
                    let p = lift((u + v) * 0.5, 6.15) + axis * (d.dot(axis) * 0.5 - 0.15) * side;
                    m.obb(
                        p,
                        axis * 0.31,
                        Y * 0.09,
                        t * (d.dot(t).abs() - 0.32),
                        (131 << 24) | 0xd6d3c7,
                    );
                    for k in [-22., 22.] {
                        let q = p - axis * 0.39 * side + t * k - Y * 0.142;
                        m.obb(q, axis * 0.41, Y * 0.014, t * 1., (113 << 24) | 0x1c2226);
                        for n in -5..=5 {
                            m.obb(
                                q + Y * 0.011 + t * (n as f32 * 0.083),
                                axis * 0.4,
                                Y * 0.011,
                                t * 0.024,
                                (113 << 24) | 0x7e7972,
                            );
                        }
                    }
                }
            }
        }
    }
    if s.district == District::Interchange {
        interchange::build(&s, lod, &mut m);
        #[cfg(feature="meridian-greenway")]
        greenway::build(&s,lod,&mut m);
    } else {
        architecture::buildings(&s, lod, &mut m);
        street::dress(&s, lod, &mut m);
        restaurants::build(&s,lod,&mut m);
        #[cfg(feature="city-life")]
        frontage::build(&s,lod,&mut m);
    }
    if i == -7 || i == 6 || j == -7 || j == 6 {
        coast::build(&s, lod, &mut m);
    }
    m
}

#[cfg(test)]
mod street_detail_tests {
    use super::*;

    #[test]
    fn detail_tiers_keep_real_signals_and_separate_glazing(){
        // Central retail block with deterministic shelters and storefronts.
        let id=(3+7)*14+(0+7);
        let near=sector(id,2);
        let middle=sector(id,1);
        let far=sector(id,0);
        let count=|m:&Mesh,material:u8|m.0.iter().filter(|v|v.c[3]==material).count();
        for k in 120..=125 {
            assert!(count(&near,k)>0&&count(&middle,k)>0,"signal lens must remain at medium distance");
        }
        assert!(count(&near,SHELTER_GLASS)>0&&count(&middle,SHELTER_GLASS)>0);
        assert_eq!(count(&far,SHELTER_GLASS),0);
        assert!(count(&near,SIGN)>0&&count(&near,131)>0&&count(&near,133)>0);
        assert!(count(&near,facades::STORE_GLASS)>0&&count(&near,171)>0&&count(&near,172)>0);
        assert!(count(&middle,facades::STOREFRONT)>0&&count(&middle,facades::STORE_GLASS)==0);

        for tri in near.0.chunks_exact(3){
            assert!(tri.iter().all(|v|v.p.iter().all(|x|x.is_finite())));
            if tri[0].c[3]==SIGN{
                assert!(tri.iter().all(|v|v.c[3]==SIGN&&v.c[2]==tri[0].c[2]&&v.c[2]<16));
            }
            if tri[0].c[3]==SHELTER_GLASS{
                assert!(tri.iter().all(|v|v.c[3]==SHELTER_GLASS));
                assert!((Vec3::from(tri[1].p)-Vec3::from(tri[0].p)).cross(Vec3::from(tri[2].p)-Vec3::from(tri[0].p)).length_squared()>0.001);
            }
        }
        eprintln!("Meridian retail vertices near/mid/far: {}/{}/{}",near.0.len(),middle.0.len(),far.0.len());
        assert!(near.0.len()<125_000&&middle.0.len()<16_000&&far.0.len()<6_000);
    }

    #[test]
    fn park_mesh_and_canopy_atlas_have_mobile_budgets(){
        let id=8*14+6;
        assert_eq!(address(id).district,District::Park);
        let near=sector(id,2);let mid=sector(id,1);let far=sector(id,0);
        let count=|m:&Mesh,k:u8|m.0.iter().filter(|v|v.c[3]==k).count();
        assert!(count(&near,greenery::CANOPY)>2000 && count(&mid,greenery::CANOPY)>0);
        assert!(count(&near,greenery::MULCH)>0 && count(&near,greenery::BLADES)>0);
        assert_eq!(count(&far,greenery::CANOPY),0);
        assert_eq!(count(&mid,greenery::BLADES),0);
        eprintln!("Greenery park vertices near/mid/far: {}/{}/{}",near.0.len(),mid.0.len(),far.0.len());
        assert!(near.0.len()<100_000&&mid.0.len()<20_000&&far.0.len()<5000);
        let mut d=jpeg_decoder::Decoder::new(&include_bytes!("../../assets/meridian/canopy_alpha.jpg")[..]);
        let a=d.decode().unwrap(); assert_eq!(a.len(),1024*1024*3);
        let coverage=a.chunks_exact(3).filter(|p|p[0]>120).count() as f32/(1024.*1024.);
        assert!((0.08..0.75).contains(&coverage),"{coverage}");
        let color=jpeg_decoder::Decoder::new(&include_bytes!("../../assets/meridian/canopy_color.jpg")[..]).decode().unwrap();
        assert_eq!(color.len(),a.len());
    }

    #[test]
    fn meridian_original_sign_atlas_decodes(){
        let mut d=jpeg_decoder::Decoder::new(&include_bytes!("../../assets/meridian/street_signs.jpg")[..]);
        let pixels=d.decode().unwrap();
        assert_eq!(pixels.len(),1024*512*3);
        let info=d.info().unwrap();
        assert_eq!((info.width,info.height),(1024,512));
    }
}

/// Offline compiler entry point, not enabled in a shipping Android build.
#[cfg(feature="asset-baker")]
pub fn bake_city_cache(path: &std::path::Path) -> std::io::Result<()> {
    stream_mesh::cache::bake(path)
}

/// Diagnostic adapter for the future Vulkan resident geometry arena. The
/// shipped streaming pipeline and its selected LODs are unchanged.
#[cfg(all(feature="vulkan-lab",not(target_arch="wasm32")))]
pub(crate) fn engine2_city_candidates()->Vec<crate::engine2::culling::Candidate>{
    use crate::engine2::culling::Candidate;
    // At most four independent CPU builders. Each thread releases a sector's
    // large geometry immediately after deriving its ranges. Joining in source
    // order keeps indirect ordering and packed offsets deterministic.
    let workers=std::thread::available_parallelism().map_or(1,|n|n.get()).clamp(1,4);
    let per=SECTORS.div_ceil(workers);
    let groups=std::thread::scope(|scope|{
        let jobs=(0..SECTORS).step_by(per).map(|start|scope.spawn(move ||{
            (start..(start+per).min(SECTORS)).map(|id|{
                let p=stream_mesh::prepare(id,2);
                let mut list=Vec::with_capacity(p.ranges.len()+p.glass_ranges.len());
                for (ranges,i,v) in [(&p.ranges,0usize,0usize),
                    (&p.glass_ranges,p.opaque.indices.len(),p.opaque.vertices.len())]{
                    for r in ranges{
                        let mut c=Candidate::new(r.bounds.lo,r.bounds.hi,r.count.try_into().unwrap(),(i+r.first).try_into().unwrap());
                        c.vertex_offset=v.try_into().unwrap();list.push(c);
                    }
                }
                (list,p.opaque.indices.len()+p.glass.indices.len(),p.opaque.vertices.len()+p.glass.vertices.len())
            }).collect::<Vec<_>>()
        })).collect::<Vec<_>>();
        jobs.into_iter().map(|j|j.join().expect("sector builder")).collect::<Vec<_>>()
    });
    let mut result=Vec::new();let mut base_i=0u32;let mut base_v=0i32;
    for (mut list,i,v) in groups.into_iter().flatten(){
        for c in &mut list {
            c.first_index=c.first_index.checked_add(base_i).expect("packed index offset");
            c.vertex_offset=c.vertex_offset.checked_add(base_v).expect("packed vertex offset");
        }
        result.extend(list);
        base_i=base_i.checked_add(i.try_into().expect("index count")).unwrap();
        base_v=base_v.checked_add(v.try_into().expect("vertex count")).unwrap();
    }
    result
}

/// The original city sector meshes with the existing initial Ultra ring
/// selection and the existing opaque/glass split. No fabricated geometry.
#[cfg(feature="vulkan-lab")]
pub(crate) fn engine2_opaque_geometry(eye:Vec3)->(crate::indexed::Geometry,Vec<crate::engine2::culling::Candidate>){
    let(g,c,_)=engine2_opaque_geometry_with_distances(eye);(g,c)
}
#[cfg(feature="vulkan-lab")]
pub(crate) fn engine2_opaque_geometry_with_distances(eye:Vec3)->(crate::indexed::Geometry,Vec<crate::engine2::culling::Candidate>,Vec<f32>){
    engine2_opaque_geometry_botanical(eye,false)
}
#[cfg(feature="vulkan-lab")]
pub(crate) fn engine2_opaque_geometry_botanical(eye:Vec3,botanical:bool)->(crate::indexed::Geometry,Vec<crate::engine2::culling::Candidate>,Vec<f32>){
    use crate::{indexed::Geometry,engine2::culling::Candidate};
    let mut order=(0..SECTORS).map(|id|(id,center(id).distance(eye.xz()))).collect::<Vec<_>>();
    order.sort_unstable_by(|a,b|a.1.total_cmp(&b.1));
    let mut geometry=Geometry::default();let mut commands=Vec::new();let mut distances=Vec::new();
    for (id,d) in order{
        let tier=render::engine2_initial_tier(d,2);
        if tier<0{continue}
        let p=if botanical{stream_mesh::prepare_botanical(id,tier as u8)}else{stream_mesh::prepare(id,tier as u8)};
        let base_i=geometry.indices.len() as u32;
        let base_v=geometry.vertices.len() as u32;
        distances.extend(std::iter::repeat(d).take(p.ranges.len()));
        commands.extend(p.ranges.iter().map(|r|Candidate::new(r.bounds.lo,r.bounds.hi,r.count as u32,base_i+r.first as u32)));
        geometry.vertices.extend(p.opaque.vertices);
        geometry.indices.extend(p.opaque.indices.into_iter().map(|i|base_v.checked_add(i).expect("city combined indices")));
    }
    (geometry,commands,distances)
}

#[cfg(feature="vulkan-lab")]
pub(crate) fn engine2_traffic_mesh(family:usize,lod:usize)->crate::mesh::Mesh{traffic_models::mesh(family,lod)}
#[cfg(feature="vulkan-lab")]
pub(crate) fn engine2_traffic_wheel(id:usize)->[f32;5]{traffic_models::wheel(id)}
#[cfg(feature="vulkan-lab")]
pub(crate) fn engine2_traffic_color(id:usize)->u32{automobiles::body(id).color}
#[cfg(feature="vulkan-lab")]
pub(crate) fn engine2_traffic_contact()->crate::mesh::Mesh{automobiles::contact_mesh()}
#[cfg(feature="vulkan-lab")]
pub(crate) fn engine2_parked()->Vec<traffic::Visible>{
    (0..196).flat_map(|i|street::parking(&address(i))).map(|a|traffic::Visible{pos:a.pos,yaw:a.yaw,id:a.id,angle:0.,brake:0.}).collect()
}


/// Same source sectors, distances, ordering and Ultra rings as the combined
/// migration mesh, but individually addressable for persistent GPU residency.
#[cfg(feature="vulkan-lab")]
pub(crate) fn engine2_city_specs(eye:Vec3)->Vec<(usize,u8,f32)>{
    let mut order=(0..SECTORS).map(|id|(id,center(id).distance(eye.xz()))).collect::<Vec<_>>();
    order.sort_unstable_by(|a,b|a.1.total_cmp(&b.1));
    order.into_iter().filter_map(|(id,d)|{
        let tier=render::engine2_initial_tier(d,2);
        (tier>=0).then_some((id,tier as u8,d))
    }).collect()
}
#[cfg(feature="vulkan-lab")]
pub(crate) fn engine2_prepare_city_sector(id:usize,tier:u8)->(crate::indexed::Geometry,Vec<crate::engine2::culling::Candidate>,Vec<crate::engine2::culling::Candidate>,crate::visibility::Bounds,Vec<[Vec3;4]>){
    use crate::engine2::culling::Candidate;
    let p=stream_mesh::prepare_botanical(id,tier);
    let mut g=p.opaque;
    let opaque=p.ranges.iter().map(|r|Candidate::new(r.bounds.lo,r.bounds.hi,r.count as u32,r.first as u32)).collect();
    let mut glass=vec![];
    if tier>=1{
        let base_v=g.vertices.len() as u32;
        let base_i=g.indices.len() as u32;
        glass=p.glass_ranges.iter().map(|r|Candidate::new(r.bounds.lo,r.bounds.hi,r.count as u32,base_i+r.first as u32)).collect();
        g.vertices.extend(p.glass.vertices);
        g.indices.extend(p.glass.indices.into_iter().map(|i|base_v+i));
    }
    (g,opaque,glass,p.bounds,p.walls)
}
/// Independent combined reference for the original transparent city layer.
#[cfg(all(feature="vulkan-lab",target_os="linux"))]
pub(crate) fn engine2_combined_city_glazing(eye:Vec3)->(crate::indexed::Geometry,Vec<crate::engine2::culling::Candidate>,Vec<f32>,Vec<crate::engine2::culling::Candidate>){
    use crate::engine2::culling::Candidate;
    let (mut g,opaque,distances)=engine2_opaque_geometry_botanical(eye,true);
    let mut glass=vec![];
    for(id,tier,d) in engine2_city_specs(eye).into_iter().rev(){
        if tier<1||d>430.{continue}
        let p=stream_mesh::prepare_botanical(id,tier);
        let base_i=g.indices.len() as u32;let base_v=g.vertices.len() as u32;
        glass.extend(p.glass_ranges.iter().map(|r|Candidate::new(r.bounds.lo,r.bounds.hi,r.count as u32,base_i+r.first as u32)));
        g.vertices.extend(p.glass.vertices);g.indices.extend(p.glass.indices.into_iter().map(|i|base_v+i));
    }
    (g,opaque,distances,glass)
}

#[cfg(feature="vulkan-lab")]
pub(crate) fn engine2_occluder(wall:[Vec3;4],eye:Vec3)->[glam::Vec4;5]{render::occluder(wall,eye)}
