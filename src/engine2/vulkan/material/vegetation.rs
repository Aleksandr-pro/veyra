//! Opt-in Engine 2 vegetation. Atlas channels keep the original shader ABI:
//! coverage, premultiplied luminance, woody pigment. No world placement or
//! collisions change. Curved cards are rebuilt before indexed spatial packing.
use super::*;
use crate::{
    mesh::{Rng, Vertex},
    scenery::MapMesh,
};
use glam::vec2;

const TILE: usize = 256;
const W: usize = TILE * 4;
const H: usize = TILE * 2;

struct Atlas {
    bytes: Vec<u8>,
    tile: usize,
}
impl Atlas {
    fn put(&mut self, x: i32, y: i32, a: f32, l: f32, wood: f32) {
        if !(3..253).contains(&x) || !(3..253).contains(&y) {
            return;
        }
        let i = 3 * ((y as usize + self.tile / 4 * TILE) * W + x as usize + self.tile % 4 * TILE);
        let a = a.clamp(0., 1.);
        let old = self.bytes[i] as f32 / 255.;
        let blend = 1. - a;
        self.bytes[i] = (255. * (a + old * blend)).round() as u8;
        self.bytes[i + 1] =
            (255. * a * l.clamp(0., 1.) + self.bytes[i + 1] as f32 * blend).round() as u8;
        self.bytes[i + 2] =
            (255. * a * wood.clamp(0., 1.) + self.bytes[i + 2] as f32 * blend).round() as u8;
    }
    // Tapered narrow elliptical lanceolate/ovate leaves, modeled vein,
    // edge serrations and soft curved surface illumination.
    fn leaf(&mut self, root: Vec2, tip: Vec2, width: f32, tone: f32, serration: f32, wood: f32) {
        let axis = tip - root;
        let len = axis.length();
        if len < 0.15 {
            return;
        }
        let u = axis / len;
        let v = vec2(-u.y, u.x);
        let lo = root.min(tip) - width - 2.;
        let hi = root.max(tip) + width + 2.;
        for y in lo.y.floor().max(3.) as i32..=hi.y.ceil().min(252.) as i32 {
            for x in lo.x.floor().max(3.) as i32..=hi.x.ceil().min(252.) as i32 {
                let d = vec2(x as f32 + 0.5, y as f32 + 0.5) - root;
                let t = d.dot(u) / len;
                if t < 0. || t > 1. {
                    continue;
                }
                let shape = (std::f32::consts::PI * t).sin().max(0.).powf(0.77);
                let w = width * shape * (1. + serration * (t * 46.).sin()) + 0.09;
                let q = d.dot(v) / w;
                let a = ((1. - q.abs()) * w + 0.5).clamp(0., 1.);
                if a <= 0. {
                    continue;
                }
                let vein = (1. - d.dot(v).abs() / 0.7).clamp(0., 1.) * 0.13;
                let secondary =
                    (1. - ((t * 8. - q.abs() * 0.55).fract() - 0.5).abs() * 9.).max(0.) * 0.045;
                let shade = tone
                    * (0.73 + 0.25 * (1. - q * q).max(0.).sqrt() + 0.13 * q + 0.13 * t)
                    + vein
                    + secondary;
                self.put(x, y, a, shade, wood);
            }
        }
    }
    fn twig(&mut self, a: Vec2, b: Vec2, w: f32) {
        self.leaf(a, b, w, 0.40, 0., 0.84);
    }
    fn branch(&mut self, seed: u32) {
        let k = self.tile - 4;
        let mut rng = Rng(seed);
        let root = vec2(128., if k == 1 || k == 2 { 18. } else { 52. });
        let conifer = k == 1 || k == 2;
        let leader = vec2(128., 241.);
        self.twig(root, leader, if conifer { 1.5 } else { 2.4 });
        // Uneven bough whorls and interleaved terminal growth. Silhouettes
        // are varied by relative elevation, not just a flat circular mask.
        let count = if conifer { 17 } else { 20 };
        for i in 0..count {
            let f = (i as f32 + 0.5) / count as f32;
            let side = if i % 2 == 0 { -1. } else { 1. };
            let a = root.lerp(leader, f * 0.89 + 0.045);
            let reach = if conifer {
                (1. - f * 0.81) * 108.
            } else {
                (f * std::f32::consts::PI).sin() * 109.
            };
            let b = a + vec2(
                side * reach * rng.range(0.68, 1.04),
                rng.range(10., 37.) + if conifer { f * 8. } else { 13. },
            );
            self.twig(a, b, 1.45 * (1. - f * 0.65));
            let axis = (b - a).normalize_or_zero();
            let across = vec2(-axis.y, axis.x);
            let n = if conifer { 10 } else { 7 };
            for j in 0..n {
                let t = (j as f32 + 0.55) / n as f32;
                let base = a.lerp(b, t);
                for sign in [-1., 1.] {
                    let r = (1. - t * 0.60) * rng.range(8., if conifer { 23. } else { 28. });
                    let p = base + (axis * 0.57 + across * sign * 0.82) * r;
                    self.twig(base, p, 0.64);
                    let s = (p - base).normalize_or_zero();
                    let norm = vec2(-s.y, s.x);
                    let leaves = if conifer { 10 } else { 5 };
                    for z in 0..leaves {
                        let t = (z as f32 + 0.65) / leaves as f32;
                        let q = base.lerp(p, t);
                        for sign in [-1., 1.] {
                            let l = if conifer {
                                rng.range(3.5, 8.8)
                            } else {
                                rng.range(6.5, 14.)
                            };
                            let end = q + (s * 0.47 + norm * sign * 0.88) * l;
                            let width = if conifer {
                                rng.range(0.48, 1.06)
                            } else {
                                rng.range(2.05, 4.25)
                            };
                            let shade = rng.range(0.32, 0.65) * (0.84 + 0.23 * f);
                            self.leaf(q, end, width, shade, if conifer { 0. } else { 0.065 }, 0.);
                        }
                    }
                }
            }
        }
    }
}
pub(super) fn texture() -> LabTexture {
    let mut a = Atlas {
        bytes: crate::foliage::generate(),
        tile: 0,
    };
    // Retain the rooted meadow atlas exactly, replace the four woody sprays.
    a.bytes[W * TILE * 3..].fill(0);
    for i in 4..8 {
        a.tile = i;
        a.branch(0x45c97b2d ^ (i as u32 * 0x12711));
    }
    // Reuse the CC0 Tree Small 02 photographic leaf sprays already credited
    // by VEYRA. Preserve alpha, local leaf illumination and twig pigment in
    // the landscape's original RGB mask ABI. Conifers retain needle anatomy.
    let scanned = crate::materials::lab_texture("canopyAtlas").expect("bundled leaf scans");
    for (tile, source) in [(4, 0), (7, 3)] {
        a.tile = tile;
        for y in 3..253 {
            for x in 3..253 {
                let mut cov = 0.;
                let mut lum = 0.;
                let mut woody = 0.;
                for oy in 0..2 {
                    for ox in 0..2 {
                        let sx = source % 2 * 512 + x * 2 + ox;
                        let sy = source / 2 * 512 + (255 - y) * 2 + oy;
                        let i = 4 * (sy * 1024 + sx);
                        let p = &scanned.bytes[i..i + 4];
                        let alpha = p[3] as f32 / 255.;
                        cov += alpha;
                        let l =
                            (0.22 * p[0] as f32 + 0.68 * p[1] as f32 + 0.10 * p[2] as f32) / 255.;
                        lum += alpha * (l * 0.96 + 0.11).clamp(0., 1.);
                        woody += alpha * if p[0] > p[1] { 0.62 } else { 0. };
                    }
                }
                if cov > 0.08 {
                    a.put(x as i32, y as i32, cov * 0.25, lum / cov, woody / cov);
                }
            }
        }
    }
    assert_eq!(a.bytes.len(), W * H * 3);
    LabTexture {
        width: W as u32,
        height: H as u32,
        layers: 1,
        channels: 3,
        array: false,
        repeat_x: false,
        repeat_y: false,
        bytes: a.bytes,
    }
}

