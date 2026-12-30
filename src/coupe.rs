// VEYRA S7. Coordinates are local to the chassis, +Z is the rear.
use crate::mesh::*;
use glam::{vec3, Vec3};
use std::f32::consts::TAU;
const RED: u32 = CLEAR | 0xee1515;
const BLACK: u32 = 0x10131a;
const CF: u32 = RUBBER | 0x191d27;
const GLASS: u32 = WINDOW | 0x101823;
const SILVER: u32 = CHROME | 0xb3b3b0;
const X: Vec3 = Vec3::X;
const Z: Vec3 = Vec3::Z;

pub fn body() -> Mesh {
    let mut m = Mesh::default();
    // z, half width, shoulder, deck centre, glass panel width, sill
    let stations: &[[f32; 5]] = &[
        [-2.37, 0.73, 0.44, 0.45, 0.19],
        [-2.29, 0.87, 0.53, 0.53, 0.155],
        [-2.06, 0.96, 0.64, 0.61, 0.15],
        [-1.88, 0.998, 0.75, 0.652, 0.18],
        [-1.70, 1.01, 0.81, 0.669, 0.66],
        [-1.49, 1.014, 0.847, 0.694, 0.755],
        [-1.29, 1.012, 0.826, 0.716, 0.70],
        [-1.10, 1.0, 0.784, 0.747, 0.54],
        [-1.02, 0.991, 0.775, 0.754, 0.18],
        [-0.80, 0.97, 0.793, 0.789, 0.148],
        [-0.48, 0.962, 0.82, 0.807, 0.146],
        [0.12, 0.958, 0.837, 0.81, 0.145],
        [0.53, 0.977, 0.874, 0.83, 0.15],
        [0.78, 1.014, 0.914, 0.85, 0.18],
        [0.87, 1.021, 0.935, 0.866, 0.556],
        [1.04, 1.03, 0.96, 0.878, 0.724],
        [1.24, 1.034, 0.968, 0.884, 0.77],
        [1.47, 1.029, 0.96, 0.888, 0.70],
        [1.63, 1.015, 0.941, 0.89, 0.59],
        [1.705, 1.011, 0.936, 0.90, 0.207],
        [1.87, 1., 0.919, 0.914, 0.213],
        [2.034, 0.976, 0.91, 0.935, 0.20],
        [2.126, 0.907, 0.865, 0.894, 0.257],
    ];
    for side in [-1., 1.] {
        let cross = |p: [f32; 5]| {
            let [z, w, h, mid, b] = p;
            let at = |a: f32, y: f32| vec3(side * w * a, y, z);
            [
                at(0., mid),
                at(0.49, mid - 0.009),
                at(0.676, h - 0.031),
                at(0.83, h + 0.006),
                at(0.921, h - 0.007),
                at(0.976, h - 0.038),
                at(1., (h - 0.105).max(b + 0.01)),
                at(0.987, b + (h - b) * 0.40),
                at(0.962, b + 0.032),
                at(0.905, b),
            ]
        };
        let normals = [
            (0., 1.),
            (0.05, 0.98),
            (-0.16, 1.),
            (-0.08, 1.),
            (0.32, 0.93),
            (0.78, 0.66),
            (0.99, 0.11),
            (1., -0.09),
            (0.92, -0.385),
            (0.34, -0.85),
        ];
        for (i, p) in stations.windows(2).enumerate() {
            let a = cross(p[0]);
            let b = cross(p[1]);
            let normal = |j: usize, k: usize| {
                let (x, y) = normals[k];
                let v = cross(stations[(j + 1).min(stations.len() - 1)])[k]
                    - cross(stations[j.saturating_sub(1)])[k];
                vec3(x * side, y, -(v.x * x * side + v.y * y) / v.z).normalize()
            };
            for k in 0..9 {
                let col = if k >= 8 { CF } else { RED };
                m.smooth(
                    [a[k], a[k + 1], b[k + 1], b[k]],
                    [
                        normal(i, k),
                        normal(i, k + 1),
                        normal(i + 1, k + 1),
                        normal(i + 1, k),
                    ],
                    col,
                );
            }
            if i == 0 || i == stations.len() - 2 {
                let face = if i == 0 { a } else { b };
                for j in 0..9 {
                    m.tri(vec3(0., face[9].y, face[9].z), face[j], face[j + 1], RED);
                }
            }
        }
        // Continuous greenhouse, dark side glass and painted pillars.
        let canopy = [
            [-1.07, 0.771, 0.753, 0.79, 0.81],
            [-0.83, 0.766, 0.78, 0.896, 0.754],
            [-0.39, 0.767, 0.814, 1.166, 0.635],
            [-0.23, 0.781, 0.821, 1.245, 0.609],
            [-0.09, 0.80, 0.825, 1.274, 0.598],
            [0.24, 0.817, 0.835, 1.283, 0.596],
            [0.5, 0.828, 0.858, 1.266, 0.598],
            [0.645, 0.83, 0.882, 1.232, 0.587],
            [0.958, 0.813, 0.91, 1.102, 0.56],
            [1.45, 0.78, 0.895, 0.958, 0.503],
            [1.577, 0.746, 0.875, 0.905, 0.49],
        ];
        let ring = |p: [f32; 5]| {
            let [z, w, b, h, t] = p;
            [
                vec3(0., h + 0.022, z),
                vec3(side * t * 0.69, h + 0.012, z),
                vec3(side * t, h - 0.003, z),
                vec3(side * (t + 0.046), h - 0.047, z),
                vec3(side * w, b + 0.003, z),
                vec3(side * w, b - 0.048, z),
            ]
        };
        for (j, p) in canopy.windows(2).enumerate() {
            let a = ring(p[0]);
            let b = ring(p[1]);
            for k in 0..5 {
                let col = match k {
                    0 | 1 if (3..7).contains(&j) => RED,
                    0 | 1 => GLASS,
                    3 if (2..7).contains(&j) => GLASS,
                    4 => BLACK,
                    _ => RED,
                };
                let n = |i: usize, l: usize| {
                    let d = ring(canopy[(i + 1).min(10)])[l] - ring(canopy[i.saturating_sub(1)])[l];
                    let x = [0., 0.081, 0.22, 0.83, 0.92, 1.][l];
                    let y: f32 = if l < 3 { 1. } else { 0.45 };
                    vec3(side * x, y, -(y * d.y + side * x * d.x) / d.z).normalize()
                };
                m.smooth(
                    [a[k], a[k + 1], b[k + 1], b[k]],
                    [n(j, k), n(j, k + 1), n(j + 1, k + 1), n(j + 1, k)],
                    col,
                );
            }
        }
        let p = |x: f32, y, z| vec3(side * x, y, z);
        m.pipe(
            p(0.778, 0.84, -0.575),
            p(1.057, 0.907, -0.633),
            0.031,
            0.026,
            BLACK,
            7,
        );
        m.oval(p(1.08, 0.934, -0.625), vec3(0.141, 0.059, 0.092), RED, 12);
        m.oval(
            p(1.074, 0.931, -0.581),
            vec3(0.127, 0.049, 0.055),
            GLASS,
            10,
        );
        m.quad(
            p(0.961, 0.71, 0.71),
            p(0.968, 0.642, 0.079),
            p(0.969, 0.268, 0.651),
            p(0.977, 0.311, 0.748),
            BLACK,
        );
        m.beam(
            p(0.927, 0.173, 0.752),
            p(0.938, 0.167, -1.028),
            0.126,
            0.09,
            CF,
        );
        m.block(p(0.956, 0.751, 0.256), vec3(0.025, 0.025, 0.15), BLACK);
        for j in 0..6 {
            let z = 1.34 + j as f32 * 0.078;
            m.beam(
                p(0.552, 0.94, z),
                p(0.743, 0.955 - j as f32 * 0.004, z + 0.016),
                0.043,
                0.018,
                CF,
            );
        }
        // Front optical modules, splitters and air scoops.
        m.beam(
            p(0.51, 0.496, -2.377),
            p(0.82, 0.54, -2.302),
            0.064,
            0.102,
            GLASS,
        );
        m.beam(
            p(0.527, 0.514, -2.41),
            p(0.83, 0.568, -2.329),
            0.024,
            0.018,
            HEAD | 0xffeed6,
        );
        m.block(p(0.535, 0.313, -2.38), vec3(0.38, 0.183, 0.051), CF);
        m.beam(p(0., 0.161, -2.435), p(0.85, 0.157, -2.36), 0.17, 0.048, CF);
        // Rear quarter vents and a pair of light guides sunk in a black tail band.
        m.beam(
            p(0.80, 0.741, 2.158),
            p(0.955, 0.751, 2.027),
            0.055,
            0.187,
            BLACK,
        );
        m.beam(
            p(0.248, 0.735, 2.18),
            p(0.843, 0.756, 2.178),
            0.023,
            0.116,
            LENS | 0x6c0306,
        );
        for dy in [0., 0.065] {
            m.beam(
                p(0.259, 0.711 + dy, 2.199),
                p(0.84, 0.733 + dy, 2.199),
                0.016,
                0.022,
                LED | 0xff1712,
            );
            m.beam(
                p(0.84, 0.733 + dy, 2.198),
                p(0.981, 0.75 + dy, 2.023),
                0.02,
                0.022,
                LED | 0xff1712,
            );
        }
        m.pipe(
            p(0.842, 0.733, 2.201),
            p(0.842, 0.8, 2.201),
            0.011,
            0.011,
            LED | 0xff2015,
            6,
        );
        m.pipe(
            p(0.258, 0.713, 2.201),
            p(0.258, 0.776, 2.201),
            0.009,
            0.009,
            LED | 0xff2015,
            6,
        );
        m.quad(
            p(0.371, 0.558, 2.139),
            p(0.862, 0.603, 2.138),
            p(0.828, 0.424, 2.143),
            p(0.568, 0.399, 2.145),
            CF,
        );
        for k in 0..11 {
            let x = 0.43 + k as f32 * 0.037;
            m.pipe(
                p(x, 0.557, 2.146),
                p(x + 0.069, 0.467, 2.146),
                0.006,
                0.006,
                0x343439,
                4,
            );
        }
        m.beam(
            p(0.52, 0.42, 2.152),
            p(0.839, 0.447, 2.153),
            0.025,
            0.018,
            LENS | 0xaa1012,
        );
        let port = p(0.665, 0.31, 2.151);
        m.pipe(port - Z * 0.14, port + Z * 0.059, 0.102, 0.104, SILVER, 24);
        m.pipe(
            port + Z * 0.06,
            port + Z * 0.064,
            0.093,
            0.092,
            0x06070c,
            24,
        );
        m.pipe(port + Z * 0.067, port + Z * 0.07, 0.07, 0.069, 0x202023, 24);
        m.pipe(
            port + Z * 0.074,
            port + Z * 0.077,
            0.066,
            0.065,
            0x06070b,
            24,
        );
        for x in [0.225, 0.374, 0.48, 0.803] {
            m.block(p(x, 0.207, 2.142), vec3(0.024, 0.165, 0.137), CF);
        }
        m.beam(p(0., 0.939, 2.065), p(0.823, 0.921, 2.01), 0.117, 0.042, CF);
        m.pipe(
            p(0.078, 0.79, 2.191),
            p(0., 0.691, 2.19),
            0.012,
            0.008,
            SILVER,
            6,
        );
    }
    m.block(vec3(0., 0.29, 0.), vec3(1.61, 0.289, 4.09), BLACK);
    m.block(vec3(0., 0.735, 2.146), vec3(1.687, 0.202, 0.052), 0x0a0a10);
    m.block(vec3(0., 0.294, 2.111), vec3(1.654, 0.215, 0.082), BLACK);
    m.block(vec3(0., 0.473, 2.147), vec3(0.505, 0.146, 0.038), 0x1b1b22);
    m.block(vec3(0., 0.475, 2.169), vec3(0.47, 0.118, 0.006), 0xc6c7c6);
    m.block(vec3(0., 0.475, 2.175), vec3(0.458, 0.109, 0.006), 0x13151d);
    let letters = [
        [5, 5, 5, 5, 2],
        [7, 4, 6, 4, 7],
        [5, 5, 2, 2, 2],
        [6, 5, 6, 5, 5],
        [2, 5, 7, 5, 5],
    ];
    for (i, l) in letters.iter().enumerate() {
        for (j, row) in l.iter().enumerate() {
            for k in 0..3 {
                if row & (4 >> k) != 0 {
                    m.block(
                        vec3(
                            -0.167 + i as f32 * 0.076 + k as f32 * 0.015,
                            0.505 - j as f32 * 0.015,
                            2.181,
                        ),
                        vec3(0.0151, 0.0151, 0.004),
                        HEAD | 0xf3e7d5,
                    );
                }
            }
        }
    }
    m.block(
        vec3(0., 0.248, 2.164),
        vec3(0.276, 0.046, 0.016),
        LED | 0xc00b0a,
    );
    m
}
pub fn wheel() -> Mesh {
    let mut m = Mesh::default();
    let rubber = RUBBER | 0x24252b;
    let rings = [
        (-0.139, 0.26),
        (-0.155, 0.309),
        (-0.137, 0.34),
        (-0.109, 0.352),
        (0.104, 0.352),
        (0.132, 0.342),
        (0.155, 0.31),
        (0.149, 0.277),
        (0.146, 0.261),
        (0.149, 0.253),
        (0.107, 0.245),
    ];
    for i in 0..36 {
        let unit = |j| {
            let (s, c) = (j as f32 * TAU / 36.).sin_cos();
            vec3(0., s, c)
        };
        let a = unit(i);
        let b = unit(i + 1);
        for (k, t) in rings.windows(2).enumerate() {
            let p = |u, (x, r): (f32, f32)| X * x + u * r;
            let n = |u: Vec3| (u * (t[1].0 - t[0].0) - X * (t[1].1 - t[0].1)).normalize();
            m.smooth(
                [p(a, t[0]), p(a, t[1]), p(b, t[1]), p(b, t[0])],
                [n(a), n(a), n(b), n(b)],
                if k >= 8 { SILVER } else { rubber },
            );
        }
    }
    m.pipe(X * 0.06, X * 0.094, 0.25, 0.25, BLACK, 28);
    m.pipe(X * 0.096, X * 0.098, 0.214, 0.214, 0x5c5c60, 26);
    for i in 0..10 {
        let (s, c) = (i as f32 * TAU / 10.).sin_cos();
        let v = vec3(0., s, c);
        let r = v.cross(X);
        m.obb(
            X * 0.124 + v * 0.145,
            X * 0.044,
            r * 0.027,
            v * 0.205 + r * 0.045,
            CHROME | 0x7e8089,
        );
    }
    m.pipe(X * 0.103, X * 0.156, 0.072, 0.06, BLACK, 12);
    m.pipe(X * 0.154, X * 0.158, 0.031, 0.031, 0xdd7225, 12);
    m
}
