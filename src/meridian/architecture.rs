// Meridian. The same parcel subdivision drives the skyline, street LOD and
// foundation barriers. All facade heights are measured from the pavement.
use super::*;

const OFFICE: u32 = 110 << 24;
const STONE: u32 = 112 << 24;
const METAL: u32 = 113 << 24;
const SHOP: u32 = 114 << 24;
const LIT: u32 = 115 << 24;
const BRICK_WALL: u32 = 116 << 24;
const SHEET: u32 = 117 << 24;
const ROOF: u32 = (118 << 24) | 0x444a53;
const FRAME: u32 = METAL | 0x353c47;
const ALU: u32 = METAL | 0xa3aaab;
const BASE: f32 = 6.18;
const GLASS: [u32; 7] = [
    0x648ca2, 0x55898b, 0x7a8299, 0x55728a, 0x94857e, 0x8da8b2, 0x445f72,
];
const PLASTER: [u32; 6] = [0xd9c6af, 0xb4b4af, 0xc39978, 0xb47561, 0xded9cc, 0x919da4];
const NEON: [u32; 6] = [0x78f1ff, 0xff814c, 0xffcb86, 0xeee9df, 0xff5579, 0x68ffbb];

#[derive(Clone, Copy)]
struct Lot {
    p: Vec3,
    x: Vec3,
    z: Vec3,
    w: f32,
    d: f32,
    seed: u32,
    beacon: bool,
}

fn parcels(site: &Site, mut add: impl FnMut(Lot)) {
    let mut rng = Rng(site.seed | 1);
    let (rows, columns) = match site.district {
        District::Core => (2, 1),
        District::Retail => (2, 2 + (site.seed % 2) as i32),
        District::Residential => (2, if site.seed % 3 == 0 { 1 } else { 2 }),
        District::Port => (2, 1),
        _ => return,
    };
    let (axis, wide, deep) = if site.seed & 2 == 0 {
        (Z, 49., 41.)
    } else {
        (X, 41., 49.)
    };
    let split = rng.range(-0.17, 0.17) * deep;
    for row in 0..rows {
        let face = if row == 0 { -axis } else { axis };
        let lateral = Y.cross(face);
        let inner = if row == 0 { -split } else { split } + 2.;
        let mut start = -wide;
        for col in 0..columns {
            let end = if col + 1 == columns {
                wide
            } else {
                -wide + 2. * wide * (col + 1) as f32 / columns as f32 + rng.range(-4., 4.)
            };
            let back = inner + rng.range(0., 4.);
            let front = deep - rng.range(0., 1.6);
            let p = lift(site.center, BASE)
                + face * ((front + back) * 0.5)
                + lateral * ((start + end) * 0.5);
            add(Lot {
                p,
                x: lateral,
                z: face,
                w: (end - start) * 0.5 - 1.,
                d: (front - back) * 0.5,
                seed: rng.0.wrapping_mul(0xa511_e9b3),
                beacon: site.i == 0 && site.j == 1 && row == 1 && col == 0,
            });
            start = end;
        }
    }
}
// Actual parcel faces; furniture shares building footprints with collision.
#[cfg(feature="city-life")]
pub(super) fn frontage_faces(site:&Site)->Vec<(Vec3,Vec3,Vec3,f32,u32)>{
    let mut all=Vec::new();
    parcels(site,|l|{
      for (f,u,w) in [(l.z*l.d,l.x,l.w),(l.x*l.w,-l.z,l.d),(-l.x*l.w,l.z,l.d)]{
         all.push((l.p+f,u,f.normalize(),w,l.seed));
      }
    });
    all
}
#[cfg(feature="city-life")]
pub(super) fn footprint_clear(site:&Site,p:Vec2,half:Vec2,margin:f32)->bool{
    let mut clear=true;
    parcels(site,|l|{
       let h=(l.x*l.w).xz().abs()+(l.z*l.d).xz().abs();
       let d=(p-l.p.xz()).abs()-h-half-Vec2::splat(margin);
       if d.max_element()<0.{clear=false;}
    });
    clear
}
pub(super) fn solids(site: &Site, w: &mut World) {
    parcels(site, |l| {
        w.walls(l.p.xz(), (l.x * l.w).xz(), (l.z * l.d).xz())
    });
}

