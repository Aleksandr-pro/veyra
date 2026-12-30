// Four reserved garage bays. Only actual embedded model variants are
// enabled. An inactive vehicle is parked at its reserved spot, no duplicate
// active model or invisible blockers if a mesh is not installed.
use crate::{vehicle::VehicleId,garage,fleet_assets};
use glam::{vec2,Vec2};
pub const PARK_X:f32=538.85;
pub const PARK_YAW:f32=-std::f32::consts::FRAC_PI_2;
pub fn park_position(id:VehicleId)->Vec2{vec2(PARK_X,garage::BAY_Z[id as usize])}
pub fn parked(active:VehicleId)->impl Iterator<Item=VehicleId>{
    VehicleId::ALL.into_iter().filter(move|id|*id!=active&&fleet_assets::available(*id))
}
pub fn menu_layout(layout:Vec2)->(Vec2,f32,f32){
    let center=layout*0.5;
    let width=((layout.x-74.)/4.).min(278.);
    (center,width,width+10.)
}
pub fn card_centers(layout:Vec2)->[Vec2;4]{
    let(c,_,step)=menu_layout(layout);
    std::array::from_fn(|i|c+vec2((i as f32-1.5)*step,6.))
}
pub fn menu_hit(layout:Vec2,p:Vec2)->Option<VehicleId>{
    let(_,w,_)=menu_layout(layout);
    card_centers(layout).into_iter().position(|q|(p.x-q.x).abs()<w*0.5&&(p.y-q.y).abs()<157.).map(|i|VehicleId::ALL[i])
}
#[cfg(target_os="android")]
pub fn load(path:&std::path::Path)->Option<VehicleId>{
    let b=std::fs::read(path).ok()?;
    if b.len()==4&&b[0..3]==[b'V',b'F',1] {VehicleId::ALL.get(b[3] as usize).copied().filter(|id|fleet_assets::available(*id))}else{None}
}
#[cfg(target_os="android")]
pub fn save(path:&std::path::Path,id:VehicleId)->std::io::Result<()>{
    use std::io::Write;let temp=path.with_extension("tmp");let mut f=std::fs::File::create(&temp)?;
    f.write_all(&[b'V',b'F',1,id as u8])?;f.sync_data()?;drop(f);std::fs::rename(temp,path)
}
#[test]
fn four_cards_hit_exactly_and_park_at_four_bays(){
    for size in [vec2(1040.,720.),vec2(1440.,720.),vec2(1600.,720.)]{
        for (i,p) in card_centers(size).into_iter().enumerate(){assert_eq!(menu_hit(size,p),Some(VehicleId::ALL[i]));}
    }
    for id in VehicleId::ALL{
        assert_eq!(garage::bay(park_position(id)),Some(id as usize));
    }
}

// Soft contact patch underneath the parked bodies, blended with the floor.
pub fn parked_shadows(active:VehicleId,m:&mut crate::mesh::Mesh){
    use glam::{vec3,Vec3};use crate::mesh::Vertex;
    for id in parked(active){
        let spec=id.spec();let center=park_position(id);let h=garage::floor()+0.024;
        let point=|a:f32,k:f32|vec3(center.x+a.cos()*spec.length*0.48*k,h,center.y+a.sin()*spec.width*0.57*k);
        for j in 0..24{
            let a=j as f32*std::f32::consts::TAU/24.;let b=(j+1)as f32*std::f32::consts::TAU/24.;
            let v=|p:Vec3,alpha:u32|Vertex::new(p,Vec3::Y,(15<<24)|(alpha<<16));
            let mid=vec3(center.x,h,center.y);
            m.0.extend([v(mid,73),v(point(a,0.70),50),v(point(b,0.70),50),
                v(point(a,0.70),50),v(point(a,1.20),0),v(point(b,1.20),0),
                v(point(a,0.70),50),v(point(b,1.20),0),v(point(b,0.70),50)]);
        }
    }
}
