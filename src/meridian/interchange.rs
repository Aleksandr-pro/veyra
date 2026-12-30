// East-west viaduct. u measures distance from the tunnel on either arm.
// The barrier sampler and the renderer walk exactly the same spans.
use super::*;
const STONE: u32 = (112 << 24) | 0xb3b5af;
const TEAL: u32 = (113 << 24) | 0x1b5058;
const STEEL: u32 = (113 << 24) | 0x354351;
const PAINT: u32 = (128 << 24) | 0xe7e5d9;
const GOLD: u32 = (128 << 24) | 0xe7a93b;
const LIGHT: u32 = (119 << 24) | 0xffdea8;
const AQUA: u32 = (115 << 24) | 0x27bbce;
const SIDES: [f32; 2] = [-1., 1.];

fn height(u: f32, ramp: bool) -> f32 {
    14. - 8. * smooth((u - if ramp { 304. } else { 736. }) / 112.)
}
fn edges(u: f32, ramp: bool) -> (f32, f32) {
    if !ramp {
        return (0., 9.);
    }
    let inner = 9. + 19.5 * smooth((u - 198.) / 78.);
    (inner, inner + 9. * smooth((u - 164.) / 34.))
}
pub(super) fn elevated(p: Vec2) -> Option<f32> {
    let u = (p.x - 100.).abs();
    let v = (p.y + 2496.).abs();
    if v <= 9.8 && u <= 848. {
        return Some(height(u, false));
    }
    if (164.0..=416.).contains(&u) {
        let (lo, hi) = edges(u, true);
        if v >= lo - 0.8 && v <= hi + 0.8 {
            return Some(height(u, true));
        }
    }
    None
}

fn pt(x: f32, z: f32, h: f32) -> Vec3 {
    vec3(100. + x, h, -2496. + z)
}
pub(super) fn routes() -> Vec<Vec<Vec3>> {
    let mut lines = vec![(-216..=216)
        .map(|n| {
            let u = n as f32 * 4.;
            pt(u, 0., height(u.abs(), false))
        })
        .collect()];
    for sx in SIDES {
        for sz in SIDES {
            lines.push(
                (0..=108)
                    .map(|n| {
                        let u = n as f32 * 4.;
                        let v = 4.5 * smooth(u / 128.)
                            + 9. * smooth((u - 148.) / 63.)
                            + 19.5 * smooth((u - 198.) / 78.);
                        pt(sx * u, sz * v, height(u, true))
                    })
                    .collect(),
            );
        }
    }
    lines
}

#[derive(Clone, Copy)]
struct Arm {
    sx: f32,
    sz: f32,
    ramp: bool,
}
impl Arm {
    fn p(self, u: f32, v: f32) -> Vec3 {
        pt(u * self.sx, v * self.sz, height(u, self.ramp))
    }
    fn spans(self, k: i32, mut visit: impl FnMut(f32, f32, bool, bool)) {
        let mut a = (k as f32 * 144.).max(if self.ramp { 164. } else { 0. });
        let end = ((k + 1) as f32 * 144.).min(if self.ramp { 416. } else { 848. });
        while a < end {
            let step = if self.ramp && a < 276. || height(a + 4., self.ramp) < 14. {
                4.
            } else {
                24.
            };
            let mut b = (a + step).min(end);
            for cut in [164., 198., 276., 304., 352., 736., 784.] {
                if cut > a {
                    b = b.min(cut);
                }
            }
            visit(
                a,
                b,
                self.ramp && a >= 198.,
                self.ramp || !(164.0..198.).contains(&a),
            );
            a = b;
        }
    }
    fn lamps(self, k: i32, mut f: impl FnMut(Vec3)) {
        for n in 0..3 {
            let u = k as f32 * 144. + 20. + 48. * n as f32;
            if self.ramp && !(210.0..416.).contains(&u)
                || !self.ramp && ((161.0..222.).contains(&u) || u >= 848.)
            {
                continue;
            }
            f(self.p(u, edges(u, self.ramp).1));
        }
    }
    fn piers(self, k: i32) -> impl Iterator<Item = (Vec3, f32)> {
        let offsets: &[f32] = match (self.ramp, k) {
            (true, 1) => &[72., 116.],
            (false, 0..=4) => &[36., 108.],
            (false, 5) => &[16.],
            _ => &[],
        };
        offsets.iter().map(move |offset| {
            let u = k as f32 * 144. + offset;
            let (a, b) = edges(u, self.ramp);
            (
                self.p(u, (a + b) * 0.5) - 8. * Y,
                if self.ramp { 3.3 } else { 4.4 },
            )
        })
    }
    fn collision(self, w: &mut World, k: i32) {
        self.spans(k, |a, b, left, right| {
            let (l, r) = edges(a, self.ramp);
            let (ll, rr) = edges(b, self.ramp);
            for (active, v, t) in [(left, l, ll), (right, r, rr)] {
                if active {
                    w.upper_barrier(self.p(a, v).xz(), self.p(b, t).xz(), 0.2, Material::Rail);
                }
            }
        });
        for (p, _) in self.piers(k) {
            w.walls(p.xz(), Vec2::X * 1.15, Vec2::Y * 1.08);
        }
        self.lamps(k, |p| w.lamps.push(p + Y * 7. - Z * self.sz * 2.5));
        // Close the void under each approach before headroom drops below 3.5 m.
        if self.ramp && k == 2 || !self.ramp && k == 5 {
            let u = if self.ramp { 352. } else { 784. };
            let (l, r) = edges(u, self.ramp);
            w.barrier(
                self.p(u, l).xz(),
                self.p(u, r).xz(),
                0.18,
                Material::Masonry,
            );
            for v in [l, r] {
                if v > 0. {
                    w.barrier(
                        self.p(u, v).xz(),
                        self.p(u + 64., v).xz(),
                        0.18,
                        Material::Masonry,
                    );
                }
            }
        }
    }

