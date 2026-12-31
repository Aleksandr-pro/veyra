// Waterfront modules meet at shared chainage points. All distances in metres.
// Roadside collision is a continuous line, independent of the sea-wall profile.
use super::*;
const STONE: u32 = (112 << 24) | 0xbdbab1;
const IRON: u32 = (113 << 24) | 0x305361;
const WARM: u32 = (119 << 24) | 0xffdfaf;
const TILE: u32 = (127 << 24) | 0xd3c9ba;
const RED: u32 = (113 << 24) | 0xd64b24;
const WHITE: u32 = (113 << 24) | 0xeee8e1;
const FLASH: u32 = (115 << 24) | 0xff321a;

struct Quay {
    a: Vec3,
    b: Vec3,
    n: Vec3,
    idx: i32,
}

fn spans(i: i32, j: i32, mut f: impl FnMut(Quay)) {
    let x = |i: i32| 100. + 144. * i as f32 + 9. * (i / 7) as f32;
    let z = |j: i32| -2304. + 128. * j as f32 + 9. * (j / 7) as f32;
    if i == -7 || i == 6 {
        let s = if i < 0 { -7 } else { 7 };
        f(Quay {
            a: vec3(x(s), 6., z(j)),
            b: vec3(x(s), 6., z(j + 1)),
            n: X * s.signum() as f32,
            idx: j,
        });
    }
    if j == -7 || j == 6 {
        let s = if j < 0 { -7 } else { 7 };
        let v = |x| vec3(x, 6., z(s));
        let a = if j == 6 && i == 0 { 109.18 } else { x(i) };
        let b = if j == 6 && i == -1 { 90.82 } else { x(i + 1) };
        f(Quay {
            a: v(a),
            b: v(b),
            n: Z * s.signum() as f32,
            idx: i,
        });
    }
}
fn luminaire(p: Vec3, n: Vec3) -> Vec3 {
    p + n * 0.52 + Y * 6.62
}
pub(super) fn solids(w: &mut World) {
    for i in -7..=6 {
        for j in -7..=6 {
            spans(i, j, |q| {
                w.barrier(q.a.xz(), q.b.xz(), 0.18, Material::Rail);
                w.lamps.push(luminaire(q.a.lerp(q.b, 0.5), q.n));
            });
        }
    }
}

pub(super) fn crane_lamps()->Vec<Vec3>{
    let mut lights=Vec::new();
    for i in -7..=6{for j in -7..=6{
        spans(i,j,|q|{
            let port=(q.n == -X && q.idx<=0)||(q.n == -Z && q.idx<=-4);
            if port&&q.idx%2==0{
                let t=(q.b-q.a).normalize();
                lights.extend(crane::floodlights(q.a.lerp(q.b,0.48)+q.n*32.,t,q.n));
            }
        });
    }}
    lights
}

fn guard(m: &mut Mesh, q: &Quay, lod: u8) {
    let Quay { a, b, n, idx } = *q;
    let t = (b - a).normalize();
    let port=(n == -X && idx <= 0)||(n == -Z && idx <= -4);
    harbor::guard(m,a,b,n,lod,port);
    if lod == 0 { return; }
    for u in [0.16, 0.5, 0.84] {
        let p = a.lerp(b, u);
        let foot = p + n * 2.15;
        let crown = foot + Y * 6.89;
        let lens = luminaire(p, n);
        if lod == 2 {
            m.pipe(foot, crown, 0.145, 0.078, IRON, 5);
            m.beam(crown, lens + Y * 0.17, 0.32, 0.18, IRON);
        } else {
            m.quad(
                foot - t * 0.13,
                foot + t * 0.13,
                crown + t * 0.13,
                crown - t * 0.13,
                IRON,
            );
        }
        m.beam(lens, lens + n * 1.57, 0.269, 0.168, WARM);
    }
}

