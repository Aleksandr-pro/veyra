// World coordinates in metres. A heading of zero points down -Z.
use glam::{vec2, vec3, Vec2, Vec3, Vec3Swizzles};

pub fn lift(v: Vec2, h: f32) -> Vec3 {
    vec3(v.x, h, v.y)
}
pub fn forward(yaw: f32) -> Vec2 {
    vec2(yaw.sin(), -yaw.cos())
}
pub fn right(f: Vec2) -> Vec2 {
    vec2(-f.y, f.x)
}
pub fn heading(f: Vec2) -> f32 {
    f.x.atan2(-f.y)
}
pub fn wrap(a: f32) -> f32 {
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}
pub fn smooth(v: f32) -> f32 {
    let t = v.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
pub const WIDTH: f32 = 6.25;
pub const PLAZA: Vec2 = Vec2::new(161., -145.);
pub const PLAZA_R: f32 = 49.;
pub const START: Vec2 = Vec2::new(239., 109.);
const MAIN: &[(f32, f32)] = &[
    (237., 215.),
    (236., 152.),
    (235., 85.),
    (217., 12.),
    (198., -66.),
    (199., -145.),
    (214., -214.),
    (186., -267.),
    (100., -316.),
    (29., -312.),
    (-12., -261.),
    (-84., -241.),
    (-173., -274.),
    (-258., -230.),
    (-249., -154.),
    (-168., -119.),
    (-151., -79.),
    (-215., -33.),
    (-287., 30.),
    (-272., 112.),
    (-196., 142.),
    (-159., 190.),
    (-206., 256.),
    (-152., 310.),
    (-50., 284.),
    (41., 238.),
    (120., 251.),
    (210., 284.),
];
const PASS: &[(f32, f32)] = &[
    (29., -312.),
    (57., -237.),
    (128., -174.),
    (161., -145.),
    (105., -107.),
    (24., -84.),
    (-46., -143.),
    (-115., -110.),
    (-151., -79.),
];
const RIDGE: &[(f32, f32)] = &[
    (41., 238.),
    (65., 165.),
    (11., 123.),
    (-65., 98.),
    (-70., 46.),
    (4., -9.),
    (24., -84.),
];
const SOUTH: &[(f32, f32)] = &[(-272., 112.), (-186., 78.), (-112., 60.), (-70., 46.)];
pub fn coast(z: f32) -> f32 {
    233. + 15. * (z * 0.009).sin() - 10. * (-z / 250.).clamp(0., 1.) + 3. * (z * 0.031).sin()
}
pub fn hills(p: Vec2) -> f32 {
    let (x, z) = (p.x, p.y);
    let ridge = smooth((202. - x) * 0.0026);
    9. + 3.8 * (0.013 * z).sin()
        + 1.9 * (0.024 * x + z * 0.017).sin()
        + ridge * (37. + 9. * (z * 0.013 + x * 0.009).cos() + 8. * (x * 0.016).sin())
}
pub fn road_y(p: Vec2) -> f32 {
    let a = smooth((p.distance(PLAZA) - 52.) / 55.);
    6.0 + (hills(p) - 6.) * a
}
fn sample(points: &[(f32, f32)], looped: bool) -> Vec<Vec3> {
    let n = points.len() as i32;
    let at = |i: i32| {
        let (x, z) = points[if looped {
            i.rem_euclid(n)
        } else {
            i.clamp(0, n - 1)
        } as usize];
        vec2(x, z)
    };
    let mut v = vec![];
    let end = if looped { n } else { n - 1 };
    for i in 0..end {
        let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        let steps = (b.distance(c) / 3.0).ceil() as i32;
        for j in 0..steps {
            let t = j as f32 / steps as f32;
            let p = b + 0.5
                * t
                * ((c - a) + t * ((2. * a - 5. * b + 4. * c - d) + t * (3. * (b - c) - a + d)));
            v.push(lift(p, road_y(p)));
        }
    }
    let p = at(end);
    v.push(lift(p, road_y(p)));
    v
}
#[derive(Clone, Copy)]
pub struct Nearest {
    pub dist: f32,
    pub pos: Vec2,
    pub dir: Vec2,
    pub height: f32,
    pub route: usize,
}
#[derive(Clone, Copy)]
struct Segment {
    a: Vec3,
    b: Vec3,
    dir: Vec2,
    len: f32,
    route: usize,
}
#[derive(Clone, Copy)]
pub struct Obstacle {
    pub center: Vec2,
    pub radius: f32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Material {
    Rail,
    Masonry,
    Wood,
    Post,
    Rock,
}

#[derive(Clone, Copy)]
pub(crate) struct Barrier {
    pub a: Vec2,
    pub b: Vec2,
    pub radius: f32,
    pub kind: Material,
}
const SIZE: usize = 40;
fn cell(x: f32) -> usize {
    ((x / 24.).floor() as i32 + 20).clamp(0, 39) as usize
}
fn idx(p: Vec2) -> usize {
    cell(p.x) + cell(p.y) * SIZE
}
// Ground vertices, off-road suspension and prop footings share the same triangles.
pub(crate) const GRID: usize = 288;
pub(crate) const STEP: f32 = 3.;
pub(crate) const HALF: f32 = GRID as f32 * STEP * 0.5;
pub(crate) fn grid_point(i: usize) -> Vec2 {
    vec2((i % GRID) as f32, (i / GRID) as f32) * STEP - Vec2::splat(HALF)
}
pub struct World {
    pub(crate) bed: Vec<f32>,
    pub wet: bool,
    flat_test: bool,
    pub lamps: Vec<Vec3>,
    pub paths: Vec<Vec<Vec3>>,
    segments: Vec<Segment>,
    buckets: Vec<Vec<usize>>,
    solids: Vec<Vec<Obstacle>>,
    barriers: Vec<Vec<Barrier>>,
}
impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}
impl World {
    pub fn new() -> Self {
        let paths = vec![
            sample(MAIN, true),
            sample(PASS, false),
            sample(RIDGE, false),
            sample(SOUTH, false),
        ];
        let mut segments = vec![];
        let mut buckets = vec![vec![]; SIZE * SIZE];
        for (route, path) in paths.iter().enumerate() {
            for s in path.windows(2) {
                let d = (s[1] - s[0]).xz();
                let p = (s[1] + s[0]).xz() * 0.5;
                for x in cell(p.x - 27.)..=cell(p.x + 27.) {
                    for z in cell(p.y - 27.)..=cell(p.y + 27.) {
                        buckets[x + SIZE * z].push(segments.len());
                    }
                }
                segments.push(Segment {
                    a: s[0],
                    b: s[1],
                    len: d.length(),
                    dir: d.normalize(),
                    route,
                });
            }
        }
        let mut world = Self {
            bed: Vec::new(),
            wet: false,
            flat_test: false,
            lamps: Vec::new(),
            paths,
            segments,
            buckets,
            solids: vec![vec![]; SIZE * SIZE],
            barriers: vec![vec![]; SIZE * SIZE],
        };
        world.bed = (0..GRID * GRID)
            .map(|i| {
                let p = grid_point(i);
                let d = world.road_distance(p);
                // Embed the road without pushing the rest of the landscape down.
                world.landform(p, d) - 0.105 * (1. - smooth((d - 8.) / 5.))
            })
            .collect();
        world
    }
    /// Controlled straight, level tarmac for headless vehicle calibration.
    /// The normal map is never replaced or touched by this fixture.
    #[doc(hidden)]
    pub fn flat_test_track(wet: bool) -> Self {
        let mut w = Self::new();
        w.wet = wet;
        w.flat_test = true;
        w
    }
    pub fn nearest(&self, p: Vec2) -> Nearest {
        let mut hit = Nearest {
            dist: f32::MAX,
            pos: p,
            dir: Vec2::NEG_Y,
            height: 0.,
            route: 0,
        };
        let mut visit = |s: &Segment| {
            let t = ((p - s.a.xz()).dot(s.dir) / s.len).clamp(0., 1.);
            let pt = s.a.lerp(s.b, t);
            let dd = p.distance_squared(pt.xz());
            if dd < hit.dist {
                hit = Nearest {
                    dist: dd,
                    pos: pt.xz(),
                    dir: s.dir,
                    height: pt.y,
                    route: s.route,
                };
            }
        };
        let local = &self.buckets[idx(p)];
        if local.is_empty() {
            for s in &self.segments {
                visit(s)
            }
        } else {
            for &i in local {
                visit(&self.segments[i])
            }
        }
        hit.dist = hit.dist.sqrt();
        hit
    }
    pub fn road_distance(&self, p: Vec2) -> f32 {
        if self.flat_test { return 0.; }
        let mut d = (p.distance(PLAZA) - PLAZA_R + WIDTH).max(0.);
        let local = &self.buckets[idx(p)];
        let mut d2 = 9999.;
        for &i in local {
            let s = &self.segments[i];
            let r = p - s.a.xz();
            let ds = (r - s.dir * r.dot(s.dir).clamp(0., s.len)).length_squared();
            if ds < d2 {
                d2 = ds;
            }
        }
        d = d.min(d2.sqrt());
        d
    }
    // Deterministic, tyre-scale road displacement in metres. Independent
    // of frame time. Both axles encounter the same ripples at the same place.
    pub fn micro_surface(&self, p: Vec2, d: f32) -> f32 {
        if self.flat_test { return 0.; }
        let rough = smooth((d - WIDTH) / 1.7);
        let edge = smooth((d - WIDTH + 0.48) / 0.29) * (1. - smooth((d - WIDTH - 0.26) / 0.44));
        let broad = (p.x * 0.73 + p.y * 0.92).sin() * (p.x * 0.86 - p.y * 0.55).cos();
        let fine = (p.x * 3.1 + p.y * 1.68).sin() * (p.y * 2.37 - p.x * 1.21).cos();
        let rib = (p.x * 4.1 - p.y * 4.8).cos();
        (0.0038 + rough * 0.024) * broad + (0.0016 + rough * 0.013) * fine + edge * 0.0045 * rib
    }
    pub fn terrain(&self, p: Vec2) -> f32 {
        self.terrain_at(p, self.road_distance(p))
    }
    pub fn terrain_at(&self, p: Vec2, d: f32) -> f32 {
        if self.flat_test { return 6.; }
        if d <= 6.8 {
            return road_y(p);
        }
        let ground = self.ground(p);
        if d >= 8.1 {
            return ground;
        }
        let road = road_y(p);
        road + (ground - road) * smooth((d - 6.8) / 1.3)
    }
    pub fn ground(&self, p: Vec2) -> f32 {
        if self.flat_test { return 6.; }
        let q = ((p + Vec2::splat(HALF)) / STEP).clamp(Vec2::ZERO, Vec2::splat((GRID - 1) as f32));
        let i = (q.x as usize).min(GRID - 2);
        let j = (q.y as usize).min(GRID - 2);
        let k = i + j * GRID;
        let x = q.x - i as f32;
        let z = q.y - j as f32;
        let a = self.bed[k];
        let b = self.bed[k + GRID];
        let c = self.bed[k + GRID + 1];
        let d = self.bed[k + 1];
        a * (1. - x.max(z)) + c * x.min(z) + b * (z - x).max(0.) + d * (x - z).max(0.)
    }
    fn landform(&self, p: Vec2, d: f32) -> f32 {
        if d < 8. {
            return road_y(p);
        }
        let (x, z) = (p.x, p.y);
        // The skerry is part of the same height field, including its underwater apron.
        let local = p - vec2(307., -35.);
        if local.length_squared() < 45. * 45. {
            let radius = (local / vec2(22., 25.)).length();
            let rocks = (x * 0.5 + z * 0.39).sin() + (z * 0.72).cos() + 0.52 * (x * 1.33).cos();
            return 6.4 - 12.4 * smooth((radius - 0.24 + rocks * 0.064) / 1.16);
        }
        let rugged = (x * 0.065 + z * 0.052).sin() * 2.2
            + (z * 0.095 - x * 0.021).cos() * 1.6
            + 0.75 * (x * 0.13 - z * 0.17).cos();
        let crags = (0.108 * x + 0.051 * z + 1.4 * (z * 0.075).sin())
            .cos()
            .abs()
            + 0.53 * (z * 0.218 - x * 0.156).sin().abs()
            + 0.18 * (x * 0.45 + z * 0.52).sin();
        let upland = smooth((160. - x) / 245.);
        let land = road_y(p)
            + smooth((d - 10.) / 13.)
                * (rugged
                    + 2.
                    + upland * (12. - 7. * crags)
                    + smooth((d - 12.) / 11.) * upland * 6.);
        let sea =
            smooth((x - coast(z) + 10. + rugged * 0.71) / 24.).max(smooth((z.abs() - 339.) / 45.));
        land + (-6. - land) * sea * smooth((d - 8.6) / 12.)
    }
    pub fn obstacle(&mut self, p: Vec2, r: f32) {
        self.post(p, r, Material::Post);
    }
    pub(crate) fn post(&mut self, p: Vec2, r: f32, kind: Material) {
        self.reserve(p, r);
        self.barrier(p, p, r, kind);
    }
    // Camera and planting clearance can use the old cheap circular proxies.
    pub(crate) fn reserve(&mut self, p: Vec2, r: f32) {
        let pad = r + 4.;
        for x in cell(p.x - pad)..=cell(p.x + pad) {
            for z in cell(p.y - pad)..=cell(p.y + pad) {
                self.solids[x + SIZE * z].push(Obstacle {
                    center: p,
                    radius: r,
                });
            }
        }
    }
    // The lookup is at the centre of mass. Pad for full chassis reach.
    pub fn barrier(&mut self, a: Vec2, b: Vec2, radius: f32, kind: Material) {
        let lo = a.min(b) - (radius + 3.);
        let hi = a.max(b) + (radius + 3.);
        for x in cell(lo.x)..=cell(hi.x) {
            for z in cell(lo.y)..=cell(hi.y) {
                self.barriers[x + SIZE * z].push(Barrier { a, b, radius, kind });
            }
        }
    }
    pub(crate) fn walls(&mut self, p: Vec2, u: Vec2, v: Vec2) {
        for s in [-1., 1.] {
            self.barrier(p + u * s - v, p + u * s + v, 0.04, Material::Masonry);
            self.barrier(p + v * s - u, p + v * s + u, 0.04, Material::Masonry);
        }
    }
    pub(crate) fn barriers(&self, p: Vec2) -> &[Barrier] {
        &self.barriers[idx(p)]
    }
    pub fn nearby(&self, p: Vec2) -> &[Obstacle] {
        &self.solids[idx(p)]
    }
    pub fn start(&self) -> (Vec2, f32) {
        let hit = self.nearest(START);
        (hit.pos + right(hit.dir) * 2.65, heading(hit.dir) - 0.081)
    }
}
