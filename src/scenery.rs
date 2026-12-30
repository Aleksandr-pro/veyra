use crate::{mesh::*, road::*};
use glam::{vec2, vec3, Vec2, Vec3, Vec3Swizzles};
use std::f32::consts::TAU;
const Y: Vec3 = Vec3::Y;
const X: Vec3 = Vec3::X;
const Z: Vec3 = Vec3::Z;
pub struct Tile {
    pub center: Vec3,
    pub radius: f32,
    pub begin: i32,
    pub count: i32,
    pub range: f32,
}
pub struct MapMesh {
    pub blocks: Vec<Mesh>,
    pub tiles: Vec<Tile>,
    pub count: usize,
}
struct Builder {
    cells: Vec<Mesh>,
    far: Mesh,
}
impl Builder {
    fn here(&mut self, p: Vec3, fine: bool) -> &mut Mesh {
        let at = |x: f32| ((x / 64.).floor() as i32 + 7).clamp(0, 13) as usize;
        &mut self.cells[at(p.x) + 14 * at(p.z) + 196 * fine as usize]
    }
    fn pack(self) -> MapMesh {
        let mut tiles = vec![Tile {
            center: Vec3::ZERO,
            radius: 3000.,
            begin: 0,
            count: self.far.0.len() as i32,
            range: 9999.,
        }];
        let mut count = self.far.0.len();
        let mut blocks = vec![self.far];
        for (i, b) in self.cells.into_iter().enumerate() {
            if b.0.is_empty() {
                continue;
            }
            let mut lo = Vec3::splat(f32::MAX);
            let mut hi = Vec3::splat(f32::MIN);
            for v in &b.0 {
                lo = lo.min(v.p.into());
                hi = hi.max(v.p.into());
            }
            tiles.push(Tile {
                center: (lo + hi) * 0.5,
                radius: lo.distance(hi) * 0.5,
                begin: count as i32,
                count: b.0.len() as i32,
                range: if i < 196 { 520. } else { 152. },
            });
            count += b.0.len();
            blocks.push(b);
        }
        MapMesh {
            blocks,
            tiles,
            count,
        }
    }
}

