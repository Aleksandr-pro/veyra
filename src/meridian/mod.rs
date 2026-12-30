//! Meridian. Distances are metres. The approach is anchored at MAIN[8].
//! Addresses are shared by streaming, collision generation and the road atlas.
mod architecture;
mod bridge;
mod coast;
mod interchange;
pub(crate) mod render;
pub mod sky;
mod street;
pub(crate) mod traffic;
use crate::{mesh::*, road::*};
pub use bridge::deck;
use glam::{vec2, vec3, Vec2, Vec3, Vec3Swizzles};
use std::f32::consts::TAU;
const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;
pub const PIN: Vec2 = Vec2::new(106., -1894.);
const ORIGIN: Vec2 = Vec2::new(100., -2304.);
const BLOCK: Vec2 = Vec2::new(144., 128.);
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum District {
    Core,
    Retail,
    Residential,
    Port,
    Park,
    Parking,
    Interchange,
}
#[derive(Clone, Copy)]
pub struct Site {
    pub i: i32,
    pub j: i32,
    pub center: Vec2,
    pub district: District,
    pub seed: u32,
}

fn width(i: i32) -> f32 {
    match i.abs() {
        0 => 12.,
        7 | 3 | 5 => 9.,
        _ => 6.,
    }
}
fn node(i: i32, j: i32) -> Vec2 {
    ORIGIN + vec2(i as f32, j as f32) * BLOCK
}
fn site(i: i32, j: i32) -> Site {
    let mut seed = (8 + i) as u32 * 137 + (j + 10) as u32 * 10701;
    seed = (seed ^ (seed >> 9)).wrapping_mul(0x9e3779b9);
    seed ^= seed >> 16;
    let district = match (i, j) {
        (_, -2) => District::Interchange,
        (-2, 3) | (1, 2) | (3, 0) | (-4, 4) | (5, -5) | (-6, -4) | (0, -4) | (4, 4) | (-3, -1) => {
            District::Parking
        }
        (-7..=-4, -7..=0) => District::Port,
        (-2..=-1, 1) | (1..=2, -4) | (4..=5, 2) | (-5, 3..=5) | (-1, 5) | (-3, -6) | (3, 5) => {
            District::Park
        }
        (-2..=1, -1..=2) | (2, 0..=1) | (-1, -3) => District::Core,
        (-1 | 0, _) | (_, 0) | (_, 3) | (-3, _) | (3, _) => District::Retail,
        _ if seed % 11 == 0 => District::Park,
        _ => District::Residential,
    };
    Site {
        i,
        j,
        center: node(i, j) + BLOCK * 0.5,
        district,
        seed,
    }
}
pub fn island(p: Vec2) -> bool {
    ((p - ORIGIN).abs() - BLOCK * 7.).max_element() <= 9.
}
pub fn approach(p: Vec2) -> bool {
    p.y <= -316. && p.y >= -1399. && (p.x - 100.).abs() <= 9.55
}
pub fn in_world(p: Vec2) -> bool {
    p.y <= -316. && (approach(p) || island(p))
}
pub fn ground(p: Vec2) -> Option<f32> {
    if p.y > -316. {
        return None;
    }
    if approach(p) {
        let h = deck(p.y);
        return Some(if p.y >= -322. {
            road_y(p)
        } else if p.y > -334. {
            h + (road_y(p) - h) * smooth((p.y + 334.) / 12.)
        } else {
            h
        });
    }
    if !island(p) {
        return if p.y < -432. { Some(-6.) } else { None };
    }
    let addr = ((p - ORIGIN) / BLOCK)
        .floor()
        .clamp(Vec2::splat(-7.), Vec2::splat(6.));
    let (i, j) = (addr.x as i32, addr.y as i32);
    if matches!(
        site(i, j).district,
        District::Interchange | District::Parking
    ) {
        return Some(6.);
    }
    let d = p - node(i, j);
    let margin = (d - vec2(width(i), width(j)))
        .min(BLOCK - d - vec2(width(i + 1), width(j + 1)))
        .min_element();
    Some(6. + 0.18 * smooth(margin / 0.65))
}
pub fn upper(p: Vec2, ride: f32) -> Option<f32> {
    if (p.y + 2496.).abs() > 45. {
        return None;
    }
    interchange::elevated(p).filter(|h| ride > *h - 3.5)
}
pub fn tunnel(p: Vec2) -> bool {
    (p.x - 100.).abs() < 15. && (p.y + 2496.).abs() < 48.
}
pub(crate) fn roads() -> Vec<Vec<Vec3>> {
    let mut ret = vec![(0..=137)
        .map(|n| {
            let z = (-316. - 8. * n as f32).max(-1408.);
            vec3(100., ground(vec2(100., z)).unwrap(), z)
        })
        .collect()];
    for i in -7..=7 {
        for (a, b) in [(node(i, -7), node(i, 7)), (node(-7, i), node(7, i))] {
            let n = (a.distance(b) / 8.) as usize;
            ret.push(
                (0..=n)
                    .map(|k| lift(a.lerp(b, k as f32 / n as f32), 6.))
                    .collect(),
            );
        }
    }
    for id in 0..196 {
        let s = address(id);
        if s.district == District::Parking {
            ret.push(
                (-9..=9)
                    .map(|k| lift(s.center + vec2(k as f32 * 8., 0.), 6.))
                    .collect(),
            );
        }
    }
    ret.extend(interchange::routes());
    ret
}
pub(crate) fn address(id: usize) -> Site {
    site(id as i32 % 14 - 7, id as i32 / 14 - 7)
}
pub(crate) fn populate(w: &mut World) {
    for id in 0..196 {
        let s = address(id);
        street::solids(&s, w);
        architecture::solids(&s, w);
    }
    bridge::solids(w);
    coast::solids(w);
    interchange::solids(w);
}
const SECTORS: usize = 196 + 13;
fn center(id: usize) -> Vec2 {
    if id < 196 {
        address(id).center
    } else {
        vec2(100., -358. - 84. * (id - 196) as f32)
    }
}
fn sector(id: usize, lod: u8) -> Mesh {
    let mut m = Mesh::default();
    if id >= 196 {
        bridge::section((id - 196) as i32, lod, &mut m);
        return m;
    }
    let s = address(id);
    let Site { i, j, .. } = s;
    let a = node(i, j);
    let b = a + BLOCK;
    let lo = a - vec2(if i == -7 { 9. } else { 0. }, if j == -7 { 9. } else { 0. });
    let hi = b + vec2(if i == 6 { 9. } else { 0. }, if j == 6 { 9. } else { 0. });
    m.quad(
        lift(lo, 6.),
        vec3(lo.x, 6., hi.y),
        lift(hi, 6.),
        vec3(hi.x, 6., lo.y),
        ROAD | 0x4b4b4d,
    );
    if !matches!(s.district, District::Parking | District::Interchange) {
        let u = a + vec2(width(i), width(j));
        let v = b - vec2(width(i + 1), width(j + 1));
        m.block(
            lift((u + v) * 0.5, 6.08),
            lift(v - u, 0.20),
            (127 << 24) | 0xb0aca0,
        );
        if lod == 2 {
            for axis in [X, Z] {
                let t = Y.cross(axis);
                let d = lift(v - u, 0.);
                for side in [-1., 1.] {
                    let p = lift((u + v) * 0.5, 6.15) + axis * (d.dot(axis) * 0.5 - 0.15) * side;
                    m.obb(
                        p,
                        axis * 0.31,
                        Y * 0.09,
                        t * (d.dot(t).abs() - 0.32),
                        (112 << 24) | 0xd6d3c7,
                    );
                    for k in [-22., 22.] {
                        let q = p - axis * 0.39 * side + t * k - Y * 0.142;
                        m.obb(q, axis * 0.41, Y * 0.014, t * 1., (113 << 24) | 0x1c2226);
                        for n in -5..=5 {
                            m.obb(
                                q + Y * 0.011 + t * (n as f32 * 0.083),
                                axis * 0.4,
                                Y * 0.011,
                                t * 0.024,
                                (113 << 24) | 0x7e7972,
                            );
                        }
                    }
                }
            }
        }
    }
    if s.district == District::Interchange {
        interchange::build(&s, lod, &mut m);
    } else {
        architecture::buildings(&s, lod, &mut m);
        street::dress(&s, lod, &mut m);
    }
    if i == -7 || i == 6 || j == -7 || j == 6 {
        coast::build(&s, lod, &mut m);
    }
    m
}
