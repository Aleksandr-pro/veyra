// Waterfront modules meet at shared chainage points. All distances in metres.
// Roadside collision is a continuous line, independent of the sea-wall profile.
use super::*;
const STONE: u32 = (112 << 24) | 0xbdbab1;
const IRON: u32 = (113 << 24) | 0x305361;
const WARM: u32 = (119 << 24) | 0xffdfaf;
const ICE: u32 = (119 << 24) | 0x6fe7ff;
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

fn fascia(m: &mut Mesh, a: Vec3, b: Vec3, lod: u8) {
    m.quad(a - Y * 8., b - Y * 8., b, a, tint(STONE, 0.58));
    if lod > 0 {
        m.beam(a - Y * 0.19, b - Y * 0.19, 0.31, 0.37, STONE);
        m.beam(a - Y * 0.41, b - Y * 0.41, 0.23, 0.072, ICE);
    }
}

fn guard(m: &mut Mesh, q: &Quay, lod: u8) {
    let Quay { a, b, n, .. } = *q;
    let t = (b - a).normalize();
    m.beam(a + Y * 0.31, b + Y * 0.31, 0.36, 0.62, STONE);
    if lod == 0 {
        return;
    }
    m.beam(a + Y * 1.05, b + Y * 1.05, 0.16, 0.11, IRON);
    let count = (a.distance(b) / 4.).ceil() as usize;
    for i in 0..count {
        let p = a.lerp(b, (i as f32 + 0.5) / count as f32);
        if lod == 2 {
            m.block(p + Y * 0.81, vec3(0.105, 0.41, 0.105), IRON);
            if i % 2 == 0 {
                let v = p + Y * 0.47 - n * 0.194;
                m.quad(
                    v - t * 0.24,
                    v + t * 0.24,
                    v + t * 0.24 + Y * 0.07,
                    v - t * 0.24 + Y * 0.07,
                    WARM,
                );
            }
        } else {
            m.quad(
                p - t * 0.08,
                p + t * 0.08,
                p + t * 0.08 + Y,
                p - t * 0.08 + Y,
                IRON,
            );
        }
    }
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
        let deck = if port { STONE } else { TILE };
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
            fascia(m, outer, edge, lod);
            inner = p;
            outer = edge;
        }
        if bridge {
            let end = if idx == 0 { a } else { b };
            fascia(m, end, end + n * 9., lod);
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
            fascia(m, u, v, lod);
        }
        let mid = a.lerp(b, 0.48);
        if beacon {
            lighthouse(m, mid + n * 27., lod)
        }
        if port {
            terminal(m, mid, n, t, lod, idx);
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
    let anchor = o + n * 32.;
    let roof = anchor + Y * 31.;
    let peak = roof + Y * 20. + n * 9.;
    if index % 2 == 0 {
        for side in [-1., 1.] {
            let offset = t * side * 7.;
            for sign in [-1., 1.] {
                let base = anchor + offset + n * sign * 12.;
                let foot = roof + offset + n * sign * 8.;
                let axis = foot - base;
                m.obb(
                    (foot + base) * 0.5,
                    axis,
                    t * 2.1,
                    axis.cross(t).normalize() * 2.,
                    RED,
                );
                if lod > 0 {
                    m.obb(base + Y * 1.2, t * 8., Y * 2.4, n * 3.6, IRON);
                }
            }
            let apex = peak + offset;
            m.block(apex - Y * 10., vec3(1.4, 20., 1.4), RED);
            if lod > 0 {
                let stay = |x| roof + offset + n * x;
                for d in [-19., 38., 63.] {
                    m.beam(stay(d), apex, 0.19, 0.25, IRON);
                }
                m.beam(stay(-24.), stay(66.), 0.92, 2., RED);
                m.beam(stay(-7.), apex, 0.95, 2.03, RED);
                m.block(apex, vec3(0.58, 0.77, 0.58), FLASH);
                m.beam(
                    anchor + offset - n * 11. + Y * 9.,
                    anchor + offset + n * 11. + Y * 9.,
                    1.3,
                    1.03,
                    RED,
                );
            }
        }
        m.obb(roof + n * 21., t * 14., Y * 1.84, n * 90., RED);
        m.obb(peak, t * 15.4, Y * 1.4, n * 1.4, RED);
        m.obb(roof - n * 17. + Y * 4., t * 10., Y * 6.34, n * 12., WHITE);
        if lod > 0 {
            let trolley = roof + n * 38.;
            m.obb(trolley - Y * 2., t * 14., Y * 2.3, n * 5., IRON);
            m.obb(
                trolley - Y * 4.44 + t * 5.,
                t * 2.94,
                Y * 2.68,
                n * 4.,
                (129 << 24) | 0x387784,
            );
            for sign in [-1., 1.] {
                m.block(
                    trolley + t * sign * 4. - Y * 9.,
                    vec3(0.12, 12., 0.12),
                    IRON,
                );
            }
            m.obb(trolley - Y * 15., t * 12., Y * 0.91, n * 2.7, 0xf7bc20);
        }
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
    let jet = o + n * 45. - Y * 5.11;
    m.obb(jet - n * 12., n * 27., Y * 0.85, t * 5., IRON);
    m.obb(jet + n * 3., n * 3., Y * 0.85, t * 37., IRON);
    m.beam(o - Y * 0.36, jet - n * 25.5, 3.8, 0.71, STONE);
    if lod == 0 {
        return;
    }
    for d in [-1., 1.] {
        m.beam(
            o + t * d * 1.83 + Y,
            jet - n * 25.5 + t * d * 1.83 + Y * 1.36,
            0.102,
            0.106,
            IRON,
        );
        m.beam(
            o + t * d * 1.83 + Y,
            jet - n * 25.5 + t * d * 1.83 + Y * 1.36,
            0.074,
            1.96,
            (129 << 24) | 0x437480,
        );
        for k in -1..=1 {
            let p = jet + n * 3. + t * d * (9.7 + 8.6 * k as f32);
            m.pipe(p - Y * 5., p + Y * 1.65, 0.31, 0.31, IRON, 5);
            m.block(p + Y * 1.78, vec3(0.43, 0.28, 0.43), WARM);
        }
        yacht(m, jet + t * d * 10. - n * 8. - Y * jet.y, n, t, d, lod);
    }
}

fn yacht(m: &mut Mesh, p: Vec3, n: Vec3, t: Vec3, side: f32, lod: u8) {
    let mast = p - n * 1.;
    let peak = mast + Y * (19. + side * 2.);
    let sail = if side < 0. { 0xf4eee1 } else { 0xec733b };
    m.block(mast.lerp(peak, 0.5), vec3(0.156, peak.y, 0.156), IRON);
    let ribs = [(-8., 0.13), (-4., 1.79), (1., 2.23), (6., 1.72)];
    for pair in ribs.windows(2) {
        let (x, w) = pair[0];
        let (z, r) = pair[1];
        let a = p + n * x + Y * 1.57;
        let b = p + n * z + Y * 1.57;
        m.quad(a - t * w, a + t * w, b + t * r, b - t * r, WHITE);
        for d in [-1., 1.] {
            let u = a + t * w * d;
            let v = b + t * r * d;
            m.quad(
                u,
                v,
                v - Y * 2.6 - t * d * r * 0.5,
                u - Y * 2.6 - t * d * w * 0.5,
                WHITE,
            );
            m.beam(u - Y * 0.27, v - Y * 0.27, 0.14, 0.28, IRON);
        }
    }
    let tail = p + n * 6. + Y * 1.57;
    m.quad(
        tail - t * 1.72,
        tail + t * 1.72,
        tail + t * 0.86 - Y * 2.6,
        tail - t * 0.86 - Y * 2.6,
        WHITE,
    );
    let boom = mast + Y * 4.1;
    let foot = boom + n * 6.;
    let luff = peak - Y * 0.51;
    let crease = boom + n * 3. + t * side * 0.69;
    m.tri(luff, boom, crease, sail);
    m.tri(luff, crease, foot, sail);
    m.tri(
        mast + Y * 3. - n * 0.44,
        luff - Y * 2. - n * 0.44,
        mast - n * 6.5 + Y * 2.37,
        0xf4e3c8,
    );
    if lod == 2 {
        m.beam(boom, foot, 0.16, 0.14, IRON);
        m.beam(peak, mast - n * 7. + Y * 1.57, 0.051, 0.052, IRON);
        m.obb(
            p + n + Y * 2.11,
            t * 2.55,
            Y * 1.11,
            n * 3.45,
            (129 << 24) | 0x354857,
        );
        m.obb(p + n + Y * 2.77, t * 2.82, Y * 0.28, n * 3.78, WHITE);
    }
}