pub fn build(w: &mut World) -> MapMesh {
    let mut b = Builder {
        cells: (0..392).map(|_| Mesh::default()).collect(),
        far: Mesh::default(),
    };
    let mut rng = Rng(46295);
    // The coastline is clipped by the water plane. The distant shore uses several overlapping silhouettes.
    b.far.quad(
        vec3(-1900., 0., 1900.),
        vec3(1900., 0., 1900.),
        vec3(1900., 0., -1900.),
        vec3(-1900., 0., -1900.),
        WATER | 0x136878,
    );
    for layer in 0..3 {
        let radius = 610. + layer as f32 * 395.;
        let at = |j: i32, k: i32| {
            let a = TAU * j as f32 / 240.;
            let v = vec2(a.cos(), a.sin());
            let f = |freq: f32| (a * freq + layer as f32 * 2.).sin();
            let peak =
                (105. + f(9.) * 36. + f(14.) * 14. + f(23.) * 12. + f(39.) * 11. + f(75.) * 5.)
                    * (1. + 0.60 * layer as f32)
                    * (1. - smooth((a.cos() - 0.13) * 2.) * 0.84);
            let t = k as f32 / 9.;
            let rough = 0.12 * (v.x * 43. + t * 9.).sin() * (v.y * 42. - t * 4.).cos();
            lift(
                v * (radius + (t + rough) * 138.),
                peak * (t + rough * 0.73) - 12.,
            )
        };
        for i in 0..240 {
            for j in 0..9 {
                let color = if j < 5 { 0x40504c } else { 0x656768 };
                let a = at(i, j);
                let d = at(i, j + 1);
                let c = at(i + 1, j + 1);
                let p = at(i + 1, j);
                b.far.tri(a, p, c, ROCK | color);
                b.far.tri(a, c, d, ROCK | color);
            }
        }
    }
    const N: i32 = 214;
    let mut vertices = Vec::new();
    for k in 0..=N {
        for i in 0..=N {
            let p = vec2(i as f32 * 4. - 509., k as f32 * 4. - 426.);
            let h = w.terrain(p) - 0.21;
            vertices.push(lift(p, h));
        }
    }
    for k in 0..N {
        for i in 0..N {
            let v = |x, z| vertices[((k + z) * (N + 1) + i + x) as usize];
            let (a, p, c, d) = (v(0, 0), v(0, 1), v(1, 1), v(1, 0));
            if a.y.max(p.y).max(c.y).max(d.y) < -1. {
                continue;
            }
            let steep = (c.y - a.y).abs().max((p.y - d.y).abs());
            let col = if steep > 2.2 || a.y < 1.9 {
                ROCK | 0x93816b
            } else {
                GRASS | 0x90904e
            };
            let m = b.here(a, false);
            m.tri(a, p, c, col);
            m.tri(a, c, d, col);
        }
    }
    for path_id in 0..w.paths.len() {
        let pts = w.paths[path_id].clone();
        let last = pts.len() - 1;
        let side = |i: usize| {
            let lo = if i == 0 && path_id == 0 {
                last - 1
            } else {
                i.saturating_sub(1)
            };
            let hi = if i == last && path_id == 0 {
                1
            } else {
                (i + 1).min(last)
            };
            lift(right((pts[hi] - pts[lo]).xz().normalize()), 0.)
        };
        for (i, pt) in pts.windows(2).enumerate() {
            let p = pt[0];
            let q = pt[1];
            let a = side(i);
            let c = side(i + 1);
            let road_point = |v: Vec3| lift(v.xz(), road_y(v.xz()));
            let strip = |m: &mut Mesh, l: f32, r: f32, h: f32, col: u32| {
                let pos = |point: Vec3| road_point(point) + h * Y;
                // Subdivide the asphalt cross section to follow the wheel contact surface.
                if r - l > 9. {
                    for (x, y) in [(l, 0.), (0., r)] {
                        let start = m.0.len();
                        m.quad(
                            pos(p + x * a),
                            pos(p + y * a),
                            pos(q + y * c),
                            pos(q + x * c),
                            col,
                        );
                        // Reuse the unused SNORM byte for signed distance to road centre.
                        for (v, d) in m.0[start..].iter_mut().zip([x, y, y, x, y, x]) {
                            v.n[3] = (d * 127. / r).round() as i8;
                        }
                    }
                } else {
                    m.quad(
                        pos(p + l * a),
                        pos(p + r * a),
                        pos(q + r * c),
                        pos(q + l * c),
                        col,
                    );
                }
            };
            let other = w.paths.iter().enumerate().any(|(j, path)| {
                j != path_id && path.iter().any(|v| v.xz().distance_squared(p.xz()) < 149.)
            });
            let open = p.xz().distance(PLAZA) < PLAZA_R + 6.;
            let m = b.here(p, false);
            strip(
                m,
                -WIDTH - 0.55,
                WIDTH + 0.55,
                0.022 - path_id as f32 * 0.004,
                ROAD | 0x474851,
            );
            for s in [-1., 1.] {
                let v = road_point(p + a * (WIDTH + 0.54) * s);
                let u = road_point(q + c * (WIDTH + 0.54) * s);
                m.quad(v + 0.02 * Y, u + 0.02 * Y, u - Y, v - Y, 0x4a4543);
            }
            if other || open {
                continue;
            }
            strip(m, -0.153, -0.042, 0.048, STRIPE | 0xffd581);
            if i % 4 < 2 {
                strip(m, 0.058, 0.168, 0.049, STRIPE | 0xffd581);
            }
            for s in [-1., 1.] {
                strip(
                    m,
                    (WIDTH - 0.35) * s,
                    (WIDTH - 0.15) * s,
                    0.047,
                    STRIPE | 0xfff6de,
                );
                let edge = p + (WIDTH + 0.63) * a * s;
                let next = q + (WIDTH + 0.63) * c * s;
                let wall = path_id == 0
                    && ((s > 0. && (p.x > 165. || p.z.abs() > 250. || p.x < -210.))
                        || (s < 0. && p.x > 160. && p.z > 40.));
                if wall {
                    let col = if i % 3 == 0 { 0xb7a98c } else { 0xd5c8ad };
                    m.beam(edge - Y * 0.096, next - Y * 0.096, 0.64, 0.54, col);
                    m.beam(edge + Y * 0.54, next + Y * 0.54, 0.16, 0.135, 0x737477);
                    m.beam(edge + Y * 0.605, next + Y * 0.605, 0.182, 0.039, 0xd7d6cb);
                    m.block(edge + Y * 0.30, vec3(0.155, 0.70, 0.155), 0x8c8980);
                    if i % 3 == 0 {
                        m.block(edge + Y * 0.69, vec3(0.185, 0.094, 0.185), 0xf29f43);
                    }
                    w.obstacle(edge.xz(), 0.31);
                    w.obstacle(edge.lerp(next, 0.5).xz(), 0.31);
                } else if i % 4 == 0 {
                    m.block(edge, vec3(0.14, 1.6, 0.14), 0xe0d8be);
                    m.block(edge + Y * 0.63, vec3(0.15, 0.17, 0.15), 0x2d3136);
                    m.block(edge + Y * 0.64, vec3(0.16, 0.085, 0.16), 0xf1783e);
                }
                if i % 13 == 5 && s < 0. && (path_id == 0 || path_id == 2) {
                    let foot = edge - a * 0.37;
                    m.pipe(foot - Y, foot + Y * 7.9, 0.103, 0.064, 0x373d42, 7);
                    m.pipe(
                        foot + Y * 7.9,
                        foot + Y * 8.32 + a * 1.04,
                        0.063,
                        0.052,
                        0x373d42,
                        6,
                    );
                    m.beam(
                        foot + Y * 8.34 + a * 0.98,
                        foot + Y * 8.34 + a * 1.88,
                        0.24,
                        0.105,
                        0x333338,
                    );
                    m.beam(
                        foot + Y * 8.28 + a * 1.1,
                        foot + Y * 8.28 + a * 1.85,
                        0.20,
                        0.05,
                        HEAD | 0xffeab6,
                    );
                    w.lamps.push(foot + Y * 8.22 + a * 1.49);
                    w.obstacle(foot.xz(), 0.14);
                }
            }
        }
    }
    // Flat, connected skid pad with concentric handling circles.
    let center = lift(PLAZA, 6.032);
    let disk = b.here(center, false);
    for j in 0..144 {
        let u = lift(forward(j as f32 * TAU / 144.), 0.);
        let v = lift(forward((j + 1) as f32 * TAU / 144.), 0.);
        disk.tri(
            center,
            center + u * PLAZA_R,
            center + v * PLAZA_R,
            ROAD | 0x595861,
        );
        for r in [11., 23., 35.] {
            if j % 4 < 2 {
                let p = center + Y * 0.032;
                disk.quad(
                    p + u * r,
                    p + v * r,
                    p + v * (r + 0.23),
                    p + u * (r + 0.23),
                    STRIPE | 0xf6d793,
                );
            }
        }
        if j % 12 == 0 {
            let p = center + u * 10.6;
            disk.pipe(p, p + Y * 0.44, 0.17, 0.048, 0xf5520c, 6);
            disk.pipe(p + Y * 0.21, p + Y * 0.31, 0.126, 0.098, 0xfaf5ed, 6);
        }
    }
    // The pad stays visible in the evening from all approaches.
    for i in [0, 2, 4, 6, 8] {
        let dir = forward(i as f32 * TAU / 10.);
        let foot = center + lift(dir * 50., 0.);
        if w.road_distance(foot.xz()) < WIDTH + 0.65 {
            continue;
        }
        let head = foot + Y * 9.5;
        let m = b.here(foot, false);
        m.pipe(foot - Y, head, 0.14, 0.07, 0x47535b, 7);
        m.block(head, vec3(0.98, 0.21, 0.77), HEAD | 0xffe5bb);
        w.lamps.push(head);
        w.obstacle(foot.xz(), 0.16);
    }
    // Village on the slopes, plus a row of roadside terraces.
    let mut houses = vec![];
    for _ in 0..420 {
        let p = vec2(rng.range(-284., 222.), rng.range(-306., 300.));
        if p.x < 110. && p.y > -174. && p.y < 155. && rng.next_f() > 0.20 {
            continue;
        }
        if w.road_distance(p) < 17.
            || houses.iter().any(|q: &Vec2| p.distance(*q) < 22.)
            || w.terrain(p) < 4.
        {
            continue;
        }
        houses.push(p);
        let pos = lift(p, w.terrain(p));
        let height = rng.range(4., 12.);
        let col = [0xead9bb, 0xedd6a1, 0xd38c65, 0xd4b390, 0xffeed0, 0xd9997c]
            [(rng.next_f() * 6.) as usize];
        let m = b.here(pos, false);
        m.block(
            pos + Y * (height * 0.5 - 3.5),
            vec3(12., height + 7., 9.),
            BRICK | col,
        );
        let top = pos + Y * height;
        m.block(top, vec3(12.7, 0.27, 9.7), 0xf3e3c1);
        let l = top - X * 5. + Y * 2.4;
        let h = top + X * 5. + Y * 2.4;
        let clay = (19 << 24) | tint(0xa34729, rng.range(0.8, 1.28));
        for s in [-1., 1.] {
            m.quad(
                l,
                h,
                top + X * 6.5 + Z * 5. * s,
                top - X * 6.5 + Z * 5. * s,
                clay,
            );
            m.tri(
                top + X * 6.5 * s + Z * 5.,
                top + X * 6.5 * s - Z * 5.,
                top + X * 5. * s + Y * 2.4,
                clay,
            );
        }
        m.block(
            top + X * 3.9 + Y * 1.52 + Z * 1.5,
            vec3(0.72, 3.25, 0.85),
            0xdec6ac,
        );
        for i in -2i32..=2 {
            for k in 0..(height / 3.) as i32 {
                let o = top - Y * (1.82 + k as f32 * 3.) + X * i as f32 * 2.26;
                for sign in [-1., 1.] {
                    let panel = |m: &mut Mesh, center: Vec3, x: Vec3, y: Vec3, col| {
                        m.quad(
                            center - x - y,
                            center + x - y,
                            center + x + y,
                            center - x + y,
                            col,
                        )
                    };
                    if i.abs() < 2 {
                        panel(
                            m,
                            top - Y * (1.82 + k as f32 * 3.) + Z * i as f32 * 2.5 + X * 6.04 * sign,
                            Z * 0.592,
                            Y * 0.845,
                            (18 << 24) | 0x294049,
                        );
                    }
                    let a = o + Z * 4.55 * sign;
                    panel(m, a, X * 0.57, Y * 0.845, (18 << 24) | 0x273744);
                    panel(m, a - Y * 0.92, X * 0.74, Y * 0.076, 0xeedcb9);
                    panel(m, a + Z * 0.026 * sign, X * 0.037, Y * 0.849, 0xb8a890);
                }
            }
        }
        for xx in [-4., 0., 4.] {
            for zz in [-2.3, 2.3] {
                w.obstacle(p + vec2(xx, zz), 2.42);
            }
        }
    }
    let mut trees = vec![];
    for _ in 0..2200 {
        let p = vec2(rng.range(-395., 250.), rng.range(-340., 335.));
        let dist = w.road_distance(p);
        if dist < 9.7
            || w.terrain(p) < 2.
            || houses.iter().any(|q| p.distance(*q) < 8.4)
            || (p.x > 213. && p.y > -100. && p.x > w.nearest(p).pos.x)
        {
            continue;
        }
        if dist > 38. && rng.next_f() < 0.43 {
            continue;
        }
        trees.push((p, rng.next_f()));
    }
    for i in 0..18 {
        trees.push((
            vec2(224. - (i as f32 - 6.).max(0.) * 3.3, 168. - i as f32 * 13.),
            if i % 3 == 0 { 0.70 } else { 0.07 },
        ));
    }
    for (p, kind) in trees {
        if w.road_distance(p) < 9. {
            continue;
        }
        let h = rng.range(5., 13.8);
        let base = lift(p, w.terrain(p) - 0.48);
        let m = b.here(base, false);
        let col = tint(
            if kind < 0.55 { 0x294531 } else { 0x526334 },
            rng.range(0.78, 1.23),
        ) | LEAF;
        let crown = |m: &mut Mesh, center: Vec3, rad: f32, height: f32, theta: f32, color: u32| {
            for angle in [theta, theta + TAU * 0.3333, theta - TAU * 0.3333] {
                let x = lift(forward(angle) * rad, 0.);
                let up = Y * height + lift(forward(angle + TAU * 0.25) * rad * 0.26, 0.);
                m.smooth(
                    [
                        center - x - up,
                        center + x - up,
                        center + x + up,
                        center - x + up,
                    ],
                    [-X - Y, X - Y, X + Y, -X + Y],
                    (color & 0xffffff) | (17 << 24),
                );
            }
        };
        if kind < 0.55 {
            m.pipe(base, base + Y * (h * 0.50), 0.16, 0.085, 0x503725, 5);
            crown(m, base + Y * h * 0.58, h * 0.116, h * 0.55, h, col);
        } else {
            let trunk = base + Y * (h * 0.73) + X * 0.56;
            m.pipe(base, trunk, 0.275, 0.096, 0x543a29, 6);
            for j in 0..4 {
                let dir = forward(j as f32 * 2. + h);
                let top = trunk + lift(dir * (h * 0.18), rng.range(-0.06, 0.13) * h);
                m.pipe(trunk - Y * 1.78, top, 0.112, 0.052, 0x604335, 4);
                crown(m, top, h * 0.324, h * 0.188, j as f32 + h, col);
            }
        }
        w.obstacle(p, 0.235);
    }
    for _ in 0..3200 {
        let p = vec2(rng.range(-332., 264.), rng.range(-320., 330.));
        let d = w.road_distance(p);
        if !(7.85..37.).contains(&d) || w.terrain(p) < 0.5 {
            continue;
        }
        let base = lift(p, w.terrain(p) - 0.26);
        let detail = b.here(base, true);
        let size = rng.range(0.32, 1.15);
        if rng.next_f() > 0.62 {
            detail.oval(base, vec3(1.53, 0.84, 1.24) * size, ROCK | 0x837768, 5);
        } else {
            for _ in 0..8 {
                let offset = lift(forward(rng.range(0., TAU)), 0.) * size;
                detail.tri(
                    base + offset - X * 0.23,
                    base + offset + X * 0.23,
                    base + Y * rng.range(0.35, 1.13) * size + offset * 1.37,
                    tint(0xa0934c, rng.range(0.79, 1.22)) | LEAF,
                );
            }
        }
    }
    // A striped lighthouse on a separate rocky skerry.
    let base = vec3(307., 0., -35.);
    let m = b.here(base, false);
    m.oval(base, vec3(22., 6.2, 25.), ROCK | 0x635950, 14);
    for i in 0..6 {
        let p = base + Y * (5. + i as f32 * 3.7);
        let r = 3.7 - 0.24 * i as f32;
        m.pipe(
            p,
            p + Y * 3.71,
            r,
            r - 0.24,
            if i % 2 == 0 { 0xf6e8c9 } else { 0xbc3b25 },
            16,
        );
    }
    m.pipe(base + Y * 27., base + Y * 27.7, 3.3, 3.3, 0x272e35, 16);
    m.pipe(
        base + Y * 27.7,
        base + Y * 30.1,
        1.75,
        1.75,
        HEAD | 0xffe7b9,
        10,
    );
    for i in 0..8 {
        let post = base + lift(forward(i as f32 * TAU / 8.), 0.) * 1.83;
        m.pipe(
            post + Y * 27.62,
            post + Y * 30.23,
            0.116,
            0.116,
            0x23202a,
            5,
        );
    }
    m.pipe(base + Y * 29.89, base + Y * 30.2, 2.24, 2.24, 0x282632, 16);
    m.pipe(base + Y * 30.1, base + Y * 31.8, 2.55, 0.12, 0xb3341d, 12);
    for _ in 0..18 {
        let p = vec3(rng.range(302., 543.), 0., rng.range(-308., 350.));
        let m = b.here(p, false);
        m.oval(p, vec3(3.6, 0.87, 1.24), 0xe7ddce, 8);
        m.pipe(p, p + Y * 9.3, 0.076, 0.04, 0x4a4843, 4);
        m.tri(
            p + Y * 1.25,
            p + Y * 9.13,
            p + Y * 1.25 + X * 3.24 + Z,
            0xffefdc,
        );
    }
    b.pack()
}
