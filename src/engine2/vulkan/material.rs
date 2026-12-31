//! Real VEYRA opaque-map material migration. This is a standalone parity pass
//! (not the complete gameplay renderer): original vertices, authored maps,
//! shader calculations, explicit uniform ABI, device-local assets and GPU
//! draw commands. Shadow/mirror/sky/post/traffic are separate future passes.
use super::{err, ComputeCuller, Context, LabResult};
use crate::engine2::culling::{Candidate, ClipDepth, DrawCommand, PlaneSet};
use crate::{
    indexed::{self, Geometry},
    materials::LabTexture,
    mesh::Vertex,
    road::World,
};
use ash::{vk, Device};
use glam::{Mat4, Vec2, Vec3, Vec3Swizzles, Vec4};
use std::{collections::BTreeMap, io::Cursor, mem::size_of};
mod gpu;
#[path = "material_shaders/layout.rs"]
mod layout;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FieldKind {
    Mat4,
    Vec4,
    Int,
}
#[derive(Clone, Copy, Debug)]
struct Field {
    name: &'static str,
    kind: FieldKind,
    offset: usize,
    count: usize,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Family {
    Summer,
    Winter,
    City,
}
impl Family {
    fn fields(self) -> &'static [Field] {
        if self == Self::City {
            layout::CITY_FIELDS
        } else {
            layout::WORLD_FIELDS
        }
    }
    fn uniform_size(self) -> usize {
        if self == Self::City {
            layout::CITY_BYTES
        } else {
            layout::WORLD_BYTES
        }
    }
    fn samplers(self) -> &'static [&'static str] {
        if self == Self::City {
            layout::CITY_SAMPLERS
        } else {
            layout::WORLD_SAMPLERS
        }
    }
    fn spirv(self) -> (&'static [u8], &'static [u8]) {
        let w = include_bytes!("material_shaders/world.vert.spv.zlib");
        match self {
            Self::Summer => (
                w,
                include_bytes!("material_shaders/world_summer.frag.spv.zlib"),
            ),
            Self::Winter => (w, include_bytes!("material_shaders/world.frag.spv.zlib")),
            Self::City => (
                include_bytes!("material_shaders/meridian.vert.spv.zlib"),
                include_bytes!("material_shaders/meridian.frag.spv.zlib"),
            ),
        }
    }
    #[cfg(target_os = "linux")]
    fn gles(self) -> (&'static str, &'static str) {
        let w = include_str!("../../../shaders/world.vert");
        match self {
            Self::Summer => (w, include_str!("../../../shaders/world_summer.frag")),
            Self::Winter => (w, include_str!("../../../shaders/world.frag")),
            Self::City => (
                include_str!("../../../shaders/meridian.vert"),
                include_str!("../../../shaders/meridian.frag"),
            ),
        }
    }
}
struct Params {
    family: Family,
    bytes: Vec<u8>,
}
impl Params {
    fn new(family: Family) -> Self {
        Self {
            family,
            bytes: vec![0; family.uniform_size()],
        }
    }
    fn put(&mut self, name: &str, kind: FieldKind, values: &[u8]) {
        let field = self
            .family
            .fields()
            .iter()
            .find(|f| f.name == name)
            .expect("known generated uniform");
        assert_eq!(field.kind, kind);
        let size = match kind {
            FieldKind::Mat4 => 64,
            FieldKind::Vec4 => 16,
            FieldKind::Int => 4,
        };
        assert_eq!(values.len(), field.count * size);
        self.bytes[field.offset..field.offset + values.len()].copy_from_slice(values);
    }
    fn mat(&mut self, name: &str, value: Mat4) {
        self.put(
            name,
            FieldKind::Mat4,
            &value
                .to_cols_array()
                .into_iter()
                .flat_map(f32::to_ne_bytes)
                .collect::<Vec<_>>(),
        )
    }
    fn vec(&mut self, name: &str, value: Vec4) {
        self.put(
            name,
            FieldKind::Vec4,
            &value
                .to_array()
                .into_iter()
                .flat_map(f32::to_ne_bytes)
                .collect::<Vec<_>>(),
        )
    }
    fn int(&mut self, name: &str, value: i32) {
        self.put(name, FieldKind::Int, &value.to_ne_bytes())
    }
}
#[derive(Clone, Copy)]
struct View {
    family: Family,
    name: &'static str,
    eye: Vec3,
    dir: Vec3,
    vp: Mat4,
    wet: bool,
    climate: u8,
}
impl View {
    fn new(family: Family, name: &'static str, eye: Vec3, look: Vec3, w: u32, h: u32) -> Self {
        let dir = (look - eye).normalize();
        let vp = Mat4::perspective_rh_gl(62f32.to_radians(), w as f32 / h as f32, 0.102, 2200.)
            * Mat4::look_at_rh(eye, look, Vec3::Y);
        Self {
            family,
            name,
            eye,
            dir,
            vp,
            wet: false,
            climate: 2,
        }
    }
    fn climate(mut self, mode: u8) -> Self {
        self.climate = mode;
        self
    }
    fn wet(mut self) -> Self {
        self.wet = true;
        self
    }
    fn params(&self) -> Params {
        let mut p = Params::new(self.family);
        p.mat("vp", self.vp);
        // Deliberately neutral one-texel comparison depth for the isolated
        // material pass. Real shadow/mirror rendering is not yet ported.
        p.mat("light", Mat4::IDENTITY);
        p.mat("mirroredVP", self.vp);
        p.vec("eye", self.eye.extend(4.0));
        p.vec(
            "sun",
            Vec3::new(0.367, 0.125, -0.922).normalize().extend(2.),
        );
        p.vec("car", Vec4::new(-9999., -9999., 0., 1.));
        if self.family == Family::City {
            let mut climate = crate::meridian::sky::Climate::default();
            climate.preset(self.climate as usize);
            p.vec("weather", climate.light());
            p.vec("sun", climate.sun().extend(2.));
            p.vec("dyn", Vec4::new(0., climate.film, 0., 0.));
            p.vec("carPaint", Vec4::ONE);
        } else {
            p.mat("model", Mat4::IDENTITY);
            p.int("terrainQuality", 2);
            p.vec("dynamics", Vec4::new(0., self.wet as u8 as f32, 0., 0.));
            p.vec(
                "garageInfo",
                Vec4::new(
                    crate::garage::CENTER.x,
                    crate::garage::floor(),
                    crate::garage::CENTER.y,
                    0.,
                ),
            );
            if self.family == Family::Winter {
                p.vec("winterWeather", Vec4::new(1., 0.1, 0., 0.))
            }
        }
        p
    }
}
const WIDTH: u32 = 960;
const HEIGHT: u32 = 540;
fn scene_views(world: &World) -> Vec<View> {
    let road = |p: Vec2, name, family| {
        let n = world.nearest(p);
        let base = n.pos;
        let f = n.dir;
        let eye2 = base - f * 5.;
        let eye = Vec3::new(eye2.x, world.ground(eye2) + 3.1, eye2.y);
        let ahead = base + f * 45.;
        let look = Vec3::new(ahead.x, world.ground(ahead) + 1.3, ahead.y);
        View::new(family, name, eye, look, WIDTH, HEIGHT)
    };
    let garage = crate::garage::floor();
    let warehouse = crate::meridian::warehouse_preview(1, false);
    let port_eye = Vec3::new(warehouse.0.x, 9.5, warehouse.0.y);
    let port_dir = crate::road::forward(warehouse.1);
    let city = |name| {
        View::new(
            Family::City,
            name,
            Vec3::new(100., 9.5, -2190.),
            Vec3::new(105., 8., -2310.),
            WIDTH,
            HEIGHT,
        )
    };
    vec![
        road(crate::road::START, "coast", Family::Summer),
        road(crate::road::START, "coast-wet", Family::Summer).wet(),
        View::new(
            Family::Summer,
            "bridge",
            Vec3::new(390., crate::road::road_y(Vec2::new(390., 175.)) + 3.2, 175.),
            Vec3::new(500., crate::road::road_y(Vec2::new(500., 175.)) + 1.4, 175.),
            WIDTH,
            HEIGHT,
        ),
        road(crate::road::VILLAGE_PIN, "village", Family::Summer),
        View::new(
            Family::Summer,
            "garage",
            Vec3::new(542., garage + 1.9, 205.5),
            Vec3::new(532., garage + 1.4, 205.5),
            WIDTH,
            HEIGHT,
        ),
        road(crate::taiga::PIN, "forest", Family::Summer),
        View::new(
            Family::Summer,
            "quarry",
            Vec3::new(1485., world.ground(Vec2::new(1485., 202.)) + 10., 202.),
            Vec3::new(1446., world.ground(Vec2::new(1446., 210.)) + 2., 210.),
            WIDTH,
            HEIGHT,
        ),
        road(crate::winter::PIN, "winter", Family::Winter),
        city("meridian"),
        city("meridian-night").climate(4),
        city("meridian-rain").climate(5),
        View::new(
            Family::City,
            "port",
            port_eye,
            port_eye + Vec3::new(port_dir.x, -0.04, port_dir.y) * 50.,
            WIDTH,
            HEIGHT,
        ),
    ]
}
fn world_candidates(prepared: &indexed::PreparedWorld, view: View) -> Vec<Candidate> {
    let aspect = WIDTH as f32 / HEIGHT as f32;
    let (s, c) = ((62f32.to_radians() * 0.5).tan() * (1. + aspect * aspect).sqrt())
        .atan()
        .sin_cos();
    let mut out = Vec::new();
    for tile in &prepared.tiles {
        let parent = &tile.legacy;
        // Exact existing Ultra-quality parent tile LOD rules. GPU visibility
        // evaluates the remaining actual chunk bounds. We do not lower LOD.
        if parent.lod != 0 {
            let d = parent.lod_center.distance(view.eye.xz());
            if parent.lod >= 7 {
                let chosen = if parent.lod >= 11 {
                    if d < 240. {
                        11
                    } else {
                        12
                    }
                } else if d < 142. {
                    7
                } else if d < 240. {
                    9
                } else {
                    8
                };
                if parent.lod != chosen {
                    continue;
                }
            } else if matches!(parent.lod, 1 | 3) != (d < 164.) {
                continue;
            }
        }
        let delta = parent.center - view.eye;
        let dist = delta.length();
        if parent.center.x > 500. && parent.range == 152. && dist > 152. + parent.radius {
            continue;
        }
        let dot = view.dir.dot(delta);
        let lateral = (delta.length_squared() - dot * dot).max(0.).sqrt();
        if dist > parent.range + parent.radius
            || dot < -parent.radius
            || lateral * c - dot * s > parent.radius
        {
            continue;
        }
        out.extend(
            tile.chunks
                .iter()
                .map(|c| Candidate::new(c.bounds.lo, c.bounds.hi, c.count as u32, c.first as u32)),
        );
    }
    out
}
/// GLES flat attributes use the last indexed vertex; core Vulkan uses first.
/// A cyclic rotation preserves every triangle, winding, index identity and
/// raster order while selecting the original flat material attribute.
fn rotated_indices(src: &[u32]) -> Vec<u32> {
    assert_eq!(src.len() % 3, 0);
    src.chunks_exact(3)
        .flat_map(|x| [x[2], x[0], x[1]])
        .collect()
}
const _: () = assert!(size_of::<Vertex>() == 20);
fn vertex_bytes(v: &[Vertex]) -> &[u8] {
    // repr(C), 20 bytes entirely covered by initialized float/i8/u8 fields.
    unsafe { std::slice::from_raw_parts(v.as_ptr().cast(), std::mem::size_of_val(v)) }
}
fn u32_bytes(v: &[u32]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(v.as_ptr().cast(), std::mem::size_of_val(v)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn material_uniform_offsets() {
        let mut p = Params::new(Family::Summer);
        p.mat("vp", Mat4::IDENTITY);
        p.int("terrainQuality", 2);
        assert_eq!(p.bytes.len(), 528);
        assert_eq!(&p.bytes[192..196], &2i32.to_ne_bytes());
        assert_eq!(&p.bytes[196..208], &[0; 12]);
        assert_eq!(Family::City.uniform_size(), 1456);
        assert_eq!(size_of::<Vertex>(), 20);
    }
    #[test]
    fn last_provoking_vertex_is_preserved_without_winding_change() {
        let src = [0, 1, 2, 4, 3, 7];
        let r = rotated_indices(&src);
        assert_eq!(r, [2, 0, 1, 7, 4, 3]);
        for (s, t) in src.chunks(3).zip(r.chunks(3)) {
            assert_eq!(s[2], t[0]);
            assert_eq!(s[0], t[1]);
            assert_eq!(s[1], t[2]);
        }
    }
    #[test]
    fn all_world_material_names_use_existing_sources() {
        for name in Family::Summer.samplers().iter().filter(|&&n| n != "shade") {
            assert!(crate::materials::lab_texture(name).is_some(), "{name}");
        }
    }
}

#[cfg(target_os = "linux")]
mod gles;
#[derive(Debug, Clone)]
pub struct MaterialEvidence {
    pub scene: &'static str,
    pub candidate_draws: usize,
    pub visible_draws: usize,
    pub indices: usize,
    pub gpu_geometry_bytes: usize,
    pub gpu_index_bytes: usize,
    pub gpu_draw_records: usize,
    pub non_clear_pixels: usize,
    pub mean_abs_rgb: f64,
    pub within_8_pct: f64,
    pub within_32_pct: f64,
    pub exact_pct: f64,
}
#[cfg(target_os = "linux")]
fn write_ppm(path: &std::path::Path, pixels: &[u8]) -> LabResult<()> {
    use std::io::Write;
    let mut f = std::fs::File::create(path).map_err(err)?;
    write!(f, "P6\n{WIDTH} {HEIGHT}\n255\n").map_err(err)?;
    for row in pixels.chunks_exact(WIDTH as usize * 4).rev() {
        let rgb = row
            .chunks_exact(4)
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect::<Vec<_>>();
        f.write_all(&rgb).map_err(err)?;
    }
    Ok(())
}
/// Render original opaque world/city materials through Vulkan with independent
/// GLES reference against identical input snapshots. The output frames are
/// explicitly isolated material-pass evidence, not full gameplay captures.
#[cfg(target_os = "linux")]
pub fn compare_material_passes(output: &std::path::Path) -> LabResult<Vec<MaterialEvidence>> {
    std::fs::create_dir_all(output).map_err(err)?;
    let ctx = Context::new()?;
    println!("Material backend device {:?}", ctx.caps);
    let mut vk = gpu::MaterialRenderer::new(&ctx)?;
    let mut gl = gles::Reference::new()?;
    let mut world = World::new();
    let prepared = indexed::prepare(crate::scenery::build(&mut world), false);
    println!(
        "Real world geometry: {} vertices, {} indices",
        prepared.geometry.vertices.len(),
        prepared.geometry.indices.len()
    );
    let vk_world = vk.mesh(&prepared.geometry)?;
    let gl_world = gles::Mesh::new(&prepared.geometry);
    let mut evidence = Vec::new();
    for view in scene_views(&world) {
        let city;
        let (g, candidates) = if view.family == Family::City {
            city = crate::meridian::engine2_opaque_geometry(view.eye);
            (&city.0, city.1)
        } else {
            (&prepared.geometry, world_candidates(&prepared, view))
        };
        if candidates.is_empty() {
            return Err(format!("{}: no real geometry ranges", view.name));
        }
        let city_mesh;
        let city_gl;
        let (mesh, gl_mesh) = if view.family == Family::City {
            city_mesh = vk.mesh(g)?;
            city_gl = gles::Mesh::new(g);
            (&city_mesh, &city_gl)
        } else {
            (&vk_world, &gl_world)
        };
        let a = gl.render(gl_mesh, &candidates, view)?;
        let b = vk.render(mesh, &candidates, view)?;
        let planes = PlaneSet::from_matrix(view.vp, ClipDepth::GlMinusOneToOne);
        let visible = candidates.iter().filter(|c| planes.visible(c)).count();
        let mut non_clear = 0usize;
        let mut sum = 0u64;
        let mut good8 = 0usize;
        let mut good32 = 0usize;
        let mut exact = 0usize;
        for (x, y) in a.chunks_exact(4).zip(b.chunks_exact(4)) {
            if y[..3] != [31, 46, 61] {
                non_clear += 1
            }
            let diffs = [
                x[0].abs_diff(y[0]),
                x[1].abs_diff(y[1]),
                x[2].abs_diff(y[2]),
            ];
            sum += diffs.iter().map(|&v| v as u64).sum::<u64>();
            if diffs.iter().all(|&v| v <= 8) {
                good8 += 1
            }
            if diffs.iter().all(|&v| v <= 32) {
                good32 += 1
            }
            if diffs == [0, 0, 0] {
                exact += 1
            }
        }
        let n = (WIDTH * HEIGHT) as f64;
        let result = MaterialEvidence {
            scene: view.name,
            candidate_draws: candidates.len(),
            visible_draws: visible,
            indices: g.indices.len(),
            gpu_geometry_bytes: mesh.bytes,
            gpu_index_bytes: mesh.index_bytes,
            gpu_draw_records: mesh.commands(&candidates).len(),
            non_clear_pixels: non_clear,
            mean_abs_rgb: sum as f64 / (n * 3.),
            within_8_pct: good8 as f64 / n * 100.,
            within_32_pct: good32 as f64 / n * 100.,
            exact_pct: exact as f64 / n * 100.,
        };
        write_ppm(&output.join(format!("{}-gles.ppm", view.name)), &a)?;
        write_ppm(&output.join(format!("{}-vulkan.ppm", view.name)), &b)?;
        println!("MATERIAL {result:?}");
        if non_clear < (WIDTH * HEIGHT / 20) as usize {
            return Err(format!(
                "{}: material pass is unexpectedly blank",
                view.name
            ));
        }
        if result.mean_abs_rgb > 1.5 || result.within_8_pct < 95. || result.within_32_pct < 99.5 {
            return Err(format!(
                "{}: parity threshold failed: {result:?}",
                view.name
            ));
        }
        evidence.push(result);
    }
    Ok(evidence)
}
/// Native backend entry point for later integration and ARM64 cross-link.
/// Uses the same actual sources and shader pipelines; not called at app
/// startup, no gameplay settings touched. Returns one isolated world RGB(A)
/// raster only when explicitly requested by a diagnostic caller.
pub fn render_offscreen_material_sample() -> LabResult<Vec<u8>> {
    render_offscreen_material_scene(0)
}
/// Explicit diagnostic selection of one of the same validated material views.
/// No EGL initialization or dependency on any GLES-rendered pixels.
pub fn render_offscreen_material_scene(scene_index: usize) -> LabResult<Vec<u8>> {
    let ctx = Context::new()?;
    let mut vk = gpu::MaterialRenderer::new(&ctx)?;
    let mut world = World::new();
    let prepared = indexed::prepare(crate::scenery::build(&mut world), false);
    let view = *scene_views(&world)
        .get(scene_index)
        .ok_or("invalid material diagnostic scene index")?;
    let city;
    let (geometry, candidates) = if view.family == Family::City {
        city = crate::meridian::engine2_opaque_geometry(view.eye);
        (&city.0, city.1)
    } else {
        (&prepared.geometry, world_candidates(&prepared, view))
    };
    let mesh = vk.mesh(geometry)?;
    println!(
        "Vulkan-only {} material capture: {} geometry bytes, {} index bytes, {} draw records",
        view.name,
        mesh.bytes,
        mesh.index_bytes,
        mesh.commands(&candidates).len()
    );
    let pixels = vk.render(&mesh, &candidates, view)?;
    if pixels.len() != (WIDTH * HEIGHT * 4) as usize
        || pixels
            .chunks_exact(4)
            .filter(|p| p[..3] != [31, 46, 61])
            .count()
            < (WIDTH * HEIGHT / 20) as usize
    {
        return Err("blank native material diagnostic".into());
    }
    Ok(pixels)
}

// Explicit opt-in ARM64 laboratory entry point. It is never called by the
// normal Android NativeActivity or included in the default build. A future
// private native harness can call it while no gameplay renderer is active.
#[cfg(all(target_os = "android", feature = "android-vulkan-material-lab"))]
#[no_mangle]
pub extern "C" fn veyra_material_lab_probe(scene_index: u32) -> i32 {
    match render_offscreen_material_scene(scene_index as usize) {
        Ok(_) => 0,
        Err(e) => {
            eprintln!("VEYRA Vulkan material lab: {e}");
            -1
        }
    }
}