pub(super) fn buildings(site: &Site, lod: u8, m: &mut Mesh) {
    parcels(site, |lot| {
        let k = lot.seed as usize;
        let glass = OFFICE | GLASS[k % GLASS.len()];
        let accent = LIT | NEON[(k >> 9) % NEON.len()];
        let cladding = PLASTER[(k >> 13) % PLASTER.len()];
        let podium = match site.district {
            District::Core => 3.6 * (3. + ((k >> 11) % 4) as f32),
            District::Retail => 3.6 * (4. + ((k >> 11) % 7) as f32),
            District::Residential => 3.2 * (6. + ((k >> 11) % 13) as f32),
            District::Port => {
                freight(m, lot, lod);
                return;
            }
            _ => return,
        };
        let housing = matches!(site.district, District::Residential);
        let facade_style=facades::style(site.district,k);
        let lobby = if housing { 3.2 } else { 3.6 };
        let p = lot.p;
        let x = lot.x * lot.w;
        let z = lot.z * lot.d;
        let roof = p + Y * podium;
        let walls = if k & 8 == 0 {
            BRICK_WALL | 0x965c47
        } else if !housing&&k%4==1{
            facades::DARK_TILE|0x47535b
        } else {
            facades::CLADDING | cladding
        };
        // Frontage modules face the street even when the block is rotated.
        for (f, right, toward_street) in
            [(z, x, true), (-z, -x, false), (x, -z, true), (-x, z, true)]
        {
            let o = p + f;
            let n = f.normalize();
            let u = right.normalize();
            let width = right.length();
            let front=f==z;
            let long_side=width>25.;
            let facade=facades::Face{o,u,n,width:width*2.,base:lobby,kind:facade_style,seed:lot.seed.rotate_left(if front{0}else{11})};
            let upper=podium-lobby;
            if toward_street||housing{
                // Real jambs and physically recessed glazing in the floors
                // seen from the road. Higher floors use the same local grid
                // and relief shader, so LOD changes retain the exact pattern.
                let rows=if lod==2&&toward_street{
                    if front{if housing&&width<23.{3}else{2}}else if long_side{1}else{0}
                }else{0};
                facade.upper(m,upper,rows);
                if toward_street{facade.ribs(m,upper,lod);}
            }else{
                panel(m,o+Y*((podium+lobby)*0.5),right,Y*upper*0.5,walls);
            }
            let shopfront=toward_street&&(!housing||(front&&k%5==0));
            if shopfront&&lod>0{
                facades::storefront(m,o,u,n,width,lobby,lot.seed,lod);
            }else if housing{
                let ground=facades::Face{o,u,n,width:width*2.,base:0.,kind:facade_style,seed:lot.seed};
                ground.upper(m,lobby,if lod==2&&toward_street{1}else{0});
            }else{
                panel(m,o+Y*lobby*0.5,right,Y*lobby*0.5,if shopfront{SHOP|0x90a5aa}else{walls});
            }
            if lod==0{continue;}
            // Contrast belts and pilasters make corners legible at speed.
            panel(m, o + Y * lobby + n * 0.06, right, Y * 0.23, FRAME);
            panel(
                m,
                o + Y * (podium - 0.26) + n * 0.06,
                right,
                Y * 0.26,
                if housing { STONE | 0xe3d6c4 } else { ALU },
            );
            if lod < 2 || !toward_street {
                continue;
            }
            for sign in [-1., 1.] {
                m.obb(
                    o + right * sign + Y * podium * 0.5,
                    u * 0.56,
                    Y * podium,
                    n * 0.48,
                    if housing { walls } else { ALU },
                );
            }
            if housing&&front&&!shopfront{
                facades::residential_entry(m,o,u,n,lot.seed);
            }else if shopfront&&(front||long_side||width>9.){
                let label = (k >> 6) + usize::from(!front);
                entrance(m, o, u, n, width, lobby, accent, label);
            } else if !housing{
                m.obb(
                    o + n * 0.27 + Y * lobby,
                    right * 1.94,
                    Y * 0.22,
                    n * 0.94,
                    FRAME,
                );
            }
            if !housing && width > 14. {
                let h = lobby + 2.6;
                let blade = o + u * (width - 1.24) + Y * h + n * 0.98;
                m.obb(blade, n * 2.10, Y * 5.4, u * 0.28, FRAME);
                for side in [-1., 1.] {
                    let p=blade+u*side*0.16;
                    // Rotated original advertising art, not generic block glyphs.
                    sign_panel(m,p,Y*(2.45*side),n*0.84,((k>>6)%12)as u8);
                }
            }
            if housing&&(front||(long_side&&lot.seed%3==0&&f==x)){
                facade.balconies(m,upper,true);
            }
        }
        panel(m, roof, x, -z, ROOF);
        if matches!(site.district, District::Core) {
            tower(m, lot, lod, podium, glass, accent);
        } else if lod > 0 {
            let stair = roof + z * 0.46 - x * 0.34;
            m.obb(
                stair + Y * 1.45,
                lot.x * 5.,
                Y * 2.9,
                lot.z * 4.,
                SHEET | 0x929798,
            );
            if lod == 2 {
                vents(m, roof + x * 0.48, lot.x, lot.z);
                for side in [-1.,1.]{
                    m.obb(roof+x*side+Y*0.38,z*2.,Y*0.76,lot.x*0.22,facades::CLADDING|0xd9d4c6);
                    // Compacted rooftop service hatches, low parapet coping.
                    m.obb(roof+x*side+Y*0.79,z*2.,Y*0.08,lot.x*0.30,ALU);
                }
                for side in [-1., 1.] {
                    m.obb(
                        roof + z * side + Y * 0.22,
                        x * 2.,
                        Y * 0.44,
                        lot.z * 0.26,
                        STONE | cladding,
                    );
                }
            }
        }
    });
}
fn panel(m: &mut Mesh, o: Vec3, u: Vec3, v: Vec3, col: u32) {
    m.quad(o - u - v, o + u - v, o + u + v, o - u + v, col);
}

