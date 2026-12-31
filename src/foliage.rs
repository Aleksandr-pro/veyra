// One RGBA-free atlas shared by the landscape, sun depth and grass passes.
// RGB = silhouette, diffuse value, secondary pigment (seed heads or twigs).
// Paint in premultiplied form so small leaves retain their colour through mips.
use crate::{gl::*, mesh::Rng};
use glam::{vec2, Vec2};
use std::f32::consts::TAU;
const SIZE: usize = 256;
struct Tile {
    data: Vec<u8>,
    index: usize,
}
impl Tile {
    fn dab(&mut self, p: Vec2, r: f32, v: f32, accent: u8) {
        let x = p.x as i32;
        let y = p.y as i32;
        let d = r.ceil() as i32;
        for j in (y - d).max(3)..=(y + d).min(252) {
            for i in (x - d).max(3)..=(x + d).min(252) {
                if (vec2(i as f32, j as f32) - p).length_squared() > r * r {
                    continue;
                }
                let at = 3
                    * ((j as usize + self.index / 4 * SIZE) * 4 * SIZE
                        + i as usize
                        + self.index % 4 * SIZE);
                self.data[at..at + 3].copy_from_slice(&[255, v as u8, accent]);
            }
        }
    }
    fn line(&mut self, a: Vec2, b: Vec2, r: f32, end: f32, v: f32, accent: u8) {
        let steps = a.distance(b).ceil() as usize + 1;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            self.dab(a.lerp(b, t), r + (end - r) * t, v, accent);
        }
    }
    fn grass(&mut self, rng: &mut Rng) {
        let k = self.index;
        for _ in 0..[137, 98, 103, 90][k] {
            let x = rng.range(-1., 1.);
            let tip = rng.next_f();
            let a = vec2(128. + x * 86., 4.);
            let bend = x * rng.range(7., 35.) + rng.range(-24., 24.);
            let bloom = k > 0 && tip > 0.927;
            let h = (if bloom { 211. } else { rng.range(40., 208.) }) * (1. - x.abs() * 0.29);
            let width = rng.range(0.78, if k == 0 { 1.96 } else { 1.54 });
            let shade = rng.range(96., 201.);
            let mut prev = a;
            for j in 1..=6 {
                let t = j as f32 / 6.;
                let b = a + vec2(bend * t * t, h * t * (1. - 0.11 * t));
                self.line(
                    prev,
                    b,
                    width * (1.14 - t) + 0.44,
                    width * (1. - t) + 0.38,
                    shade * (0.46 + 0.69 * t),
                    0,
                );
                prev = b;
            }
            if bloom {
                if k == 3 {
                    for j in 0..6 {
                        self.dab(
                            prev + Vec2::from_angle(j as f32 * TAU / 6.) * 3.2,
                            2.25,
                            240.,
                            255,
                        );
                    }
                    self.dab(prev, 2.1, 161., 120);
                } else {
                    for j in 0..11 {
                        let s = if j % 2 == 0 { 1. } else { -1. };
                        let p = prev + vec2(bend * 0.033, 2.1) * j as f32;
                        self.line(
                            p,
                            p + vec2(3.1 * s + bend * 0.065, 6.2),
                            1.42,
                            0.5,
                            shade + 50.,
                            if k == 1 { 145 } else { 238 },
                        );
                    }
                }
            }
        }
    }
    fn branch(&mut self, rng: &mut Rng) {
        let k = self.index - 4;
        let root = vec2(128., if k == 2 { 20. } else { 86. });
        // Irregular sprays, each with a distinct highlight and leaf direction.
        for i in 0..[47, 48, 87, 41][k] {
            let angle = i as f32 * 2.4 + rng.range(-0.19, 0.19);
            let d = Vec2::from_angle(angle);
            let center = if k == 2 {
                let y = rng.range(28., 231.);
                vec2(128. + d.x * rng.range(24., 81.) * (1.16 - y * 0.0036), y)
            } else {
                vec2(128., 129.)
                    + d * vec2(1., if k == 1 { 0.75 } else { 0.95 }) * rng.range(22., 100.)
            };
            let tone = rng.range(78., 156.) + 0.23 * center.y;
            let fork = root.lerp(center, 0.63) + vec2(rng.range(-7., 7.), -10.);
            self.line(root, fork, 1.94, 1.17, 74., 240);
            self.line(fork, center, 1.15, 0.7, 100., 172);
            for _ in 0..7 {
                let end = center + Vec2::from_angle(rng.range(0., TAU)) * rng.range(5., 22.);
                self.line(center, end, 0.92, 0.6, tone * 0.67, 42);
                let size = [3.35, 1.92, 3.65, 1.83][k];
                for _ in 0..12 {
                    let p = end + vec2(rng.range(-9., 9.), rng.range(-8., 8.));
                    let v = tone * rng.range(0.56, 1.26) + 0.9 * (p.y - center.y);
                    let lean = rng.range(-6., 6.);
                    let tip = match k {
                        0 => vec2(lean, 3.9),
                        1 => vec2(lean + d.x * 3., 6.),
                        2 => vec2(lean, 8.),
                        _ => vec2(lean, -9.),
                    };
                    self.line(p, p + tip, size * rng.range(0.64, 1.25), 0.64, v, 0);
                }
            }
        }
    }
}
pub(crate) fn generate() -> Vec<u8> {
    let mut atlas = Tile {
        data: vec![0; 8 * SIZE * SIZE * 3],
        index: 0,
    };
    let mut rng = Rng(325796);
    for i in 0..8 {
        atlas.index = i;
        if i < 4 {
            atlas.grass(&mut rng)
        } else {
            atlas.branch(&mut rng)
        }
    }
    atlas.data
}
pub(super) unsafe fn upload() -> u32 {
    let data = generate();
    let t = texture();
    glTexImage2D(
        TEX,
        0,
        0x8051,
        1024,
        512,
        0,
        0x1907,
        0x1401,
        data.as_ptr().cast(),
    );
    glGenerateMipmap(TEX);
    glTexParameteri(TEX, 0x2801, 0x2703);
    t
}

#[test]
fn atlas_keeps_transparent_margins_and_pigments() {
    let texture = generate();
    for tile in 0..8 {
        let mut coverage = 0;
        let mut accent = 0;
        for y in 0..SIZE {
            for x in 0..SIZE {
                let i = 3 * ((y + tile / 4 * SIZE) * 4 * SIZE + x + tile % 4 * SIZE);
                let pixel = &texture[i..i + 3];
                if x < 3 || y < 3 || x > 252 || y > 252 {
                    assert_eq!(pixel, [0, 0, 0]);
                }
                coverage += usize::from(pixel[0] > 0);
                accent += usize::from(pixel[2] > 0);
            }
        }
        assert!(
            (4000..52000).contains(&coverage),
            "{tile} coverage {coverage}"
        );
        if (1..4).contains(&tile) {
            assert!(accent > 25);
        }
    }
}
