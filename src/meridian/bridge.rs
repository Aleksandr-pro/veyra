// Meridian Crossing. Stations increase northwards, in metres. Structural
// modules meet at the same positions for all levels of detail.
use super::*;

const PIER: u32 = (112 << 24) | 0xc4c6be;
const ENAMEL: u32 = (113 << 24) | 0x226074;
const BOX: u32 = (113 << 24) | 0x3a515c;
const WIRE: u32 = (113 << 24) | 0xe9e2ce;
const COPPER: u32 = (113 << 24) | 0xcc572a;
const LAMP: u32 = (119 << 24) | 0xffdd97;
const EDGE: u32 = (119 << 24) | 0x48ceff;
const RED: u32 = (115 << 24) | 0xff3116;
const WHITE: u32 = (128 << 24) | 0xe5e6d9;
const YELLOW: u32 = (128 << 24) | 0xffb038;
const TOWERS: [f32; 3] = [210., 546., 882.];

pub fn deck(z: f32) -> f32 {
    let s = -316. - z;
    let start = road_y(vec2(100., -316.));
    start + (21. - start) * smooth((s - 12.) / 330.) - 15. * smooth((s - 666.) / 378.)
}
fn pt(s: f32, x: f32, y: f32) -> Vec3 {
    vec3(100. + x, deck(-316. - s) + y, -316. - s)
}
fn lamp_pos(s: f32, side: f32) -> Vec3 {
    pt(s, side * 6.87, 8.42)
}

pub(super) fn solids(w: &mut World) {
    for side in [-1., 1.] {
        // Keep gaps free on both junctions.
        w.barrier(
            vec2(100. + side * 9.18, -328.),
            vec2(100. + side * 9.18, -1399.),
            0.20,
            Material::Rail,
        );
        for i in 0..26 {
            w.lamps.push(lamp_pos(21. + i as f32 * 42., side));
        }
    }
}

// Orthogonal cross section for both the vertical and raking legs.
fn brace(m: &mut Mesh, a: Vec3, b: Vec3, width: f32, depth: f32, paint: u32) {
    let axis = b - a;
    m.obb(
        (a + b) * 0.5,
        axis.cross(Z).normalize() * width,
        axis,
        Z * depth,
        paint,
    )
}
fn pylon(m: &mut Mesh, s: f32, lod: u8) {
    let center = pt(s, 0., 0.);
    let top = if s == 546. { 95. } else { 78. };
    let pile = center - Y * center.y;
    m.block(pile - Y * 1.8, vec3(34., 7.8, 19.), BOX);
    m.block(pile + Y * 2.5, vec3(31., 1.3, 16.), PIER);
    m.block(center - Y * 2.97, vec3(27.4, 2., 9.), PIER);
    m.block(center + Y * (top * 0.77), vec3(9.2, 4.5, 4.3), ENAMEL);
    for side in [-1., 1.] {
        let out = X * side;
        let base = pile + out * 6.6;
        let knee = center + out * 14.4 + Y * 16.;
        let apex = center + out * 2. + Y * top;
        let spur = apex + out * 2.4 + Y * 11.;
        brace(m, base, knee, 4., 7.4, PIER);
        brace(m, knee, apex, 3.3, 5.1, PIER);
        brace(m, apex, spur, 2.65, 4.25, ENAMEL);
        m.block(spur, vec3(2.9, 0.71, 4.5), RED);
        for face in [-1., 1.] {
            let d = Z * face * 2.60;
            brace(m, knee + d, apex + d, 1.39, 0.18, ENAMEL);
            if lod > 0 {
                brace(m, knee + d * 1.045, apex + d * 1.045, 0.28, 0.116, EDGE);
                let offset = Z * face * 3.76;
                brace(m, base + offset, knee + offset, 1.42, 0.22, ENAMEL);
                brace(
                    m,
                    knee - out * 0.95 + d * 1.01,
                    apex - out * 0.95 + d * 1.01,
                    0.27,
                    0.19,
                    COPPER,
                );
            }
        }
    }
}

// Open triangular stay tube. No face-on billboard and no end caps hidden
// inside the anchorage. The far ribbon keeps a visible cross section.
fn cable(m: &mut Mesh, a: Vec3, b: Vec3, thick: f32, lod: u8, paint: u32) {
    let axis = (b - a).normalize();
    let u = axis.cross(X).normalize() * thick;
    let v = axis.cross(u);
    if lod == 0 {
        m.quad(a - u, a + u, b + u, b - u, paint);
        m.quad(a - v, a + v, b + v, b - v, paint);
        return;
    }
    let points = [u, v * 0.866 - u * 0.5, -v * 0.866 - u * 0.5, u];
    for pair in points.windows(2) {
        m.quad(a + pair[0], a + pair[1], b + pair[1], b + pair[0], paint);
    }
}
fn stays(m: &mut Mesh, s: f32, side: f32, start: f32, end: f32, lod: u8) {
    let center = pt(s, 0., 0.);
    let top = if s == 546. { 95. } else { 78. };
    let knee = center + X * (side * 14.4) + Y * 16.;
    let apex = center + X * (side * 2.) + Y * top;
    for direction in [-1., 1.] {
        for i in 0..11 {
            let angle = i as f32 / 10.;
            let station = s + direction * (24. + 132. * angle);
            if !(start..end).contains(&station) {
                continue;
            }
            let base = pt(station, side * 10.38, 0.32);
            let upper = knee.lerp(apex, 0.425 + 0.56 * angle) + Z * (-2.61 * direction);
            let painted = i == 0 || i == 10;
            cable(
                m,
                base,
                upper,
                if painted { 0.235 } else { 0.142 },
                lod,
                if painted { COPPER } else { WIRE },
            );
            if lod == 2 {
                let tip = base + (upper - base).normalize() * 2.65;
                m.pipe(base, tip, 0.43, 0.29, BOX, 5);
                m.block(base, vec3(0.94, 0.96, 1.18), ENAMEL);
            }
        }
    }
}