pub(super) fn build(site: &Site, lod: u8, m: &mut Mesh) {
    spans(site.i, site.j, |q| {
        guard(m, &q, lod);
        let Quay {
            mut a,
            mut b,
            n,
            idx,
        } = q;
        let t = (b - a).normalize();
        let port = (n == -X && idx <= 0) || (n == -Z && idx <= -4);
        let bridge = n == Z && (-1..=0).contains(&idx);
        if bridge {
            // The flared concrete shoulders of the bridge are 1.76 m wider than the rails.
            if idx == 0 {
                a += X * 1.76;
            } else {
                b -= X * 1.76;
            }
        }
        let hash =
            (idx * 13 + if n.x != 0. { 9 } else { 0 } + if n == Z || n == X { 5 } else { 0 })
                .rem_euclid(17);
        let beacon = (n == Z && idx == 1) || (n == -Z && idx == 4);
        let marina = !port && !beacon && (hash % 4 == 1 || (n == Z && idx == -1));
        let depth = if port {
            52.
        } else if beacon {
            43.
        } else {
            14. + 1.35 * hash as f32
        };
        let deck = if port { (190<<24)|0xb2b2a7 } else { TILE };
        let mut outer = a + n * 9.;
        let mut inner = a;
        for (u, d) in [(0.24, depth), (0.72, depth), (1., 9.)] {
            let p = a.lerp(b, u);
            let edge = p + n * d;
            if t.cross(n).y > 0. {
                m.quad(inner, p, edge, outer, deck)
            } else {
                m.quad(outer, edge, p, inner, deck)
            }
            harbor::wall(m, outer, edge, n, lod, port);
            inner = p;
            outer = edge;
        }
        if bridge {
            let end = if idx == 0 { a } else { b };
            harbor::wall(m, end, end + n * 9., if idx==0{-t}else{t}, lod, false);
        }
        if n.x != 0. && (idx == -7 || idx == 6) {
            let (p, d) = if idx < 0 { (a, -Z) } else { (b, Z) };
            let u = p + n * 9.;
            let v = p + d * 9.;
            if n.cross(d).y > 0. {
                m.tri(p, u, v, deck)
            } else {
                m.tri(p, v, u, deck)
            }
            harbor::wall(m, u, v, n+d, lod, port);
        }
        let mid = a.lerp(b, 0.48);
        if beacon {
            lighthouse(m, mid + n * 27., lod)
        }
        if port {
            terminal(m, mid, n, t, lod, idx);
            let berth_a=a.lerp(b,0.24)+n*depth;
            let berth_b=a.lerp(b,0.72)+n*depth;
            harbor::berth(m,berth_a,berth_b,n,lod);
            port_vessels(m,berth_a,berth_b,n,t,idx,lod);
        }
        if marina {
            pier(m, mid + n * depth, n, t, lod);
        }
        if lod == 2 && !port {
            // Staggered beds set back from the pedestrian promenade.
            for side in [-1., 1.] {
                let p = mid + n * 6.4 + t * side * 37.;
                m.obb(p + Y * 0.35, t * 19., Y * 0.7, n * 3.7, STONE);
                m.obb(
                    p + Y * 0.82,
                    t * 18.4,
                    Y * 0.29,
                    n * 3.1,
                    (126 << 24) | 0x618146,
                );
                for i in [-1., 0., 1.] {
                    let foot = p + t * i * 6.;
                    if restaurants::index(site).is_some(){
                        // The dining waterfront has real 3D landscaped trees,
                        // not the formerly flat rectangular palm cards.
                        greenery::tree(m,foot+Y*0.92,5.9+side*i,((idx as f32*0.77+i*1.31+side*0.49)%TAU+TAU)%TAU,false,true);
                        continue;
                    }
                    let palm = foot + Y * (5.9 + side * i);
                    m.pipe(foot, palm, 0.18, 0.086, (36 << 24) | 0x664935, 4);
                    for v in [n, t, n + t, n - t] {
                        let r = v.normalize() * 2.49;
                        m.quad(
                            palm - r - Y * 2.,
                            palm + r - Y * 2.,
                            palm + r + Y * 3.,
                            palm - r + Y * 3.,
                            (33 << 24) | 0x547443,
                        );
                    }
                }
            }
        }
    })
}

fn lighthouse(m: &mut Mesh, p: Vec3, lod: u8) {
    // Tapered shaft. Open bands share edge rings instead of overlapping caps.
    let sides = 8 + 6 * lod as i32;
    let rings = [
        (0., 6.8, STONE),
        (2., 6.8, STONE),
        (2.3, 4.65, WHITE),
        (9., 4., RED),
        (16., 3.38, WHITE),
        (23., 2.92, RED),
        (30., 2.48, WHITE),
        (31., 4.12, IRON),
        (31.7, 4.12, IRON),
        (31.7, 2.3, WARM),
        (35.2, 2.3, IRON),
        (35.5, 2.83, RED),
        (38., 0., RED),
    ];
    for i in 0..sides {
        let dir = |i| lift(forward(TAU * i as f32 / sides as f32), 0.);
        let u = dir(i);
        let v = dir(i + 1);
        for pair in rings.windows(2) {
            let (y, r, col) = pair[0];
            let (h, s, _) = pair[1];
            let a = p + Y * y;
            let b = p + Y * h;
            if s == 0. {
                m.tri(a + u * r, b, a + v * r, col)
            } else {
                m.quad(a + u * r, b + u * s, b + v * s, a + v * r, col)
            }
        }
        if lod > 0 {
            m.beam(
                p + u * 3.91 + Y * 32.8,
                p + v * 3.91 + Y * 32.8,
                0.12,
                0.11,
                IRON,
            );
            m.block(p + u * 3.91 + Y * 32.2, vec3(0.12, 1.2, 0.12), IRON);
            if i % 2 == 0 {
                m.block(p + u * 2.3 + Y * 33.45, vec3(0.14, 3.5, 0.14), IRON)
            }
        }
    }
    m.block(p + Y * 38., vec3(0.59, 0.75, 0.59), FLASH);
}