#[derive(Default, Debug)]
pub(super) struct ArtStats {
    pub cards: usize,
    pub extra_triangles: usize,
    pub conifer_fans: usize,
}
// Recognize the exact paired quad pattern produced by flora::spray. Leave
// everything else byte-for-byte unchanged, including original snow material.
// A bowed center breaks the flat intersecting-card look while keeping the
// original leaf UVs and the support/collision footprint.
pub(super) fn shape_canopies(map: &mut MapMesh) -> ArtStats {
    let mut stats = ArtStats::default();
    let mut start = 0usize;
    for (mesh, tile) in map.blocks.iter_mut().zip(map.tiles.iter_mut()) {
        let old = std::mem::take(&mut mesh.0);
        let mut out = Vec::with_capacity(old.len());
        let mut i = 0;
        while i < old.len() {
            let a = &old[i..];
            let matched = a.len() >= 6
                && a[..6]
                    .iter()
                    .all(|v| matches!(v.c[3], 32..=35 | 106) && v.c == a[0].c)
                && a[0].p == a[3].p
                && a[2].p == a[4].p
                && a[0].n[..2] == [-127, -127]
                && a[1].n[..2] == [127, -127]
                && a[2].n[..2] == [127, 127]
                && a[5].n[..2] == [-127, 127];
            let paired = matched
                && a.len() >= 12
                && matches!(a[0].c[3], 33 | 34 | 106)
                && a[6..12].iter().all(|v| v.c == a[0].c)
                && a[6].p == a[9].p
                && a[8].p == a[10].p
                && a[6].n[..2] == [-127, -127]
                && a[7].n[..2] == [127, -127]
                && a[8].n[..2] == [127, 127]
                && a[11].n[..2] == [-127, 127]
                && ((Vec3::from(a[0].p) + Vec3::from(a[2].p))
                    - (Vec3::from(a[6].p) + Vec3::from(a[8].p)))
                .length()
                    < 2.;
            if paired {
                let p = Vec3::from(a[0].p);
                let q = Vec3::from(a[1].p);
                let r = Vec3::from(a[2].p);
                let s = Vec3::from(a[5].p);
                let c = (p + q + r + s) * 0.25;
                let width = (q - p).length() * 0.5;
                let tall = (s - p).length() * 0.5;
                let axis = (q - p).xz().normalize_or_zero();
                let theta = axis.y.atan2(axis.x);
                let count = 3;
                // An actual radial branch tier: each spray has a distinct
                // azimuth, inner root and raised tip, instead of intersecting
                // vertical planes. Needle ribbons sit on these oblique fans.
                for j in 0..count {
                    let angle = theta + j as f32 * std::f32::consts::TAU / 3.;
                    let dir = Vec3::new(angle.cos(), 0., angle.sin());
                    let side = Vec3::Y.cross(dir);
                    let u = side * width * 0.84;
                    let v = Vec3::Y * tall * 0.80 + dir * width * 0.53;
                    let center = c + dir * width * 0.20;
                    let points = [
                        center - u - v,
                        center + u - v,
                        center + u + v,
                        center - u + v,
                    ];
                    let normals = [[-127, -127], [127, -127], [127, 127], [-127, 127]];
                    let mut vertices = [a[0]; 4];
                    for (k, v) in vertices.iter_mut().enumerate() {
                        v.p = points[k].to_array();
                        v.n[0] = normals[k][0];
                        v.n[1] = normals[k][1];
                    }
                    out.extend([
                        vertices[0],
                        vertices[1],
                        vertices[2],
                        vertices[0],
                        vertices[2],
                        vertices[3],
                    ]);
                }
                stats.conifer_fans += 1;
                stats.cards += 2;
                stats.extra_triangles += 2;
                i += 12;
            } else if matched {
                let [p, q, r, s] = [a[0], a[1], a[2], a[5]];
                let u = Vec3::from(q.p) - Vec3::from(p.p);
                let v = Vec3::from(s.p) - Vec3::from(p.p);
                let normal = u.cross(v).normalize_or_zero();
                let bow = (u.length().min(v.length()) * 0.13).min(0.90);
                let mid = |a: Vertex, b: Vertex| {
                    let mut c = a;
                    c.p = ((Vec3::from(a.p) + Vec3::from(b.p)) * 0.5 + normal * bow).to_array();
                    c.n[0] = 0;
                    c
                };
                let l = mid(p, q);
                let h = mid(s, r);
                out.extend([p, l, h, p, h, s, l, q, r, l, r, h]);
                stats.cards += 1;
                stats.extra_triangles += 2;
                i += 6;
            } else {
                out.extend_from_slice(&a[..3]);
                i += 3;
            }
        }
        // Update tile sphere and index offsets because new bowed cards are
        // larger than their original planar bounds. No stale culling.
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        for v in &out {
            lo = lo.min(v.p.into());
            hi = hi.max(v.p.into());
        }
        tile.center = (lo + hi) * 0.5;
        tile.radius = lo.distance(hi) * 0.5;
        tile.begin = start as i32;
        tile.count = out.len() as i32;
        start += out.len();
        mesh.0 = out;
    }
    map.count = start;
    stats
}