    fn draw(self, k: i32, lod: u8, m: &mut Mesh) {
        let out = Z * self.sz;
        let flip = self.sx * self.sz < 0.;
        let road = |m: &mut Mesh, a: Vec3, b: Vec3, c: Vec3, d: Vec3, col| {
            if a == b {
                if flip {
                    m.tri(a, d, c, col)
                } else {
                    m.tri(a, c, d, col)
                }
            } else if flip {
                m.quad(a, d, c, b, col)
            } else {
                m.quad(a, b, c, d, col)
            }
        };
        self.spans(k, |a, b, left, right| {
            let (l, r) = edges(a, self.ramp);
            let (ll, rr) = edges(b, self.ramp);
            let [p, q, s, t] =
                [self.p(a, l), self.p(a, r), self.p(b, rr), self.p(b, ll)].map(|p| p + Y * 0.016);
            road(m, p, q, s, t, ROAD | 0x444748);
            let fill = if self.ramp { 352. } else { 784. };
            let base = |v: Vec3| {
                if a >= fill {
                    v.with_y(5.94)
                } else {
                    v - Y * 1.15
                }
            };
            if a < fill {
                road(m, base(q), base(p), base(t), base(s), STEEL);
            }
            if a == fill {
                m.quad(base(p), base(q), q - Y * 1.15, p - Y * 1.15, STONE);
            }
            for (show, c, d, inward) in [(left, p, t, out), (right, q, s, -out)] {
                if !show {
                    continue;
                }
                let h = Y * 0.91;
                let i = inward * 0.31;
                m.quad(base(c), base(d), d + h, c + h, STONE);
                m.quad(c + h + i, d + h + i, d + i, c + i, STONE);
                if inward == out {
                    road(m, c + h, c + h + i, d + h + i, d + h, STEEL);
                } else {
                    road(m, c + h + i, c + h, d + h, d + h + i, STEEL);
                }
                if lod > 0 {
                    let v = c - Y * 0.56 - inward * 0.025;
                    let w = d - Y * 0.56 - inward * 0.025;
                    m.quad(v, w, w + Y * 0.34, v + Y * 0.34, TEAL);
                    let v = c + i * 1.04 + Y * 0.61;
                    let w = d + i * 1.04 + Y * 0.61;
                    m.quad(
                        v,
                        w,
                        w + Y * 0.09,
                        v + Y * 0.09,
                        if self.ramp { LIGHT } else { AQUA },
                    );
                    if r - l > 1.2 {
                        let v = c + inward * 0.77 + Y * 0.029;
                        let w = d + inward * 0.77 + Y * 0.029;
                        road(m, v, v + inward * 0.16, w + inward * 0.16, w, PAINT);
                    }
                }
            }
            if !self.ramp && lod > 0 {
                let v = p + Y * 0.027 + out * 0.09;
                let w = t + Y * 0.027 + out * 0.09;
                road(m, v, v + out * 0.15, w + out * 0.15, w, GOLD);
            }
        });
        for (p, r) in self.piers(k) {
            m.block(p + Y * 1.95, vec3(2.3, 3.9, 2.16), STONE);
            for sign in SIDES {
                m.beam(
                    p + Y * 3.3,
                    p + Y * 6.35 + Z * sign * (r - 0.97),
                    2.23,
                    1.64,
                    STONE,
                );
            }
            m.block(p + Y * 6.44, vec3(2.85, 0.85, r * 2.), TEAL);
            if lod > 0 {
                m.block(p + Y * 0.69, vec3(2.37, 0.62, 2.25), TEAL);
                m.block(p + Y * 1.18, vec3(2.34, 0.19, 2.22), LIGHT);
            }
        }
        if lod == 0 {
            return;
        }
        // Cantilevered lane symbols on the approach to each fork.
        if !self.ramp && k == 1 && self.sx == self.sz {
            let post = self.p(150., 9.);
            let ahead = X * self.sx;
            m.block(post + Y * 3.7, vec3(0.32, 7.4, 0.27), STEEL);
            m.block(post + Y * 7.32 - out * 4.3, vec3(0.34, 0.29, 8.9), STEEL);
            for lane in 0..2 {
                let panel = post + Y * 6.62 - out * (2.36 + lane as f32 * 4.05) - ahead * 0.26;
                m.block(panel, vec3(0.24, 2.33, 3.9), TEAL);
                let aim = if lane == 0 {
                    (Y + out * 0.82).normalize()
                } else {
                    Y
                };
                let plane = panel - ahead * 0.16;
                let right = aim.cross(ahead);
                let tip = plane + aim * 0.85;
                let bottom = plane - aim * 0.81;
                let ink = |m: &mut Mesh, a: Vec3, b: Vec3| {
                    let axis = b - a;
                    m.obb(
                        (a + b) * 0.5,
                        axis,
                        Y.cross(out) * 0.045,
                        axis.cross(ahead).normalize() * 0.17,
                        LIGHT,
                    );
                };
                ink(m, bottom, tip);
                for side in SIDES {
                    ink(m, tip, tip - aim * 0.55 + right * side * 0.55);
                }
            }
        }
        self.lamps(k, |p| {
            m.block(p + Y * 3.2, vec3(0.16, 6.4, 0.16), STEEL);
            m.beam(p + Y * 6.22, p + Y * 7.14 - out * 2., 0.15, 0.18, STEEL);
            m.block(p + Y * 7.13 - out * 2.47, vec3(0.34, 0.24, 1.23), STEEL);
            m.block(p + Y * 7. - out * 2.5, vec3(0.28, 0.055, 1.07), LIGHT);
        });
        for n in 0..12 {
            let u = k as f32 * 144. + 12. * n as f32;
            if self.ramp && !(207.0..416.).contains(&u) || !self.ramp && u >= 848. {
                continue;
            }
            let at = |u| self.p(u, edges(u, self.ramp).0 + 4.5) + Y * 0.049;
            let (a, b) = (at(u), at(u + 4.));
            road(m, a, a + out * 0.17, b + out * 0.17, b, PAINT);
        }
    }
}

