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
    far: Vec<Mesh>,
    trim: Vec<Mesh>,
}
impl Builder {
    fn here(&mut self, p: Vec3, fine: bool) -> &mut Mesh {
        let at = |x: f32| ((x / 64.).floor() as i32 + 7).clamp(0, 13) as usize;
        &mut self.cells[at(p.x) + 14 * at(p.z) + 196 * fine as usize]
    }
    fn pack(self) -> MapMesh {
        let mut tiles = Vec::new();
        let mut count = 0;
        let mut blocks = Vec::new();
        for (i, b) in self
            .cells
            .into_iter()
            .chain(self.far)
            .chain(self.trim)
            .enumerate()
        {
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
                range: if i < 196 {
                    520.
                } else if i < 392 {
                    152.
                } else if i < 464 {
                    2700.
                } else {
                    84.
                },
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

#[path = "village.rs"]
mod village;
pub fn build(w: &mut World) -> MapMesh {
    let mut b = Builder {
        cells: (0..392).map(|_| Mesh::default()).collect(),
        trim: Vec::new(),
        far: (0..72).map(|_| Mesh::default()).collect(),
    };
    let mut rng = Rng(46295);
    for layer in 0..3 {
        let radius = 610. + layer as f32 * 395.;
        let at = |j: i32, k: i32| {
            let a = TAU * j.rem_euclid(480) as f32 / 480.;
            let v = vec2(a.cos(), a.sin());
            let f = |freq: f32| (a * freq + layer as f32 * 2.).sin();
            let peak = (105.
                + f(9.) * 36.
                + f(14.) * 14.
                + f(23.) * 12.
                + f(39.) * 11.
                + f(75.) * 5.
                + f(114.) * 3.1
                + f(173.) * 2.8)
                * (1. + 0.60 * layer as f32)
                * (1. - smooth((a.cos() - 0.13) * 2.) * 0.84);
            let t = k as f32 / 6.;
            let rough = 0.049 * (v.x * 43. + t * 9.).sin() * (v.y * 42. - t * 4.).cos();
            lift(
                v * (radius + (t + rough) * 138.),
                peak * (t + rough * 0.73) - 12.,
            )
        };
        let point = |j: i32, k: i32| {
            let n = (at(j + 1, k) - at(j - 1, k))
                .cross(at(j, k + 1) - at(j, k - 1))
                .normalize_or_zero();
            let col = tint(0x54625e, 0.73 + 0.09 * k as f32);
            Vertex::new(at(j, k), n, ROCK | col)
        };
        let row: Vec<_> = (0..480)
            .flat_map(|i| (0..7).map(move |k| point(i, k)))
            .collect();
        for i in 0..480 {
            let chunk = &mut b.far[layer * 24 + i / 20];
            for j in 0..6 {
                let l = i * 7 + j;
                let r = (i + 1) % 480 * 7 + j;
                chunk
                    .0
                    .extend([row[l], row[r], row[r + 1], row[l], row[r + 1], row[l + 1]]);
            }
        }
    }
    let normals: Vec<_> = (0..GRID * GRID)
        .map(|i| {
            if i < GRID || i >= GRID * (GRID - 1) || i % GRID == 0 || i % GRID == GRID - 1 {
                return Y;
            }
            vec3(
                w.bed[i - 1] - w.bed[i + 1],
                2. * STEP,
                w.bed[i - GRID] - w.bed[i + GRID],
            )
            .normalize()
        })
        .collect();
    for k in 0..GRID - 1 {
        for i in 0..GRID - 1 {
            let j = k * GRID + i;
            let corners = [j, j + GRID, j + GRID + 1, j + 1];
            let pts = corners.map(|n| lift(grid_point(n), w.bed[n]));
            if pts.iter().all(|p| p.y < -1.) {
                continue;
            }
            let m = b.here(pts[0], false);
            m.smooth(pts, corners.map(|n| normals[n]), GRASS | 0x90904e);
        }
    }
    drop(normals);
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
                    for (x, y) in [(l, l * 0.5), (l * 0.5, 0.), (0., r * 0.5), (r * 0.5, r)] {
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
                let verge = |v: Vec3| lift(v.xz(), w.ground(v.xz()) - 0.032);
                let h = 0.022 - path_id as f32 * 0.004;
                let v = road_point(p + a * (WIDTH + 0.55) * s) + Y * h;
                let u = road_point(q + c * (WIDTH + 0.55) * s) + Y * h;
                let outer = verge(p + a * (WIDTH + 1.97) * s);
                let next = verge(q + c * (WIDTH + 1.97) * s);
                m.quad(v, u, next, outer, ROCK | 0x9a886f);
                m.quad(v, u, u - Y * 0.54, v - Y * 0.54, 0x524e49);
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
                let edge = road_point(p + (WIDTH + 0.63) * a * s);
                let next = road_point(q + (WIDTH + 0.63) * c * s);
                let wall = path_id == 0
                    && ((s > 0. && (p.x > 165. || p.z.abs() > 250. || p.x < -210.))
                        || (s < 0. && p.x > 160. && p.z > 40.));
                let village_walk =
                    path_id == 0 && s < 0. && p.x > 180. && (45.0..166.).contains(&p.z);
                if village_walk {
                    let inner = edge - a * s * 0.06;
                    let end = next - c * s * 0.06;
                    let outer = road_point(edge + a * s * 1.56);
                    let last = road_point(next + c * s * 1.56);
                    m.quad(
                        inner + Y * 0.14,
                        end + Y * 0.14,
                        last + Y * 0.14,
                        outer + Y * 0.14,
                        village::STONE | 0xb6ac9f,
                    );
                    for (v, u) in [(inner, end), (outer, last), (inner, outer), (end, last)] {
                        m.quad(
                            v + Y * 0.14,
                            u + Y * 0.14,
                            u - Y * 0.58,
                            v - Y * 0.58,
                            BRICK | 0xb4ab97,
                        );
                    }
                } else if wall {
                    let col = if i % 3 == 0 { 0xb7a98c } else { 0xd5c8ad };
                    let along = (next - edge).normalize() * 0.022;
                    m.beam(
                        edge - along - Y * 0.194,
                        next + along - Y * 0.194,
                        0.62,
                        0.72,
                        BRICK | col,
                    );
                    m.beam(
                        edge - along + Y * 0.54,
                        next + along + Y * 0.54,
                        0.16,
                        0.135,
                        0x737477,
                    );
                    m.beam(
                        edge - along + Y * 0.605,
                        next + along + Y * 0.605,
                        0.182,
                        0.039,
                        0xd7d6cb,
                    );
                    m.block(edge + Y * 0.30, vec3(0.155, 0.70, 0.155), 0x8c8980);
                    m.block(next + Y * 0.30, vec3(0.14, 0.70, 0.14), 0x8c8980);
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
                if !village_walk && i % 13 == 5 && s < 0. && (path_id == 0 || path_id == 2) {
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
        let rim = |v: Vec3| center + v * PLAZA_R;
        disk.quad(
            rim(u),
            rim(v),
            rim(v) - Y * 0.55,
            rim(u) - Y * 0.55,
            0x716458,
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
        if village::build(&mut b, w, p, houses.len(), false) {
            houses.push(p);
            // Keep layout choices separate from the placement sequence.
            for _ in 0..3 {
                rng.next_f();
            }
        }
    }
    for (i, p) in [
        vec2(214., 107.),
        vec2(214., 64.),
        vec2(215., 126.),
        vec2(215., 86.),
    ]
    .into_iter()
    .enumerate()
    {
        if w.road_distance(p) > 16.
            && houses.iter().all(|q| p.distance(*q) > 16.)
            && village::build(&mut b, w, p, 100 + i, true)
        {
            houses.push(p);
        }
    }
    let mut trees = vec![];
    for _ in 0..2200 {
        let p = vec2(rng.range(-395., 250.), rng.range(-340., 335.));
        let dist = w.road_distance(p);
        if dist < 9.7
            || w.terrain(p) < 2.
            || houses.iter().any(|q| p.distance(*q) < 10.5)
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
        if (p.x > 219. && p.x < 234. && (47.0..156.).contains(&p.y))
            || w.road_distance(p) < 9.
            || w.ground(p) < 1.2
            || houses.iter().any(|q| p.distance(*q) < 10.5)
        {
            continue;
        }
        let h = rng.range(5., 13.8);
        let base = lift(p, w.ground(p) - 0.6);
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
                m.pipe(base.lerp(trunk, 0.78), top, 0.112, 0.052, 0x604335, 4);
                crown(m, top, h * 0.324, h * 0.188, j as f32 + h, col);
            }
        }
        w.obstacle(p, 0.235);
    }
    for _ in 0..3200 {
        let p = vec2(rng.range(-332., 264.), rng.range(-320., 330.));
        let d = w.road_distance(p);
        if !(7.85..37.).contains(&d)
            || w.terrain(p) < 0.5
            || houses.iter().any(|q| p.distance(*q) < 9.)
            || (p.x > 219. && p.x < 234. && (47.0..156.).contains(&p.y))
        {
            continue;
        }
        let base = lift(p, w.ground(p) - 0.14);
        let detail = b.here(base, true);
        let size = rng.range(0.32, 1.15);
        if rng.next_f() > 0.62 {
            detail.oval(base, vec3(1.53, 0.84, 1.24) * size, ROCK | 0x837768, 5);
        } else {
            for _ in 0..8 {
                let offset = lift(forward(rng.range(0., TAU)), 0.) * size;
                let at = p + offset.xz();
                let root = |p| lift(p, w.ground(p) - 0.085);
                let blade = right(offset.xz().normalize()) * 0.16;
                detail.tri(
                    root(at - blade),
                    root(at + blade),
                    root(at) + Y * rng.range(0.35, 1.13) * size + offset * 0.31,
                    tint(0xa0934c, rng.range(0.79, 1.22)) | LEAF,
                );
            }
        }
    }
    // A striped lighthouse on a separate rocky skerry.
    let base = vec3(307., 0., -35.);
    let m = b.here(base, false);
    m.pipe(
        base + Y * 2.5,
        base + Y * 6.65,
        5.45,
        4.98,
        ROCK | 0x857d74,
        20,
    );
    for i in 0..42 {
        let p = base.xz() + forward(i as f32 * 2.4) * vec2(18., 21.) * rng.range(0.81, 1.08);
        let size = rng.range(0.7, 2.3);
        m.oval(
            lift(p, w.ground(p) - 0.36),
            vec3(1.6, 0.85, 1.2) * size,
            ROCK | 0x6f6961,
            6,
        );
    }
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
        if p.xz().distance(base.xz()) < 30. {
            continue;
        }
        let m = b.here(p, false);
        let begin = m.0.len();
        m.oval(p, vec3(3.6, 0.87, 1.24), 0xe7ddce, 8);
        m.pipe(p, p + Y * 9.3, 0.076, 0.04, 0x4a4843, 4);
        m.tri(
            p + Y * 1.25,
            p + Y * 9.13,
            p + Y * 1.25 + X * 3.24 + Z,
            0xffefdc,
        );
        // Every vertex in a sailboat follows the same wave phase.
        for v in &mut m.0[begin..] {
            v.c[3] = 20;
            v.n[3] = ((p.x * 0.25 + p.z * 0.109).sin() * 126.) as i8;
        }
    }
    b.pack()
}