fn vents(m: &mut Mesh, p: Vec3, x: Vec3, z: Vec3) {
    for i in [-1., 1.] {
        let fan = p + x * i * 1.55;
        m.obb(fan + Y * 0.8, x * 2.52, Y * 1.6, z * 4.1, SHEET | 0x99a3a4);
        for j in [-1., 1.] {
            let a = fan + z * j + Y * 1.61;
            m.pipe(a, a + Y * 0.14, 0.82, 0.73, FRAME, 7);
        }
    }
}

fn entrance(m: &mut Mesh, o: Vec3, u: Vec3, n: Vec3, w: f32, h: f32, accent: u32, label: usize) {
    let store=label%12;
    // Portal, double doors and inset panels.
    m.obb(
        o + n * 0.105 + Y * 1.46,
        u * 3.56,
        Y * 2.92,
        n * 0.27,
        FRAME,
    );
    for s in [-1., 1.] {
        let door = o + u * s * 0.825 + n * 0.27;
        panel(m, door + Y * 1.4, u * 0.77, Y * 1.37, (136<<24) | 0x324551);
        m.obb(
            door - u * s * 0.59 + Y * 1.22 + n * 0.12,
            u * 0.069,
            Y * 0.97,
            n * 0.08,
            ALU,
        );
        m.obb(
            door + u * s * 1.16 + Y * 1.55,
            u * 0.15,
            Y * 3.1,
            n * 0.51,
            STONE | 0xd5ccb6,
        );
    }
    let canopy = o + Y * h + n * 0.85;
    let span = w.min(8. + (label % 6) as f32);
    m.obb(canopy, u * (span * 1.9), Y * 0.39, n * 1.93, FRAME);
    panel(m, canopy + n * 0.986, u * span * 0.935, Y * 0.048, accent);
    let board=o+Y*(h+0.94)+n*0.24;
    let sign_width=(span*1.16).clamp(3.4,7.0);
    m.obb(board,u*sign_width,Y*1.46,n*0.29,METAL|0x263039);
    sign_panel(m,board+n*0.152,u*(sign_width*0.47),Y*0.65,store as u8);
    // Purposeful construction details: narrow fascia, stone plinth,
    // real metal mullions and recessed door threshold.
    m.obb(o+n*0.16+Y*0.12,u*3.73,Y*0.23,n*0.47,STONE|0xa9a5a0);
    m.obb(o+n*0.35+Y*0.021,u*3.5,Y*0.042,n*0.62,ALU);
    for s in [-1.,1.]{
        let door=o+u*s*0.825+n*0.29;
        m.obb(door+Y*2.73,u*1.54,Y*0.095,n*0.09,ALU);
        m.obb(door+Y*0.16,u*1.54,Y*0.19,n*0.077,ALU);
        m.obb(door+u*s*0.68+Y*1.4,u*0.09,Y*2.70,n*0.08,ALU);
    }
    // Canopy segmented construction, warm recessed LED downlights.
    for k in -1..=1 {
        let q=canopy+u*k as f32*(span/2.0)-Y*0.204;
        panel(m,q,u*0.078,n*0.078,(119<<24)|0xffdfb7);
    }
}
// Feature towers use tapered, elliptical, split or terraced crowns. Tiers
// and offsets are identical across LODs. Only tessellation and trims change.
fn tower(m: &mut Mesh, l: Lot, lod: u8, base: f32, _glass: u32, accent: u32) {
    let mut rng = Rng(l.seed | 1);
    let style = if l.beacon { 4 } else { (l.seed >> 5) % 6 };
    let facade_kind=[facades::STONE_OFFICE,facades::CURTAIN,facades::STONE_OFFICE,facades::GRAPHITE,facades::CURTAIN,facades::GRAPHITE][style as usize];
    let height = if l.beacon {
        317.
    } else {
        rng.range(102., 245.)
    };
    let cap = if l.beacon { LIT | 0xffbc72 } else { accent };
    let spine = if style == 4 || style == 3 {
        METAL | 0xc89a63
    } else {
        ALU
    };
    let origin = l.p + l.x * rng.range(-7., 7.);
    let w = l.w * rng.range(0.53, 0.79);
    let d = l.d * 0.89;
    let round = style == 1 || style == 4;
    let count = if round {
        if lod == 0 {
            8
        } else {
            16
        }
    } else {
        4
    };
    let tiers = match style {
        2 => 3,
        3 => 2,
        4 => 3,
        _ => 1,
    };
    let mut top = origin;
    for tier in 0..tiers {
        let t = tier as f32 / tiers as f32;
        let t1 = (tier + 1) as f32 / tiers as f32;
        let low = base + (height - base) * t;
        let high = base + (height - base) * t1;
        let shape = |i: i32, upper: bool| {
            let j = i % count;
            let angle = TAU * j as f32 / count as f32;
            let (x, z) = if round {
                (angle.sin(), angle.cos())
            } else {
                [(-1., 1.), (1., 1.), (1., -1.), (-1., -1.)][j as usize]
            };
            let scale = match style {
                1 if upper => 0.83,
                2 => 1. - t * 0.55,
                3 => 1. - t * 0.87,
                4 => 1. - (if upper { t1 } else { t }) * 0.59,
                5 if upper => 0.73,
                _ => 1.,
            };
            let offset = if style == 3 { w * (1. - scale) } else { 0. };
            let roof = if upper {
                high + if style == 5 { z * 12. } else { 0. }
            } else {
                low
            };
            origin + l.x * (x * w * scale + offset) + l.z * (z * d * scale) + Y * roof
        };
        top = if style == 3 {
            origin + l.x * w * t * 0.87 + Y * high
        } else {
            origin + Y * high
        };
        for i in 0..count {
            let a = shape(i, false);
            let b = shape(i + 1, false);
            let c = shape(i + 1, true);
            let d = shape(i, true);
            let normal=(b-a).cross(d-a).normalize();
            let span=a.distance(b);
            let offset=if round{(i as f32*TAU*((w*w+(l.d*0.89).powi(2)).sqrt()*0.7071)/count as f32).rem_euclid(92.)}else{0.};
            let ns=if round{
                let radial=|p:Vec3|{let r=(p-origin).xz().normalize_or_zero();vec3(r.x,normal.y,r.y).normalize_or_zero()};
                [radial(a),radial(b),radial(c),radial(d)]
            }else{[normal;4]};
            facades::quad(m,[a,b,c,d],ns,[vec2(offset,low-base),vec2(offset+span,low-base),vec2(offset+span,high-base),vec2(offset,high-base)],facade_kind,l.seed.rotate_left(if round{1}else{i as u32*7}));
            if round {m.tri(top,d,c,ROOF);}
            if lod == 0 {
                continue;
            }
            let u = (b - a).normalize();
            if !round || i % 2 == 0 {
                let outward = normal * 0.30;
                let axis = (d - a).normalize();
                m.obb(
                    (d + a) * 0.5 + outward,
                    u * 0.81,
                    axis * a.distance(d),
                    normal * 0.95,
                    spine,
                );
                if lod == 2 {
                    panel(
                        m,
                        (d + a) * 0.5 + normal * 0.801,
                        u * 0.095,
                        (d - a) * 0.5,
                        cap,
                    );
                }
            }
            let divisions = if lod == 2 {
                ((high - low) / 26.).ceil() as usize
            } else {
                1
            };
            for j in 1..=divisions {
                let h = j as f32 / divisions as f32;
                let l = a.lerp(d, h) + normal * 0.21;
                let r = b.lerp(c, h) + normal * 0.21;
                let p = (l + r) * 0.5;
                panel(m, p - Y * 0.75, (r - l) * 0.5, Y * 0.75, if facade_kind==facades::STONE_OFFICE{facades::CLADDING|0xafa99b}else{FRAME});
                panel(
                    m,
                    p - Y * 0.29 + normal * 0.045,
                    (r - l) * 0.5,
                    Y * 0.19,
                    if j == divisions { cap } else { spine },
                );
            }
            if lod == 2 && !round && i % 2 == 0 && (style == 0 || style == 5) {
                for j in 0..4 {
                    let t = j as f32 / 4.;
                    let axes = (
                        a.lerp(d, t),
                        b.lerp(c, t),
                        a.lerp(d, t + 0.25),
                        b.lerp(c, t + 0.25),
                    );
                    for (from, to, k) in [(axes.0, axes.3, 0.42), (axes.1, axes.2, 0.68)] {
                        let dir = to - from;
                        m.obb(
                            (to + from) * 0.5 + normal * k,
                            dir,
                            normal.cross(dir).normalize() * 0.85,
                            normal * 0.32,
                            spine,
                        );
                    }
                }
            }
        }
        if !round {
            m.quad(
                shape(0, true),
                shape(1, true),
                shape(2, true),
                shape(3, true),
                ROOF,
            );
        }
    }
    if l.beacon || style == 2 || style == 4 {
        let antenna = top + Y * if l.beacon { 49. } else { 23. };
        m.pipe(
            top,
            antenna,
            if l.beacon { 3.2 } else { 1.16 },
            0.24,
            spine,
            if lod == 0 { 4 } else { 9 },
        );
        if lod > 0 {
            m.block(antenna, Vec3::splat(1.72), LIT | 0xff362b);
            m.obb(top + Y * 3., l.x * 9., Y * 6., l.z * 6., FRAME);
        }
    } else if lod > 0 && style != 5 {
        m.obb(top + Y * 3.5, l.x * 15., Y * 7., l.z * 8., SHEET | 0x60717a);
        if lod == 2 {
            vents(m, top + l.x * 13., l.x, l.z);
        }
    }
}