pub(super) struct GrassFrame {
    pub seeds: Vec<Vertex>,
    pub casters: Vec<Vertex>,
    pub near: u32,
    pub params: Params,
    pub depth: Params,
    pub examined: usize,
}
pub(super) struct GrassScene<'a> {
    patches: std::borrow::Cow<'a, [crate::scenery::flora::Patch]>,
    grid: BTreeMap<(i32, i32), Vec<usize>>,
    radius: f32,
}
impl<'a> GrassScene<'a> {
    pub fn new(patches: &'a [crate::scenery::flora::Patch]) -> Self {
        Self::from_patches(std::borrow::Cow::Borrowed(patches))
    }
    pub fn owned(patches: Vec<crate::scenery::flora::Patch>) -> GrassScene<'static> {
        GrassScene::from_patches(std::borrow::Cow::Owned(patches))
    }
    fn from_patches(patches: std::borrow::Cow<'a, [crate::scenery::flora::Patch]>) -> Self {
        let mut grid = BTreeMap::<_, Vec<_>>::new();
        let mut radius = 0f32;
        for (i, p) in patches.iter().enumerate() {
            grid.entry((
                (p.center.x / 16.).floor() as i32,
                (p.center.z / 16.).floor() as i32,
            ))
            .or_default()
            .push(i);
            radius = radius.max(p.radius);
        }
        Self {
            patches,
            grid,
            radius,
        }
    }
    pub fn frame(&self, plan: &FramePlan) -> GrassFrame {
        let v = plan.view;
        let range = 52.;
        let frustum = crate::visibility::Frustum::from_matrix(v.vp);
        let mut near = Vec::new();
        let mut far = Vec::new();
        let mut casters = Vec::new();
        let mut examined = 0;
        let light_frustum = crate::visibility::Frustum::from_matrix(plan.light.light);
        let at = v.eye.xz();
        let r = range + self.radius;
        let lo = ((at - r) / 16.).floor().as_ivec2();
        let hi = ((at + r) / 16.).floor().as_ivec2();
        let mut candidates = Vec::new();
        for z in lo.y..=hi.y {
            for x in lo.x..=hi.x {
                if let Some(i) = self.grid.get(&(x, z)) {
                    candidates.extend(i.iter().copied());
                }
            }
        }
        candidates.sort_unstable();
        for i in candidates {
            let patch = &self.patches[i];
            examined += 1;
            if patch.center.distance_squared(v.eye) > (range + patch.radius).powi(2) {
                continue;
            }
            let main = frustum.sphere(patch.center, patch.radius + 2.8);
            let shadow = patch.center.distance_squared(v.eye) < (20. + patch.radius).powi(2)
                && light_frustum.sphere(patch.center, patch.radius + 2.8);
            if !main && !shadow {
                continue;
            }
            for &seed in &patch.seeds {
                let root = Vec3::from(seed.p);
                let dist = root.distance_squared(v.eye);
                if dist >= range * range {
                    continue;
                }
                let phase = ((root.x.to_bits() ^ root.z.to_bits().rotate_left(9))
                    .wrapping_mul(0x9e3779b9)
                    >> 24) as f32
                    / 255.;
                let transition = 13. + 7. * phase;
                let detailed = dist < transition * transition;
                if detailed && shadow && light_frustum.sphere(root, 2.8) {
                    casters.push(seed);
                }
                if main && frustum.sphere(root, 2.8) {
                    if detailed {
                        near.push(seed);
                    } else {
                        far.push(seed);
                    }
                }
            }
        }
        let near_count = near.len() as u32;
        near.extend(far);
        let mut params = Params::new(Family::Grass);
        params.mat("vp", v.vp);
        params.mat("light", plan.light.light);
        params.vec("eye", v.eye.extend(v.clock));
        params.vec("car", plan.car);
        params.vec(
            "environment",
            Vec4::new(
                range,
                v.wet as u8 as f32,
                v.dir.dot(plan.light.sun).max(0.),
                plan.light.winter.x,
            ),
        );
        params.vec("sunlight", plan.light.sun.extend(plan.light.city_light.x));
        let mut depth = Params::new(Family::GrassDepth);
        // Same deformation and view-dependent LOD, light projection only.
        depth.bytes.copy_from_slice(&params.bytes);
        depth.mat("vp", plan.light.light);
        GrassFrame {
            seeds: near,
            casters,
            near: near_count,
            params,
            depth,
            examined,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn canopy_transform_preserves_nonvegetation_and_bounds() {
        use crate::mesh::Mesh;
        use crate::scenery::{MapMesh, Tile};
        let mut m = Mesh::default();
        m.tri(Vec3::ZERO, Vec3::X, Vec3::Z, crate::mesh::ROAD | 0x555555);
        let orig = m.0.clone();
        let c = Vec3::new(4., 6., 8.);
        for axis in [Vec3::X, Vec3::Z] {
            let x = axis * 2.;
            let up = Vec3::Y * 3.;
            m.smooth(
                [c - x - up, c + x - up, c + x + up, c - x + up],
                [
                    -Vec3::X - Vec3::Y,
                    Vec3::X - Vec3::Y,
                    Vec3::X + Vec3::Y,
                    -Vec3::X + Vec3::Y,
                ],
                (33 << 24) | 0x596c35,
            );
        }
        let mut map = MapMesh {
            count: m.0.len(),
            meadow: vec![],
            blocks: vec![m],
            tiles: vec![Tile {
                center: Vec3::ZERO,
                radius: 100.,
                begin: 0,
                count: 15,
                range: 520.,
                lod: 0,
                lod_center: Vec2::ZERO,
            }],
        };
        let result = shape_canopies(&mut map);
        assert_eq!(result.conifer_fans, 1);
        assert_eq!(result.extra_triangles, 2);
        assert_eq!(map.count, 21);
        for (a, b) in map.blocks[0].0[..3].iter().zip(orig) {
            assert_eq!((a.p, a.n, a.c), (b.p, b.n, b.c));
        }
        for v in &map.blocks[0].0 {
            assert!(Vec3::from(v.p).is_finite());
            assert!(Vec3::from(v.p).distance(map.tiles[0].center) <= map.tiles[0].radius + 0.001);
        }
    }
    #[test]
    fn shadow_and_color_share_exact_deformation_abi() {
        assert_eq!(layout::GRASS_FIELDS, layout::GRASS_DEPTH_FIELDS);
        assert_eq!(layout::GRASS_BYTES, layout::GRASS_DEPTH_BYTES);
        assert_eq!(layout::WORLD_FIELDS, layout::BOTANICAL_WORLD_FIELDS);
        assert_eq!(layout::WORLD_BYTES, layout::BOTANICAL_WORLD_BYTES);
        assert_eq!(layout::WORLD_SAMPLERS, layout::BOTANICAL_WORLD_SAMPLERS);
    }
    #[test]
    fn leaf_atlas_has_coverage_and_premultiplied_channels() {
        let a = texture();
        let b = texture();
        assert_eq!(a.bytes, b.bytes);
        assert_eq!(
            a.bytes[..W * TILE * 3],
            crate::foliage::generate()[..W * TILE * 3]
        );
        for t in 4..8 {
            let mut cover = 0;
            let mut woods = 0;
            for y in 0..TILE {
                for x in 0..TILE {
                    let i = 3 * ((y + t / 4 * TILE) * W + x + t % 4 * TILE);
                    let p = &a.bytes[i..i + 3];
                    assert!(p[1] <= p[0] && p[2] <= p[0]);
                    if x < 3 || x > 252 || y < 3 || y > 252 {
                        assert_eq!(p, [0, 0, 0]);
                    }
                    cover += usize::from(p[0] > 110);
                    woods += usize::from(p[2] > 30);
                }
            }
            assert!((3500..42000).contains(&cover), "{t} coverage {cover}");
            assert!(woods > 100);
        }
    }
}
