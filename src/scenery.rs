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
    pub(crate) meadow: Vec<flora::Patch>,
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
        let at = |x:f32, max:i32| ((x/64.).floor() as i32 + 7).clamp(0,max) as usize;
        &mut self.cells[at(p.x,21)+22*at(p.z,13)+308*fine as usize]
    }
    fn pack(self, meadow: Vec<flora::Patch>) -> MapMesh {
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
                range: if i < 308 {
                    520.
                } else if i < 616 {
                    152.
                } else if i < 688 {
                    2700.
                } else {
                    84.
                },
            });
            count += b.0.len();
            blocks.push(b);
        }
        MapMesh {
            meadow,
            blocks,
            tiles,
            count,
        }
    }
}

#[path = "flora.rs"]
pub(crate) mod flora;
#[path = "village.rs"]
mod village;
#[path="russian.rs"]
mod russian;
pub fn build(w: &mut World) -> MapMesh {
    let mut b = Builder {
        cells: (0..616).map(|_| Mesh::default()).collect(),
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
                v * (radius + (t + rough) * 138. + 440.*smooth((v.x-0.38)/0.42)),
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
    let normals: Vec<_> = (0..GRID_X * GRID_Z)
        .map(|i| {
            if i < GRID_X || i >= GRID_X * (GRID_Z - 1) || i % GRID_X == 0 || i % GRID_X == GRID_X - 1 {
                return Y;
            }
            vec3(
                w.bed[i - 1] - w.bed[i + 1],
                2. * STEP,
                w.bed[i - GRID_X] - w.bed[i + GRID_X],
            )
            .normalize()
        })
        .collect();
    for k in 0..GRID_Z - 1 {
        for i in 0..GRID_X - 1 {
            let j = k * GRID_X + i;
            let corners = [j, j + GRID_X, j + GRID_X + 1, j + 1];
            let pts = corners.map(|n| lift(grid_point(n), w.bed[n]));
            if pts.iter().all(|p| p.y < -1.) {
                continue;
            }
            let m = b.here(pts[0], false);
            for idx in [0, 1, 2, 0, 2, 3] {
                let p = pts[idx];
                let mut v = Vertex::new(p, normals[corners[idx]], GRASS | 0x90904e);
                v.n[3] = (flora::moisture(p.xz()) * 127.) as i8;
                m.0.push(v);
            }
        }
    }
    drop(normals);
    for path_id in 0..w.paths.len() {
        let pts = w.paths[path_id].clone();
        let last = pts.len() - 1;
        let side = |i: usize| {
            let lo = if i == 0 && (path_id == 0 || path_id == 5) {
                last - 1
            } else {
                i.saturating_sub(1)
            };
            let hi = if i == last && (path_id == 0 || path_id == 5) {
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
                let pos = |point: Vec3| {
                    let ground=road_point(point);
                    let rut=if dirt_route(path_id) {
                        -0.022*(1.-smooth(((point-p).xz().dot(a.xz()).abs().min((point-q).xz().dot(c.xz()).abs())-0.92).abs()/0.29))
                    }else{0.};
                    ground+(h+rut)*Y
                };
                // Subdivide the asphalt cross section to follow the wheel contact surface.
                if r-l>6. {
                    let edges=if dirt_route(path_id){vec![l,-1.24,-0.92,-0.62,0.,0.62,0.92,1.24,r]}else{vec![l,l*0.5,0.,r*0.5,r]};
                    for pair in edges.windows(2) {
                        let (x,y)=(pair[0],pair[1]);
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
            let dirt=dirt_route(path_id);
            let width=if dirt{DIRT_WIDTH-0.20}else{WIDTH+0.20};
            let level=if path_id<4 {0.022-path_id as f32*0.004} else if dirt{0.018}else{0.031};
            strip(
                m,
                -width - 0.35,
                width + 0.35,
                level,
                if dirt{(40<<24)|0xb5a17c}else{ROAD | 0x474851},
            );
            let on_bridge=path_id==BRIDGE_ROUTE && bridge_span(p.xz());
            if on_bridge {
                russian::bridge_segment(m,w,p,q,a,c,i);
                continue;
            }
            for s in [-1., 1.] {
                let verge = |v: Vec3| lift(v.xz(), if dirt{w.terrain(v.xz())-0.06}else{w.ground(v.xz())-0.032});
                let h=level;
                let v = road_point(p + a * (width + 0.35) * s) + Y * h;
                let u = road_point(q + c * (width + 0.35) * s) + Y * h;
                let outer = verge(p + a * (width + 1.77) * s);
                let next = verge(q + c * (width + 1.77) * s);
                m.quad(v, u, next, outer, if dirt{(40<<24)|0xb5a17c}else{ROCK | 0x9a886f});
                m.quad(v, u, u - Y * 0.54, v - Y * 0.54, 0x524e49);
            }
            // Wrap the seaward rail around the drift pad, keeping both
            // access roads open. Mesh and contact share the same endpoints.
            let pad_rail = path_id == 0 && open && p.x > 180.;
            if (other || open) && !pad_rail {
                continue;
            }
            if !pad_rail && path_id < BRIDGE_ROUTE {
                strip(m, -0.153, -0.042, 0.048, STRIPE | 0xffd581);
                if i % 4 < 2 {
                    strip(m, 0.058, 0.168, 0.049, STRIPE | 0xffd581);
                }
            }
            for s in [-1., 1.] {
                if pad_rail && s < 0. {
                    continue;
                }
                if !pad_rail && path_id <= BRIDGE_ROUTE {
                    strip(
                        m,
                        (WIDTH - 0.35) * s,
                        (WIDTH - 0.15) * s,
                        0.047,
                        STRIPE | 0xfff6de,
                    );
                }
                let outside = |mut v: Vec3| {
                    if pad_rail {
                        let dx = ((PLAZA_R + 1.25).powi(2) - (v.z - PLAZA.y).powi(2))
                            .max(0.)
                            .sqrt();
                        v.x = v.x.max(PLAZA.x + dx);
                    }
                    road_point(v)
                };
                let edge = outside(p + (WIDTH + 0.63) * a * s);
                let next = outside(q + (WIDTH + 0.63) * c * s);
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
                    w.barrier(edge.xz(), next.xz(), 0.31, Material::Rail);
                    w.reserve(edge.xz(), 0.31);
                    w.reserve(edge.lerp(next, 0.5).xz(), 0.31);
                } else if i % 4 == 0 && path_id <= BRIDGE_ROUTE {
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
    flora::populate(&mut b, w, &houses);
    russian::build(&mut b,w,&mut houses);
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
        if p.xz().distance(base.xz()) < 30. || bridge_span(p.xz()) || w.ground(p.xz()) > -1. {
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
    b.pack(flora::meadow(w, &houses))
}
