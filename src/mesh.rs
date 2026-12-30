use glam::{vec3, Vec3};
use std::f32::consts::TAU;
pub type Paint = u32;
pub const ROAD: u32 = 1 << 24;
pub const GRASS: u32 = 2 << 24;
pub const WATER: u32 = 3 << 24;
pub const CLEAR: u32 = 4 << 24;
pub const WINDOW: u32 = 5 << 24;
pub const CHROME: u32 = 6 << 24;
pub const LED: u32 = 7 << 24;
pub const HEAD: u32 = 8 << 24;
pub const LEAF: u32 = 9 << 24;
pub const ROCK: u32 = 10 << 24;
pub const RUBBER: u32 = 11 << 24;
pub const BRICK: u32 = 12 << 24;
pub const STRIPE: u32 = 13 << 24;
pub const LENS: u32 = 14 << 24;
pub const TIREMARK: u32 = 15 << 24;
pub const SMOKE: u32 = 16 << 24;
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Vertex {
    pub p: [f32; 3],
    pub n: [i8; 4],
    pub c: [u8; 4],
}
impl Vertex {
    pub fn new(p: Vec3, n: Vec3, color: u32) -> Self {
        Self {
            p: p.to_array(),
            n: [
                (n.x * 127.) as i8,
                (n.y * 127.) as i8,
                (n.z * 127.) as i8,
                0,
            ],
            c: [
                (color >> 16) as u8,
                (color >> 8) as u8,
                color as u8,
                (color >> 24) as u8,
            ],
        }
    }
}
#[derive(Default)]
pub struct Mesh(pub Vec<Vertex>);
pub fn tint(c: Paint, b: f32) -> Paint {
    let f = |n| (((c >> n) & 255u32) as f32 * b).clamp(0., 255.) as u32;
    (c & 0xff000000) | (f(16) << 16) | (f(8) << 8) | f(0)
}
impl Mesh {
    pub fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, col: Paint) {
        let n = (b - a).cross(c - a).normalize_or_zero();
        self.0.extend([a, b, c].map(|p| Vertex::new(p, n, col)));
    }
    pub fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, col: Paint) {
        let n = (b - a).cross(d - a).normalize_or_zero();
        self.smooth([a, b, c, d], [n; 4], col);
    }
    pub fn smooth(&mut self, ps: [Vec3; 4], ns: [Vec3; 4], col: Paint) {
        let v = |i: usize| Vertex::new(ps[i], ns[i], col);
        self.0.extend([v(0), v(1), v(2), v(0), v(2), v(3)]);
    }
    pub fn block(&mut self, p: Vec3, dim: Vec3, col: Paint) {
        self.obb(p, Vec3::X * dim.x, Vec3::Y * dim.y, Vec3::Z * dim.z, col)
    }
    pub fn obb(&mut self, p: Vec3, u: Vec3, v: Vec3, w: Vec3, col: Paint) {
        for (x, y, z) in [(u, v, w), (v, w, u), (w, u, v)] {
            for sign in [1., -1.] {
                let center = p + z * 0.5 * sign;
                let a = x * 0.5 * sign;
                let b = y * 0.5;
                self.quad(
                    center - a - b,
                    center + a - b,
                    center + a + b,
                    center - a + b,
                    col,
                );
            }
        }
    }
    pub fn pipe(&mut self, a: Vec3, b: Vec3, r1: f32, r2: f32, col: Paint, steps: u32) {
        let z = (b - a).normalize_or_zero();
        let x = z
            .cross(if z.y.abs() < 0.95 { Vec3::Y } else { Vec3::X })
            .normalize_or_zero();
        let y = z.cross(x);
        let ring = |i| {
            let (s, c) = (TAU * i as f32 / steps as f32).sin_cos();
            x * c + y * s
        };
        for i in 0..steps {
            let (u, v) = (ring(i), ring(i + 1));
            let l = a + r1 * u;
            let m = a + r1 * v;
            let n = b + r2 * v;
            let o = b + r2 * u;
            let d = z * ((r1 - r2) / a.distance(b).max(0.001));
            self.smooth(
                [l, m, n, o],
                [
                    (u + d).normalize(),
                    (v + d).normalize(),
                    (v + d).normalize(),
                    (u + d).normalize(),
                ],
                col,
            );
            if r2 > 0. {
                self.tri(b, o, n, col);
            }
            if r1 > 0. {
                self.tri(a, m, l, col);
            }
        }
    }
    pub fn beam(&mut self, a: Vec3, b: Vec3, w: f32, h: f32, col: Paint) {
        let d = b - a;
        let side = Vec3::Y.cross(d).normalize_or_zero();
        self.obb((a + b) * 0.5, side * w, Vec3::Y * h, d, col)
    }
    pub fn oval(&mut self, p: Vec3, dim: Vec3, col: Paint, n: u32) {
        let ring = |i: u32, j: u32| {
            let (s, c) = (i as f32 * TAU / n as f32).sin_cos();
            let (h, r) = (j as f32 * TAU / 8. - TAU * 0.25).sin_cos();
            let normal = vec3(c * r, h, s * r);
            (p + dim * normal, (normal / dim).normalize())
        };
        for j in 0..4 {
            for i in 0..n {
                let vs = [
                    ring(i, j),
                    ring(i, j + 1),
                    ring(i + 1, j + 1),
                    ring(i + 1, j),
                ];
                self.smooth(vs.map(|v| v.0), vs.map(|v| v.1), col);
            }
        }
    }
}
pub struct Rng(pub u32);
impl Rng {
    pub fn next_f(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x >> 8) as f32 / 16777216.
    }
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next_f()
    }
}