// Ship-to-shore gantry with a cantilever and twin cable stays.
fn terminal(m: &mut Mesh, o: Vec3, n: Vec3, t: Vec3, lod: u8, index: i32) {
    if index % 2 == 0 {
        crane::build(m,o+n*32.,t,n,lod,index);
    }
    let colors = [0x92382d, 0x1b6378, 0x986135, 0x4f7a6c, 0xd1c8ba, 0x384756];
    for side in [-1., 1.] {
        for i in 0..3 {
            for j in 0..2 {
                let stack = o + t * side * (22. + i as f32 * 13.) + n * (10. + j as f32 * 3.);
                for k in 0..1 + (i + j + index).rem_euclid(3) {
                    let id = (i * 3 + j * 2 + k + index).rem_euclid(6) as usize;
                    let serial=(index+8) as u32*10000+(if n.x!=0.{1}else{2})*1000+(if side>0.{500}else{0})+i as u32*100+j as u32*10+k as u32;
                    // The rear row's hidden lower tiers retain the complete
                    // medium model; exposed upper containers keep true folds.
                    let front_height=1+(i+index).rem_euclid(3);
                    let detail=if j==1&&k<front_height{lod.min(1)}else{lod};
                    containers::build(m,stack+Y*(k as f32*2.6),t,n,colors[id],detail,serial,side);
                }
            }
        }
    }
}

fn pier(m: &mut Mesh, o: Vec3, n: Vec3, t: Vec3, lod: u8) {
    let jet=harbor::marina(m,o,n,t,lod);
    for d in [-1.,1.] {
        let p=jet+t*d*10.-n*8.-Y*jet.y;
        if d<0.{crate::vessels::yacht(m,p,n,t,d,lod,1.,false);}else{crate::vessels::motor_yacht(m,p,n,t,lod);}
    }
    // A separate sailing yacht offshore; moored ones have their sails stowed.
    let sail=jet+n*58.+t*22.-Y*jet.y;
    crate::vessels::yacht(m,sail,n,t,-1.,lod.min(1),0.86,true);
}
fn port_vessels(m:&mut Mesh,a:Vec3,b:Vec3,n:Vec3,t:Vec3,idx:i32,lod:u8){
    let mid=a.lerp(b,0.5);
    let cargo=(n == -X && (idx == -2 || idx == -4))||(n == -Z && idx == -6);
    let tug=(n == -X && (idx == -1 || idx == 0))||(n == -Z && idx == -5);
    if cargo {
        // A small 58m coaster fits completely inside the deep straight berth
        // and rests alongside the existing fenders. No terrain or barrier edits.
        let o=mid+n*7.02-Y*mid.y;
        crate::vessels::cargo(m,o,t,n,lod);
        let colors=[0x92382d,0x1b6378,0x986135,0x4f7a6c,0xd1c8ba,0x384756];
        for bay in 0..3{
            let z=-17.2+bay as f32*12.45;
            let top=if bay==0{5.18}else{4.70};
            let bottom=4.42;
            let axis=if t.cross(Y).dot(n)>0.{t}else{-t};
            m.obb(o+t*z+Y*((top+bottom)*0.5),axis*12.25,Y*(top-bottom),n*7.88,(198<<24)|0x505a58);
            for row in -1..=1{
                let z=-17.2+bay as f32*12.45;
                for level in 0..if row==0{2}else{1}{
                    let top=if bay==0{5.18}else{4.70};
                    let p=o+t*z+n*(row as f32*2.58)+Y*(top+level as f32*2.60);
                    let id=(bay*3+row+1+idx+level).rem_euclid(6)as usize;
                    containers::build(m,p,t,n,colors[id],lod.min(1),id as u32+100,1.);
                }
            }
        }
        for s in [-1.,1.]{
            let count=(a.distance(b)/12.).round().max(3.);
            let land=mid+t*(s*a.distance(b)*(0.5-0.5/count))-n*1.65+Y*0.72;
            let aboard=if s<0.{o-t*24.5-n*1.82+Y*5.92}else{o+t*25.-n*3.0+Y*5.59};
            crate::vessels::mooring(m,land,aboard,lod);
        }
    }
    if tug{
        let o=mid+n*5.02-Y*mid.y;
        crate::vessels::tug(m,o,t,n,lod);
        for s in [-1.,1.]{
          let count=(a.distance(b)/12.).round().max(3.);
          let land=mid+t*s*(a.distance(b)/count)-n*1.65+Y*0.72;
          let aboard=o+t*s*8.3-n*2.45+Y*(if s<0.{3.29}else{2.66});
          crate::vessels::mooring(m,land,aboard,lod);
        }
    }
}