fn lamp(m: &mut Mesh, s: f32, side: f32, lod: u8) {
    let a = pt(s, side * 9.66, 0.05);
    let b = a + Y * 7.54;
    let c = pt(s, side * 8.28, 8.55);
    let d = lamp_pos(s, side);
    brace(m, a, b, 0.20, 0.20, BOX);
    brace(m, b, c, 0.16, 0.16, BOX);
    m.block((c + d) * 0.5, vec3(1.62, 0.206, 0.36), ENAMEL);
    m.block(d - Y * 0.075, vec3(1.02, 0.136, 0.39), LAMP);
    if lod == 2 {
        m.block(a + Y * 0.83, vec3(0.39, 1.62, 0.39), BOX);
        m.block(a + Y * 1.51, vec3(0.42, 0.16, 0.42), LAMP);
    }
}

pub(super) fn section(k: i32, lod: u8, m: &mut Mesh) {
    let start = k as f32 * 84.;
    let end = (start + 84.).min(1083.);
    // Six-metre chords differ from the contact grade by less than 3 mm beyond the approach.
    for i in 0..14 {
        let s = start + 6. * i as f32;
        let t = (s + 6.).min(end);
        if s >= end {
            break;
        }
        let surface = |s: f32, x: f32| {
            let mut p = pt(s, x, 0.);
            if s < 18. {
                let tie = 1. - smooth((s - 6.) / 12.);
                p.y += tie * (road_y(p.xz()) - deck(p.z) + 0.052);
            }
            p
        };
        let first = m.0.len();
        m.quad(
            surface(s, -9.),
            surface(s, 9.),
            surface(t, 9.),
            surface(t, -9.),
            ROAD | 0x454750,
        );
        for (v, d) in m.0[first..]
            .iter_mut()
            .zip([-127, 127, 127, -127, 127, -127])
        {
            v.n[3] = d
        }
        let left = pt(s, -10.94, -1.96);
        let right = pt(t, -10.94, -1.96);
        m.quad(left, right, right + X * 21.88, left + X * 21.88, BOX);
        for side in [-1., 1.] {
            let a = pt(s, side * 10.94, -1.96);
            let b = pt(t, side * 10.94, -1.96);
            let c = pt(t, side * 10.94, 0.10);
            let d = pt(s, side * 10.94, 0.10);
            m.quad(a, b, c, d, ENAMEL);
            m.quad(d, c, surface(t, side * 9.), surface(s, side * 9.), PIER);
            if lod > 0 && s >= 18. {
                let mut paint = |x: f32, half: f32, short: f32, col: u32| {
                    let a = side * x - half;
                    let b = side * x + half;
                    m.quad(
                        pt(s, a, 0.019),
                        pt(s, b, 0.019),
                        pt(t - short, b, 0.019),
                        pt(t - short, a, 0.019),
                        col,
                    );
                };
                paint(0.186, 0.072, 0., YELLOW);
                paint(8.44, 0.095, 0., WHITE);
                if i % 2 == 0 {
                    paint(4.28, 0.087, 1.35, WHITE);
                }
            }
        }
    }
    if TOWERS.contains(&(start + 42.)) {
        pylon(m, start + 42., lod);
    }
    if k == 0 || k == 11 {
        let s = if k == 0 { 67. } else { 986. };
        let c = pt(s, 0., 0.);
        m.block(c - Y * 3., vec3(21., 2.24, 4.8), PIER);
        for side in [-1., 1.] {
            m.block(
                vec3(100. + side * 6., c.y * 0.5 - 4., c.z),
                vec3(3.64, c.y + 4., 4.32),
                PIER,
            );
        }
    }
    for side in [-1., 1.] {
        for tower in TOWERS {
            stays(m, tower, side, start, end, lod)
        }
        if lod > 0 {
            for i in [21., 63.] {
                lamp(m, start + i, side, lod)
            }
        }
        let n = [2, 4, 7][lod as usize];
        for i in 0..n {
            let step = 84. / n as f32;
            let s = (start + step * i as f32).max(12.);
            let t = (start + step * (i + 1) as f32).min(end);
            let rail = |s, x, y| pt(s, side * x, y);
            m.beam(rail(s, 9.18, 0.36), rail(t, 9.18, 0.36), 0.42, 0.77, PIER);
            if lod > 0 {
                m.beam(rail(s, 9.15, 1.06), rail(t, 9.15, 1.06), 0.17, 0.10, BOX);
                m.beam(
                    rail(s, 10.94, -0.41),
                    rail(t, 10.94, -0.41),
                    0.16,
                    0.21,
                    EDGE,
                );
                m.block(rail(s, 9.15, 0.86), vec3(0.13, 0.41, 0.14), BOX);
            }
            if lod == 2 {
                m.beam(
                    rail(s, 8.948, 0.51),
                    rail(t, 8.948, 0.51),
                    0.076,
                    0.041,
                    EDGE,
                );
                for j in 0..3 {
                    let q = s + (t - s) * (j as f32 + 1.) * 0.25;
                    m.block(rail(q, 9.15, 0.86), vec3(0.13, 0.41, 0.14), BOX);
                }
                m.block(rail(s, 8.95, 0.66), vec3(0.09, 0.08, 0.26), LAMP);
            }
        }
    }
}
