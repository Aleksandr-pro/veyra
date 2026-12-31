// Roadside private workshop: four real open bays. All dimensions in metres.
use glam::{vec2,vec3,Vec2,Vec3};
use crate::{mesh::*,road::{self,World,Material,Barrier,smooth}};
pub const CENTER:Vec2=Vec2::new(537.5,205.);
pub const BACK:f32=530.5;
pub const FRONT:f32=544.5;
pub const HALF_WIDTH:f32=8.8;
pub const DOOR_H:f32=2.85;
pub const EAVE:f32=4.25;
pub const BAY_Z:[f32;4]=[198.4,202.8,207.2,211.6];
pub const DOOR_W:f32=3.72;
pub const PIN:Vec2=CENTER;
pub const SPAWN:Vec2=Vec2::new(551.2,202.8);
const CEMENT:u32=56<<24;
const MARK:u32=57<<24;
const LIGHT:u32=58<<24;
const METAL:u32=47<<24;
const BRICK:u32=60<<24;
const DARK:u32=0x30383d;
const STEEL:u32=0x65717a;
pub const WINDOW_X:[f32;3]=[533.8,538.5,542.0];
pub const WINDOW_W:f32=2.18;
pub const WINDOW_LOW:f32=2.08;
pub const WINDOW_HIGH:f32=3.44;
pub const WINDOW_PLANE:[f32;2]=[CENTER.y-HALF_WIDTH,CENTER.y+HALF_WIDTH];
const FRAME:u32=0x383e43;
const FRAME_EDGE:u32=0x626d73;
const GLASS:u32=59<<24;
pub fn floor()->f32 {road::road_y(vec2(557.,205.))-0.025}
pub fn inside(p:Vec2)->bool {p.x>=BACK+0.16&&p.x<=FRONT-0.10&&(p.y-CENTER.y).abs()<HALF_WIDTH-0.15}
pub fn paved(p:Vec2)->bool {p.x>=BACK-0.20&&p.x<=558.5&&(p.y-CENTER.y).abs()<=HALF_WIDTH+0.50}
pub fn paved_at(p:Vec2,d:f32)->bool {paved(p)&&(p.x<=FRONT||d>road::DIRT_WIDTH+0.075)}
pub fn apron_height(p:Vec2)->f32 {floor()+(road::road_y(p)-floor())*smooth((p.x-FRONT)/11.8)}
// Smooth terrain below the slab and the paved entry; this is also the
// height-field from which the surrounding mesh and plant footing are built.
pub fn grade(p:Vec2,previous:f32)->f32 {
    let dx=(BACK-0.5-p.x).max(p.x-558.0).max(0.);
    let dz=((p.y-CENTER.y).abs()-(HALF_WIDTH+1.)).max(0.);
    let mixv=1.-smooth((dx*dx+dz*dz).sqrt()/5.5);
    previous+(apron_height(p)-0.075-previous)*mixv
}
pub fn near(p:Vec2)->bool {p.distance(CENTER)<35.}
pub fn wants_open(p:Vec2)->bool {p.x>BACK-3.&&p.x<FRONT+14.&&(p.y-CENTER.y).abs()<HALF_WIDTH+5.}
pub fn step_gate(open:f32,p:Vec2,dt:f32)->f32 {
    let target=if wants_open(p)|| (open>0.&&p.x>BACK-5.&&p.x<FRONT+17.&&(p.y-CENTER.y).abs()<HALF_WIDTH+7.) {1.}else{0.};
    (open+(target-open).clamp(-dt*0.42,dt*0.62)).clamp(0.,1.)
}
pub(crate) fn gate_barrier(open:f32,p:Vec2)->Option<Barrier> {
    if open*DOOR_H>=1.82 || (p.x-FRONT).abs()>5.5 || (p.y-CENTER.y).abs()>HALF_WIDTH+4. {return None;}
    Some(Barrier{upper:false,a:vec2(FRONT,CENTER.y-HALF_WIDTH),b:vec2(FRONT,CENTER.y+HALF_WIDTH),radius:0.06,kind:Material::Rail})
}
pub fn bay(p:Vec2)->Option<usize>{
    if !inside(p)||p.x<BACK+2.0||p.x>FRONT-2.0{return None;}
    BAY_Z.iter().position(|z|(p.y-z).abs()<1.65)
}
/// Two owned cars have their own garage bays. The unselected vehicle is
/// present physically and has collision; no purchase/unlock is required.
pub fn vehicle_slot(model:crate::physics::Vehicle)->Vec2{
    vec2(539.0,if model.is_x6(){BAY_Z[2]}else{BAY_Z[1]})
}
pub(crate) fn other_vehicle(model:crate::physics::Vehicle)->crate::physics::Vehicle{
    if model.is_x6(){crate::physics::Vehicle::Panther}else{crate::physics::Vehicle::X6}
}
pub(crate) fn parked_barrier(model:crate::physics::Vehicle,p:Vec2)->Option<Barrier>{
    let other=other_vehicle(model);let center=vehicle_slot(other);
    if p.distance_squared(center)>12.*12.{return None;}
    let half=if other.is_x6(){1.48}else{1.26};
    Some(Barrier{upper:false,a:center-Vec2::X*half,b:center+Vec2::X*half,
        radius:if other.is_x6(){1.0}else{0.98},kind:Material::Rail})
}
#[cfg(any(target_os="android",test))]
pub(crate) fn load_vehicle(path:&std::path::Path)->crate::physics::Vehicle{
    match std::fs::read_to_string(path).ok().as_deref().map(str::trim){
        Some("x6")=>crate::physics::Vehicle::X6,_=>crate::physics::Vehicle::Panther
    }
}
#[cfg(any(target_os="android",test))]
pub(crate) fn save_vehicle(path:&std::path::Path,model:crate::physics::Vehicle)->std::io::Result<()>{
    let tmp=path.with_extension("tmp");
    use std::io::Write;let mut file=std::fs::File::create(&tmp)?;file.write_all(if model.is_x6(){b"x6\n"}else{b"panther\n"})?;file.sync_data()?;drop(file);
    std::fs::rename(tmp,path)
}
#[cfg(test)]
#[test]
fn owned_vehicle_preference_round_trips_and_falls_back(){
    let dir=std::env::temp_dir().join(format!("veyra-garage-{}",std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();let p=dir.join("garage.v1");
    assert_eq!(load_vehicle(&p),crate::physics::Vehicle::Panther);
    save_vehicle(&p,crate::physics::Vehicle::X6).unwrap();
    assert_eq!(load_vehicle(&p),crate::physics::Vehicle::X6);
    std::fs::write(&p,"unknown").unwrap();assert_eq!(load_vehicle(&p),crate::physics::Vehicle::Panther);
    let _=std::fs::remove_dir_all(dir);
}
fn v(x:f32,y:f32,z:f32)->Vec3{vec3(x,floor()+y,z)}
fn boxp(m:&mut Mesh,x:f32,y:f32,z:f32,dx:f32,dy:f32,dz:f32,c:u32){m.block(v(x,y,z),vec3(dx,dy,dz),c);}
fn flat(m:&mut Mesh,x0:f32,x1:f32,z0:f32,z1:f32,y:f32,c:u32){
    m.quad(v(x0,y,z0),v(x0,y,z1),v(x1,y,z1),v(x1,y,z0),c);
}
// Segmented numerals painted onto real concrete and gate headers.
fn number(m:&mut Mesh,num:usize,center:Vec3,u:Vec3,up:Vec3,scale:f32,c:u32){
    const MASK:[u8;10]=[0b1111110,0b0110000,0b1101101,0b1111001,0b0110011,0b1011011,0b1011111,0b1110000,0b1111111,0b1111011];
    for (digit,off) in [(num/10,-0.37),(num%10,0.37)]{
        let p=center+u*off*scale;
        for (i,(a,b)) in [(0.,0.77),(0.28,0.42),(0.28,-0.42),(0.,-0.77),(-0.28,-0.42),(-0.28,0.42),(0.,0.)].into_iter().enumerate(){
            if MASK[digit.min(9)]&(1<<(6-i))==0{continue}
            let q=p+u*a*scale+up*b*scale;let (w,h)=if i==0||i==3||i==6{(0.54,0.10)}else{(0.10,0.64)};
            m.quad(q-u*w*scale*0.5-up*h*scale*0.5,q+u*w*scale*0.5-up*h*scale*0.5,q+u*w*scale*0.5+up*h*scale*0.5,q-u*w*scale*0.5+up*h*scale*0.5,c);
        }
    }
}
fn title(m:&mut Mesh,center:Vec3,space:f32){
    let u=-Vec3::Z;let up=Vec3::Y;
    // original angular VEYRA wordmark, drawn as metal stroke geometry
    let letters:[&[(f32,f32,f32,f32)];5]=[
        &[(-0.42,0.8,0.,-0.8),(0.,-0.8,0.42,0.8)],
        &[(-0.38,-0.8,-0.38,0.8),(-0.38,0.8,0.42,0.8),(-0.38,0.,0.29,0.),(-0.38,-0.8,0.42,-0.8)],
        &[(-0.42,0.8,0.,0.),(0.42,0.8,0.,0.),(0.,0.,0.,-0.8)],
        &[(-0.39,-0.8,-0.39,0.8),(-0.39,0.8,0.31,0.8),(0.31,0.8,0.42,0.1),(0.42,0.1,-0.39,0.1),(-0.05,0.1,0.42,-0.8)],
        &[(-0.45,-0.8,0.,0.8),(0.,0.8,0.45,-0.8),(-0.26,-0.13,0.26,-0.13)]
    ];
    for (i,lines) in letters.into_iter().enumerate(){let p=center+u*(i as f32-2.)*space*1.35;for &(a,b,c,d) in lines{
        m.pipe(p+(u*a+up*b)*space,p+(u*c+up*d)*space,space*0.063,space*0.063,LIGHT|0xffe1a4,5);
    }}
}
// True 310-mm-thick masonry wall with cut-through openings. Frames are
// separate aluminum extrusions, not opaque colored planes over solid brick.
fn side_wall(m:&mut Mesh,z:f32){
    let out=if z<CENTER.y{-1.}else{1.};
    let p=BRICK|0xab9c83;
    boxp(m,(BACK+FRONT)*0.5,WINDOW_LOW*0.5,z,14.,WINDOW_LOW,0.31,p);
    boxp(m,(BACK+FRONT)*0.5,(WINDOW_HIGH+4.16)*0.5,z,14.,4.16-WINDOW_HIGH,0.31,p);
    let mut edge=BACK;
    for x in WINDOW_X{
        let l=x-WINDOW_W*0.5;let r=x+WINDOW_W*0.5;
        boxp(m,(edge+l)*0.5,(WINDOW_LOW+WINDOW_HIGH)*0.5,z,l-edge,WINDOW_HIGH-WINDOW_LOW,0.31,p);
        edge=r;
        // A visible brick soldier-course lintel and sloping concrete sill.
        for k in 0..13{
            let t=l-0.065+(k as f32+0.5)*(WINDOW_W+0.13)/13.;
            boxp(m,t,WINDOW_HIGH+0.105,z+out*0.169,(WINDOW_W+0.13)/13.-0.010,0.19,0.050,
                tint(BRICK|0xa79279,0.92+0.045*(k%4)as f32));
        }
        let sill_y=WINDOW_LOW-0.025;
        boxp(m,x,sill_y-0.035,z+out*0.045,WINDOW_W+0.20,0.105,0.47,CEMENT|0xa2a19a);
        m.obb(v(x,sill_y+0.040,z+out*0.197),Vec3::X*(WINDOW_W+0.19),Vec3::Y*0.064,vec3(0.,-0.042,out*0.215),CEMENT|0xb1b0aa);
        boxp(m,x,sill_y-0.048,z+out*0.267,WINDOW_W+0.19,0.044,0.065,0x697379);
        // Recessed outer frame with 64-mm profile, muted graphite paint;
        // twin inner lips, rubber gasket and independent operable sash.
        let width=WINDOW_W-0.09;let h=WINDOW_HIGH-WINDOW_LOW-0.10;
        let y=(WINDOW_LOW+WINDOW_HIGH)*0.5;
        for q in [-1.,1.]{
            boxp(m,x+q*(width*0.5-0.034),y,z,0.068,h,0.145,FRAME);
            boxp(m,x,y+q*(h*0.5-0.034),z,width,0.068,0.145,FRAME);
            boxp(m,x+q*(width*0.5-0.066),y,z+out*0.081,0.019,h-0.10,0.022,FRAME_EDGE);
            boxp(m,x,y+q*(h*0.5-0.066),z+out*0.081,width-0.11,0.019,0.022,FRAME_EDGE);
        }
        // Two tall panes below, narrow ventilation transom above.
        let split=WINDOW_HIGH-0.39;
        boxp(m,x,(WINDOW_LOW+0.12+split)*0.5,z,0.050,split-WINDOW_LOW-0.12,0.126,FRAME);
        boxp(m,x,split,z,width-0.08,0.058,0.126,FRAME);
        boxp(m,x,split+0.024,z+out*0.070,width-0.12,0.012,0.024,FRAME_EDGE);
        for side in [-1.,1.]{
            // Separate vent sash seals and small real metal handle on the interior.
            boxp(m,x+side*0.49,split+0.151,z-out*0.079,0.026,0.17,0.026,FRAME_EDGE);
            boxp(m,x+side*0.49,split+0.151,z-out*0.103,0.078,0.027,0.030,0x989da0);
        }
    }
    boxp(m,(edge+FRONT)*0.5,(WINDOW_LOW+WINDOW_HIGH)*0.5,z,FRONT-edge,WINDOW_HIGH-WINDOW_LOW,0.31,p);
    // Exterior base flashing, expansion joints, corner piers and downpipe straps.
    boxp(m,(BACK+FRONT)*0.5,0.21,z,14.12,0.42,0.39,CEMENT|0x777d7c);
    boxp(m,(BACK+FRONT)*0.5,0.45,z+out*0.181,14.05,0.045,0.048,0x515c61);
    for x in [BACK+0.21,FRONT-0.21]{
        boxp(m,x,2.12,z+out*0.175,0.31,4.20,0.085,BRICK|0x9a8f7c);
        for y in [0.38,1.75,3.45]{
            boxp(m,x,y,z+out*0.212,0.34,0.042,0.058,STEEL);
        }
    }
    // Real shallow reveal with a continuous lighter inner plaster band.
    let sign=-out;
    boxp(m,537.5,0.61,z+sign*0.18,13.6,1.20,0.035,0x4e5e62);
    boxp(m,537.5,1.23,z+sign*0.20,13.6,0.07,0.042,MARK|0xcf9f56);
}
// Window glass intentionally stays OUT of opaque map and its shadow pass.
// One double-sided quad per actual pane: the room or landscape behind it is
// visible through the geometry, composited only after opaque scene depth.
pub(crate) fn glass(side:usize)->Mesh{
    let mut m=Mesh::default();let z=WINDOW_PLANE[side];let out=if side==0{-1.}else{1.};
    let split=WINDOW_HIGH-0.39;
    for x in WINDOW_X{
        let left=x-WINDOW_W*0.5+0.115;let right=x+WINDOW_W*0.5-0.115;
        let bottom=WINDOW_LOW+0.115;let top=WINDOW_HIGH-0.115;
        for (a,b,y0,y1) in [(left,x-0.031,bottom,split-0.032),(x+0.031,right,bottom,split-0.032),(left,right,split+0.032,top)]{
            let p=[v(a,y0,z),v(b,y0,z),v(b,y1,z),v(a,y1,z)];
            m.smooth(p,[Vec3::Z*out;4],GLASS|0xdce8e9);
        }
    }
    m
}

pub(super) fn build(m:&mut Mesh,w:&mut World) {
    let z0=CENTER.y-HALF_WIDTH;let z1=CENTER.y+HALF_WIDTH;
    // Clear grass over the footprint, entry and shoulder. Collision only
    // follows actual walls/piers and fixtures, no invisible building solid.
    for x in (529..=558).step_by(2){for z in (194..=216).step_by(2){w.clear_grass(vec2(x as f32,z as f32),1.75);}}
    for s in [z0,z1]{
        w.barrier(vec2(BACK,s),vec2(FRONT,s),0.17,Material::Masonry);
        side_wall(m,s);
    }
    w.barrier(vec2(BACK,z0),vec2(BACK,z1),0.17,Material::Masonry);
    boxp(m,BACK,2.08,205.,0.31,4.16,17.6,BRICK|0xa99f8c);
    boxp(m,BACK+0.18,0.69,205.,0.045,1.36,17.2,0x455359);
    boxp(m,BACK+0.21,1.38,205.,0.035,0.07,17.2,MARK|0xd3a55f);
    // True level concrete floor; rectangular entry graded into roadside.
    flat(m,BACK-0.18,FRONT,z0-0.18,z1+0.18,0.002,CEMENT|0xa2a29a);
    // Edge meets the actual curved dirt lane at its wheel-bearing shoulder.
    // Do not pave over the through road or leave a grass gap before the apron.
    let edge=|z:f32|{
        let(mut lo,mut hi)=(FRONT,558.5);
        for _ in 0..15 {let x=(lo+hi)*0.5;if w.road_distance(vec2(x,z))>road::DIRT_WIDTH+0.10{lo=x;}else{hi=x;}}
        (lo+hi)*0.5
    };
    for j in 0..32 {
        let a=z0-0.55+j as f32*(18.7/32.);let b=a+18.7/32.;
        let (xa,xb)=(edge(a),edge(b));
        let at=|t:f32,z:f32,end:f32|{let x=FRONT+(end-FRONT)*t;vec3(x,apron_height(vec2(x,z))+0.032,z)};
        for i in 0..24 {
            let t=i as f32/24.;let n=(i+1)as f32/24.;
            m.quad(at(t,a,xa),at(t,b,xb),at(n,b,xb),at(n,a,xa),CEMENT|0x999b91);
        }
        // Graded outer border follows the driveway itself; no raised curb in
        // the tyre path from this patch to the road.
    }
    for q in [532.7,537.0,541.5,548.1]{let y=if q>FRONT{apron_height(vec2(q,205.))-floor()}else{0.};flat(m,q-0.016,q+0.016,z0+0.12,z1-0.12,y+0.011,0x565d5c);}
    // Four equally sized portals, independent roller shutters and pylons.
    let mut cursor=z0;
    for (i,z) in BAY_Z.into_iter().enumerate(){
        let left=z-DOOR_W*0.5;let right=z+DOOR_W*0.5;
        let width=left-cursor;
        if width>0.01{
            boxp(m,FRONT,2.10,(cursor+left)*0.5,0.37,4.2,width,BRICK|0xb59b7d);
            w.barrier(vec2(FRONT,cursor),vec2(FRONT,left),0.16,Material::Masonry);
        }
        cursor=right;
        // Actual rails, roller housing and electric motor.
        for s in [-1.,1.]{
            boxp(m,FRONT-0.02,DOOR_H*0.5,z+s*(DOOR_W*0.5+0.065),0.17,DOOR_H,0.13,STEEL);
            boxp(m,FRONT+0.205,0.40,z+s*(DOOR_W*0.5+0.098),0.086,0.8,0.12,0x43494a);
            for j in 0..4{boxp(m,FRONT+0.252,0.12+j as f32*0.19,z+s*(DOOR_W*0.5+0.098),0.014,0.07,0.13,MARK|0xffbe4b);}
        }
        boxp(m,FRONT-0.12,DOOR_H+0.18,z,0.48,0.37,DOOR_W+0.27,METAL|0x5e696c);
        boxp(m,FRONT-0.28,DOOR_H+0.13,z+1.73,0.54,0.26,0.28,DARK);
        boxp(m,FRONT+0.20,3.24,z,0.10,0.34,0.92,DARK);
        number(m,i+1,v(FRONT+0.258,3.24,z),-Vec3::Z,Vec3::Y,0.20,LIGHT|0xf8d9a0);
        // Parking markings: wheel stops deliberately outside normal four
        // parking rectangles and only as visible rubber markers.
        for s in [-1.,1.]{flat(m,533.15,543.5,z+s*1.70-0.047,z+s*1.70+0.047,0.015,MARK|0xd7cdb3);}
        flat(m,533.15,533.24,z-1.7,z+1.7,0.015,MARK|0xd7cdb3);
        number(m,i+1,v(542.4,0.018,z),-Vec3::Z,-Vec3::X,0.53,MARK|0xbda883);
        for s in [-1.,1.]{boxp(m,533.42,0.063,z+s*0.76,0.16,0.126,0.52,0x272c30);}
        // Long warm-neutral LED bars and cross-truss behind each bay.
        for x in [534.5,541.1]{
            boxp(m,x,3.94,z,3.75,0.13,0.22,DARK);
            boxp(m,x,3.856,z,3.58,0.045,0.145,LIGHT|0xe1f5ff);
            for q in [-1.42,1.42]{boxp(m,x+q,4.06,z,0.045,0.29,0.045,STEEL);}
        }
    }
    boxp(m,FRONT,2.1,(cursor+z1)*0.5,0.37,4.2,z1-cursor,BRICK|0xb59b7d);
    w.barrier(vec2(FRONT,cursor),vec2(FRONT,z1),0.16,Material::Masonry);
    boxp(m,FRONT,3.64,205.,0.39,0.84,17.6,BRICK|0xa99982);
    boxp(m,FRONT+0.27,3.80,205.,0.14,0.64,6.2,DARK);
    title(m,v(FRONT+0.36,3.80,205.),0.30);
    // Fascia folded metal cap, rain drip edge and real panel seams.
    boxp(m,FRONT+0.285,4.08,205.,0.16,0.10,17.74,0x445059);
    boxp(m,FRONT+0.365,4.028,205.,0.08,0.035,17.78,STEEL);
    for z in [z0+0.15,200.6,205.,209.4,z1-0.15] {
        boxp(m,FRONT+0.369,4.08,z,0.018,0.097,0.025,0x272e35);
    }
    // Gabled corrugated steel roof. Structural rafters are visible inside.
    let ridge=5.64;let x0=BACK-0.48;let x1=FRONT+0.55;let zlo=z0-0.48;let zhi=z1+0.48;
    for (edge,s) in [(x0,-1.),(x1,1.)]{
        let a=v(edge,EAVE,zlo);let b=v(537.5,ridge,zlo);let c=v(537.5,ridge,zhi);let d=v(edge,EAVE,zhi);
        m.quad(a,b,c,d,METAL|0x52616a);m.quad(a-Vec3::Y*0.10,d-Vec3::Y*0.10,c-Vec3::Y*0.10,b-Vec3::Y*0.10,0x64727a);
        boxp(m,edge,EAVE-0.085,205.,0.16,0.18,18.56,0x35424a);
        for j in 0..62{let z=zlo+j as f32*(zhi-zlo)/61.;
            m.pipe(v(edge,EAVE+0.02,z),v(537.5,ridge+0.022,z),0.024,0.024,METAL|0x74818a,4);
        }
        boxp(m,edge+s*0.12,EAVE-0.13,205.,0.22,0.19,18.9,0x414b50);
        for z in [z0+0.35,z1-0.35]{m.pipe(v(edge+s*0.12,EAVE-0.19,z),v(edge+s*0.12,0.19,z),0.074,0.074,STEEL,8);}
    }
    for z in [z0,z1]{m.tri(v(x0,EAVE,z),v(x1,EAVE,z),v(537.5,ridge,z),METAL|0x697276);}
    boxp(m,537.5,ridge+0.025,205.,0.30,0.11,18.65,METAL|0x6f7c83);
    for z in [z0+0.43,200.6,205.,209.4,z1-0.43]{
        m.beam(v(BACK+0.16,4.06,z),v(FRONT-0.16,4.06,z),0.135,0.20,DARK);
        m.beam(v(BACK+0.10,4.12,z),v(537.5,ridge-0.16,z),0.15,0.18,STEEL);
        m.beam(v(FRONT-0.10,4.12,z),v(537.5,ridge-0.16,z),0.15,0.18,STEEL);
        for x in [534.,541.]{m.beam(v(x,4.06,z),v(537.5,ridge-0.16,z),0.095,0.09,STEEL);}
    }
    // Exterior lamps on the fascia and four short drainage channels.
    for z in BAY_Z {
        boxp(m,FRONT+0.27,3.04,z,0.31,0.14,0.47,DARK);
        boxp(m,FRONT+0.28,2.955,z,0.22,0.035,0.36,LIGHT|0xffdfa5);
        flat(m,FRONT+0.10,FRONT+0.29,z-1.72,z+1.72,0.025,0x444c4f);
        for j in 0..22{flat(m,FRONT+0.12,FRONT+0.27,z-1.68+j as f32*0.15,z-1.64+j as f32*0.15,0.03,STEEL);}
    }
}
// Roller slats actually rise into the fixed drum; visible geometry and
// collision threshold use exactly the same opening fraction.
pub(crate) fn doors(open:f32)->Mesh{
    let mut m=Mesh::default();let bottom=open.clamp(0.,1.)*DOOR_H;
    if bottom>=DOOR_H-0.004{return m}
    for z in BAY_Z {
        let mut y=bottom;
        while y<DOOR_H-0.004{
            let top=(y+0.123).min(DOOR_H);
            boxp(&mut m,FRONT,(y+top)*0.5,z,0.078,(top-y-0.008).max(0.004),DOOR_W-0.02,METAL|0x77848a);
            boxp(&mut m,FRONT+0.044,top-0.008,z,0.019,0.014,DOOR_W-0.035,0x46555e);y=top;
        }
        boxp(&mut m,FRONT,bottom+0.033,z,0.10,0.066,DOOR_W,0x30383c);
    }
    m
}

#[cfg(test)]
mod glass_tests {
    use super::*;
    #[test]
    fn both_facades_have_nine_separate_panes(){
        for side in 0..2{
            let m=glass(side);assert_eq!(m.0.len(),54);
            let sign=if side==0{-127}else{127};
            for v in &m.0 {
                assert_eq!(v.c[3],59);
                assert_eq!(v.n[2],sign);
                assert!((v.p[2]-WINDOW_PLANE[side]).abs()<0.0001);
                assert!(v.p[1]>floor()+WINDOW_LOW&&v.p[1]<floor()+WINDOW_HIGH);
            }
        }
    }
}