fn freight(m:&mut Mesh,l:Lot,lod:u8){
    warehouse::build(m,l.p,l.x,l.z,l.w,l.d,l.seed,lod);
}
pub(super) fn warehouse_view(site:&Site,close:bool)->(Vec2,f32){
    let mut result=None;
    parcels(site,|l|{
        if result.is_some(){return;}
        let front=l.p+l.z*l.d;
        let dist=if close{12.5}else{(if l.z.x.abs()>0.5{72.}else{64.})-(front.xz()-site.center).dot(l.z.xz())+1.2};
        let at=front+l.z*dist+l.x*if close{-l.w*0.35}else{-l.w*0.60};
        let look=front+l.x*if close{-l.w*0.20}else{l.w*0.11};
        result=Some((at.xz(),heading((look-at).xz().normalize())));
    });
    result.expect("port warehouse parcel")
}

pub(super) fn freight_lamps(site:&Site,out:&mut Vec<(Vec3,Vec3)>){
    if site.district!=District::Port{return;}
    parcels(site,|l|warehouse::fixtures(l.p,l.x,l.z,l.w,l.d,out));
}

#[cfg(test)]
mod warehouse_port_tests{
    use super::*;
    #[test]
    fn all_port_parcels_keep_mobile_tiers_and_fixture_positions(){
        let mut buildings=0;
        let mut max=[0usize;3];
        let mut lamps=Vec::new();
        for id in 0..196{
            let s=address(id);
            if s.district!=District::Port{continue;}
            parcels(&s,|lot|{
                buildings+=1;
                for lod in 0..=2{
                    let mut m=Mesh::default();freight(&mut m,lot,lod as u8);
                    max[lod]=max[lod].max(m.0.len());
                    assert!(m.0.iter().any(|v|v.c[3]==181));
                }
            });
            freight_lamps(&s,&mut lamps);
        }
        assert!(buildings>=48&&buildings<=60);
        assert!(max[0]<max[1]&&max[1]<max[2]&&max[2]<60000);
        assert!(lamps.len()>buildings*8);
        assert!(lamps.iter().all(|(p,n)|p.is_finite()&&n.is_finite()&&(n.length()-1.).abs()<0.001&&p.y>10.));
        eprintln!("Port: {buildings} warehouse lots, max per lot {:?} vertices, {} fixture positions",max,lamps.len());
    }
}

#[cfg(all(test,feature="city-life"))]
mod frontage_regression {
    use super::*;
    #[test]
    fn storefront_and_canopies_never_escape_their_actual_city_block(){
        for id in 0..196 {
            let s=address(id);
            if !matches!(s.district,District::Core|District::Retail|District::Residential){continue;}
            let mut m=Mesh::default();buildings(&s,2,&mut m);
            let limit=BLOCK*0.5;
            for v in &m.0{
                let xz=Vec3::from(v.p).xz();
                assert!((xz-s.center).abs().cmple(limit).all(),
                    "city block {id}, vertex {xz:?}, centre {:?}: geometry crossed the adjacent road",s.center);
            }
        }
    }
}