fn tunnel_mesh(m: &mut Mesh, lod: u8) {
    let o = pt(0., 0., 6.);
    m.block(o + Y * 6.62, vec3(32., 0.54, 96.), STONE);
    for sign in SIDES {
        let wall = o + X * sign * 15.5;
        m.block(wall + Y * 3.16, vec3(1., 6.38, 96.), STONE);
        let portal = o + Z * sign * 47.35;
        m.block(portal + Y * 6.41, vec3(33., 1.08, 2.12), TEAL);
        for s in SIDES {
            m.block(portal + Y * 3. + X * 15.56 * s, vec3(1.23, 6., 2.), TEAL);
            m.beam(
                portal + Y * 4.1 + X * 14.9 * s,
                portal + Y * 6.24 + X * 12.5 * s,
                1.88,
                0.65,
                TEAL,
            );
        }
        if lod == 0 {
            continue;
        }
        let face = wall - X * sign * 0.54;
        m.block(
            face + Y * 1.56,
            vec3(0.1, 1.76, 95.),
            (127 << 24) | 0x20626e,
        );
        m.block(face + Y * 2.7, vec3(0.1, 0.12, 95.), AQUA);
        m.block(face + Y * 0.41, vec3(0.65, 0.82, 95.), STEEL);
        m.block(
            portal + Z * sign * 1.08 + Y * 6.1,
            vec3(29.7, 0.09, 0.09),
            AQUA,
        );
        m.block(o + Y * 6.08 + X * sign * 7., vec3(0.58, 0.55, 95.), STEEL);
        for z in -6..6 {
            let a = o + Z * (4. + 8. * z as f32);
            m.block(a + Y * 5.76 + X * sign * 7., vec3(0.39, 0.14, 4.25), LIGHT);
            m.block(a + Y * 6.07 + X * sign * 12., vec3(5.84, 0.49, 0.39), TEAL);
            if lod == 2 {
                m.block(a + Y * 3.37 + X * sign * 14.83, vec3(0.37, 5.81, 0.5), TEAL);
                for i in 0..3 {
                    let b = a + X * sign * 14.83 + Z * (1.6 + i as f32 * 0.87);
                    for s in SIDES {
                        m.beam(
                            b + Y * 1.62,
                            b + Y * (1.62 + s * 0.54) + Z * 0.46 * sign,
                            0.12,
                            0.19,
                            LIGHT,
                        );
                    }
                }
            }
        }
    }
}

// Lane continuity across the surface grid, including the road through the tunnel.
fn surface(m: &mut Mesh, i: i32, lod: u8) {
    if lod == 0 {
        return;
    }
    let x = i as f32 * 144.;
    let h = width(i);
    let stripe = |m: &mut Mesh, x, z, w, d, col| {
        let o = pt(x, z, 6.034);
        let (a, b) = (X * w * 0.5, Z * d * 0.5);
        m.quad(o - a - b, o - a + b, o + a + b, o + a - b, col);
    };
    for sign in SIDES {
        stripe(m, x + 0.18 * sign, 0., 0.14, 101., GOLD);
        if h > 8. {
            for n in -5..=5 {
                stripe(m, x + h * 0.49 * sign, n as f32 * 9., 0.15, 3., PAINT);
            }
        }
        for n in -6..=6 {
            let z = n as f32 * 8.;
            if i.abs() == 6 && z.abs() < 12. || i.abs() == 3 && (z.abs() - 33.).abs() < 7. {
                continue;
            }
            stripe(m, x + (h - 0.44) * sign, z, 0.17, 8., PAINT);
        }
    }
    // The outer two bays have no elevated road. Ground-level parking courts.
    if i == -7 || i == 6 {
        for sign in SIDES {
            for n in 0..=24 {
                stripe(m, x + 30. + 3.5 * n as f32, 31. * sign, 0.11, 5.9, PAINT);
            }
            stripe(m, x + 72., 34. * sign, 84., 0.12, PAINT);
        }
    }
}

pub(super) fn build(site: &Site, lod: u8, m: &mut Mesh) {
    let i = site.i;
    let k = if i < 0 { -i - 1 } else { i };
    let sx = if i < 0 { -1. } else { 1. };
    if i == 0 {
        tunnel_mesh(m, lod);
    }
    surface(m, i, lod);
    for sz in SIDES {
        for ramp in [false, true] {
            Arm { sx, sz, ramp }.draw(k, lod, m);
        }
    }
}

pub(super) fn solids(w: &mut World) {
    for sx in SIDES {
        w.barrier(
            pt(sx * 15.17, -48., 6.).xz(),
            pt(sx * 15.17, 48., 6.).xz(),
            0.57,
            Material::Masonry,
        );
        for n in -2..=2 {
            w.lamps.push(pt(sx * 7., 16. * n as f32, 11.76));
        }
        for sz in SIDES {
            for k in 0..6 {
                for ramp in [false, true] {
                    Arm { sx, sz, ramp }.collision(w, k);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_degenerate_faces_at_any_lod() {
        for i in -7..=6 {
            for lod in 0..=2 {
                let mut mesh = Mesh::default();
                build(&super::super::site(i, -2), lod, &mut mesh);
                for tri in mesh.0.chunks_exact(3) {
                    let a = Vec3::from_array(tri[0].p);
                    let b = Vec3::from_array(tri[1].p);
                    let c = Vec3::from_array(tri[2].p);
                    assert!(
                        (b - a).cross(c - a).length_squared() > 0.,
                        "degenerate triangle at {a:?}"
                    );
                }
            }
        }
    }
    #[test]
    fn driving_lines_stay_on_deck() {
        for line in routes() {
            for p in line.windows(2) {
                assert!(p[0].distance(p[1]) < 8.);
                for t in [0., 0.25, 0.5, 0.75, 1.] {
                    let q = p[0].lerp(p[1], t);
                    assert!((elevated(q.xz()).unwrap_or(6.) - q.y).abs() < 0.02, "{q:?}");
                }
            }
        }
    }
}
