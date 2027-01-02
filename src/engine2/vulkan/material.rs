//! Real VEYRA map material, static shadow and sky migration. Standalone parity
//! passes (not the complete gameplay renderer): original vertices, authored
//! maps, shader calculations, explicit uniform ABI, device-local assets and
//! GPU draw commands. Sky and shadows share one lighting snapshot; real
//! reflections, postprocessing and moving traffic remain future passes.
use super::{err, Context, LabResult};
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
mod actors;
mod gpu;
#[cfg(any(feature="astc-baker",feature="astc-textures"))]
mod astc;
#[cfg(feature="astc-dedup")]
pub(crate) use astc::decode_astc_rgb;
#[cfg(feature="astc-baker")]
pub use astc::export_sources;
mod water;
mod vegetation;
mod particles;
mod final_render;
mod live;
#[cfg(all(target_os="linux",feature="npc-test"))]
pub use live::verify_pedestrian_runtime;
#[cfg(target_os="linux")]
pub use live::{verify_live_runtime,verify_live_quality_switch,capture_loading_scenes,verify_loading_startup,verify_village_runtime,verify_taiga_runtime,verify_city_residency,verify_garage_doors,verify_mixed_layers,verify_split_quality};
#[cfg(all(target_os="android",feature="android-vulkan-live"))]
pub(crate) use live::AndroidWindow;
pub use actors::render_offscreen_final_scene;
#[cfg(target_os="linux")]
pub use actors::{compare_final_scenes,verify_composited_present};
use final_render::*;
pub use actors::render_offscreen_effect_scene;
#[cfg(target_os="linux")]
pub use actors::{compare_effect_scenes,capture_effect_clips};
use vegetation::*;
pub use actors::render_offscreen_botanical_scene;
#[cfg(target_os = "linux")]
pub use actors::compare_botanical_scenes;
#[cfg(target_os = "linux")]
pub use actors::compare_vehicle_passes;
pub use actors::render_offscreen_vehicle_scene;
use actors::*;
#[cfg(target_os = "linux")]
pub use water::compare_surface_passes;
pub use water::render_offscreen_surface_scene;
use water::*;
#[path = "material_shaders/layout.rs"]
mod layout;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FieldKind {
    Mat4,
    Vec4,
    Int,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    Depth,
    Sky,
    WinterSky,
    SeaSummer,
    SeaWinter,
    Glass,
    Suv,
    CityContact,
    ActorDepth,
    TrafficDepth,
    Grass,
    GrassDepth,
    Particles,
    FinalAo,
    FinalSummer,
    FinalWinter,
    FinalCopy,
    Display,
    Hud,
    DecalSummer,
    DecalWinter,
}
impl Family {
    fn fields(self) -> &'static [Field] {
        match self {
            Self::City | Self::CityContact => layout::CITY_FIELDS,
            Self::Suv => layout::SUV_FIELDS,
            Self::ActorDepth => layout::ACTOR_DEPTH_FIELDS,
            Self::TrafficDepth => layout::TRAFFIC_DEPTH_FIELDS,
            Self::Grass => layout::GRASS_FIELDS,
            Self::GrassDepth => layout::GRASS_DEPTH_FIELDS,
            Self::Particles => layout::PARTICLES_FIELDS,
            Self::FinalAo => layout::FINAL_AO_FIELDS,
            Self::FinalSummer => layout::FINAL_SUMMER_FIELDS,
            Self::FinalWinter => layout::FINAL_WINTER_FIELDS,
            Self::FinalCopy => layout::FINAL_COPY_FIELDS,
            Self::Display => layout::DISPLAY_FIELDS,
            Self::Hud => layout::HUD_FIELDS,
            Self::Depth => layout::DEPTH_FIELDS,
            Self::Sky => layout::SKY_FIELDS,
            Self::WinterSky => layout::WINTER_SKY_FIELDS,
            Self::SeaSummer => layout::SEA_SUMMER_FIELDS,
            Self::SeaWinter => layout::SEA_WINTER_FIELDS,
            Self::Glass => layout::GLASS_FIELDS,
            _ => layout::WORLD_FIELDS,
        }
    }
    fn uniform_size(self) -> usize {
        match self {
            Self::City | Self::CityContact => layout::CITY_BYTES,
            Self::Suv => layout::SUV_BYTES,
            Self::ActorDepth => layout::ACTOR_DEPTH_BYTES,
            Self::TrafficDepth => layout::TRAFFIC_DEPTH_BYTES,
            Self::Grass => layout::GRASS_BYTES,
            Self::GrassDepth => layout::GRASS_DEPTH_BYTES,
            Self::Particles => layout::PARTICLES_BYTES,
            Self::FinalAo => layout::FINAL_AO_BYTES,
            Self::FinalSummer => layout::FINAL_SUMMER_BYTES,
            Self::FinalWinter => layout::FINAL_WINTER_BYTES,
            Self::FinalCopy => layout::FINAL_COPY_BYTES,
            Self::Display => layout::DISPLAY_BYTES,
            Self::Hud => layout::HUD_BYTES,
            Self::Depth => layout::DEPTH_BYTES,
            Self::Sky => layout::SKY_BYTES,
            Self::WinterSky => layout::WINTER_SKY_BYTES,
            Self::SeaSummer => layout::SEA_SUMMER_BYTES,
            Self::SeaWinter => layout::SEA_WINTER_BYTES,
            Self::Glass => layout::GLASS_BYTES,
            _ => layout::WORLD_BYTES,
        }
    }
    fn samplers(self) -> &'static [&'static str] {
        match self {
            Self::City | Self::CityContact => layout::CITY_SAMPLERS,
            Self::Suv => layout::SUV_SAMPLERS,
            Self::ActorDepth => layout::ACTOR_DEPTH_SAMPLERS,
            Self::TrafficDepth => layout::TRAFFIC_DEPTH_SAMPLERS,
            Self::Grass => layout::GRASS_SAMPLERS,
            Self::GrassDepth => layout::GRASS_DEPTH_SAMPLERS,
            Self::Particles => layout::PARTICLES_SAMPLERS,
            Self::FinalAo => layout::FINAL_AO_SAMPLERS,
            Self::FinalSummer => layout::FINAL_SUMMER_SAMPLERS,
            Self::FinalWinter => layout::FINAL_WINTER_SAMPLERS,
            Self::FinalCopy => layout::FINAL_COPY_SAMPLERS,
            Self::Display => layout::DISPLAY_SAMPLERS,
            Self::Hud => layout::HUD_SAMPLERS,
            Self::Depth => layout::DEPTH_SAMPLERS,
            Self::Sky => layout::SKY_SAMPLERS,
            Self::WinterSky => layout::WINTER_SKY_SAMPLERS,
            Self::SeaSummer => layout::SEA_SUMMER_SAMPLERS,
            Self::SeaWinter => layout::SEA_WINTER_SAMPLERS,
            Self::Glass => layout::GLASS_SAMPLERS,
            _ => layout::WORLD_SAMPLERS,
        }
    }
    fn spirv(self) -> (&'static [u8], &'static [u8]) {
        let w = include_bytes!("material_shaders/world.vert.spv.zlib");
        match self {
            Self::Summer | Self::DecalSummer => (
                w,
                include_bytes!("material_shaders/world_summer.frag.spv.zlib"),
            ),
            Self::Winter | Self::DecalWinter => (w, include_bytes!("material_shaders/world.frag.spv.zlib")),
            Self::City | Self::CityContact => (
                include_bytes!("material_shaders/meridian.vert.spv.zlib"),
                include_bytes!("material_shaders/meridian.frag.spv.zlib"),
            ),
            Self::Depth => (
                include_bytes!("material_shaders/depth.vert.spv.zlib"),
                include_bytes!("material_shaders/depth.frag.spv.zlib"),
            ),
            Self::Sky => (
                include_bytes!("material_shaders/sky_triangle.vert.spv.zlib"),
                include_bytes!("material_shaders/sky_summer.frag.spv.zlib"),
            ),
            Self::WinterSky => (
                include_bytes!("material_shaders/winter_sky_triangle.vert.spv.zlib"),
                include_bytes!("material_shaders/sky.frag.spv.zlib"),
            ),
            Self::SeaSummer => (
                include_bytes!("material_shaders/sea_summer_sea.vert.spv.zlib"),
                include_bytes!("material_shaders/sea_summer.frag.spv.zlib"),
            ),
            Self::SeaWinter => (
                include_bytes!("material_shaders/sea_winter_sea.vert.spv.zlib"),
                include_bytes!("material_shaders/sea.frag.spv.zlib"),
            ),
            Self::Glass => (
                include_bytes!("material_shaders/glass_world.vert.spv.zlib"),
                include_bytes!("material_shaders/garage_glass.frag.spv.zlib"),
            ),
            Self::Suv => (
                include_bytes!("material_shaders/suv.vert.spv.zlib"),
                include_bytes!("material_shaders/suv.frag.spv.zlib"),
            ),
            Self::ActorDepth => (
                include_bytes!("material_shaders/actor_depth.vert.spv.zlib"),
                include_bytes!("material_shaders/actor_depth.frag.spv.zlib"),
            ),
            Self::FinalAo => (include_bytes!("material_shaders/final_ao_triangle.vert.spv.zlib"),include_bytes!("material_shaders/winter_ao.frag.spv.zlib")),
            Self::FinalSummer => (include_bytes!("material_shaders/final_summer_triangle.vert.spv.zlib"),include_bytes!("material_shaders/present.frag.spv.zlib")),
            Self::FinalWinter => (include_bytes!("material_shaders/final_winter_triangle.vert.spv.zlib"),include_bytes!("material_shaders/present_winter.frag.spv.zlib")),
            Self::FinalCopy => (include_bytes!("material_shaders/final_copy_triangle.vert.spv.zlib"),include_bytes!("material_shaders/final_copy.frag.spv.zlib")),
            Self::Display => (include_bytes!("material_shaders/display_triangle.vert.spv.zlib"),include_bytes!("material_shaders/display_present.frag.spv.zlib")),
            Self::Hud => (include_bytes!("material_shaders/hud.vert.spv.zlib"),include_bytes!("material_shaders/hud.frag.spv.zlib")),
            Self::Particles => (include_bytes!("material_shaders/effect_particles.vert.spv.zlib"),include_bytes!("material_shaders/effect_particles.frag.spv.zlib")),
            Self::GrassDepth => (include_bytes!("material_shaders/grass_depth_botanical_grass.vert.spv.zlib"),include_bytes!("material_shaders/grass_depth_actor_depth.frag.spv.zlib")),
            Self::Grass => (include_bytes!("material_shaders/botanical_grass.vert.spv.zlib"),include_bytes!("material_shaders/botanical_grass.frag.spv.zlib")),
            Self::TrafficDepth => (
                include_bytes!("material_shaders/traffic_depth_meridian.vert.spv.zlib"),
                include_bytes!("material_shaders/traffic_depth_actor_depth.frag.spv.zlib"),
            ),
        }
    }
    #[cfg(target_os = "linux")]
    fn gles(self) -> (&'static str, &'static str) {
        let w = include_str!("../../../shaders/world.vert");
        match self {
            Self::Summer | Self::DecalSummer => (w, include_str!("../../../shaders/world_summer.frag")),
            Self::Winter | Self::DecalWinter => (w, include_str!("../../../shaders/world.frag")),
            Self::City | Self::CityContact => (
                include_str!("../../../shaders/meridian.vert"),
                include_str!("../../../shaders/meridian.frag"),
            ),
            Self::Depth => (
                include_str!("../../../shaders/depth.vert"),
                include_str!("../../../shaders/depth.frag"),
            ),
            Self::Sky => (
                include_str!("../../../shaders/triangle.vert"),
                include_str!("../../../shaders/sky_summer.frag"),
            ),
            Self::WinterSky => (
                include_str!("../../../shaders/triangle.vert"),
                include_str!("../../../shaders/sky.frag"),
            ),
            Self::SeaSummer => (
                include_str!("../../../shaders/sea.vert"),
                include_str!("../../../shaders/sea_summer.frag"),
            ),
            Self::SeaWinter => (
                include_str!("../../../shaders/sea.vert"),
                include_str!("../../../shaders/sea.frag"),
            ),
            Self::Glass => (
                include_str!("../../../shaders/world.vert"),
                include_str!("../../../shaders/garage_glass.frag"),
            ),
            Self::Suv => (
                include_str!("../../../shaders/suv.vert"),
                include_str!("../../../shaders/suv.frag"),
            ),
            Self::ActorDepth => (
                include_str!("../../../shaders/actor_depth.vert"),
                include_str!("../../../shaders/actor_depth.frag"),
            ),
            Self::FinalAo => (include_str!("../../../shaders/triangle.vert"),include_str!("../../../shaders/winter_ao.frag")),
            Self::FinalSummer => (include_str!("../../../shaders/triangle.vert"),include_str!("../../../shaders/present.frag")),
            Self::FinalWinter => (include_str!("../../../shaders/triangle.vert"),include_str!("../../../shaders/present_winter.frag")),
            Self::FinalCopy => (include_str!("../../../shaders/triangle.vert"),include_str!("../../../shaders/final_copy.frag")),
            Self::Display => (include_str!("../../../shaders/triangle.vert"),include_str!("../../../shaders/display_present.frag")),
            Self::Hud => (include_str!("../../../shaders/hud.vert"),include_str!("../../../shaders/hud.frag")),
            Self::Particles => (include_str!("../../../shaders/effect_particles.vert"),include_str!("../../../shaders/effect_particles.frag")),
            Self::GrassDepth => (include_str!("../../../shaders/botanical_grass.vert"),include_str!("../../../shaders/actor_depth.frag")),
            Self::Grass => (include_str!("../../../shaders/botanical_grass.vert"),include_str!("../../../shaders/botanical_grass.frag")),
            Self::TrafficDepth => (
                include_str!("../../../shaders/meridian.vert"),
                include_str!("../../../shaders/actor_depth.frag"),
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
    fn vec_array(&mut self, name: &str, values: &[Vec4]) {
        let f = self
            .family
            .fields()
            .iter()
            .find(|f| f.name == name)
            .expect("uniform array");
        assert!(values.len() <= f.count);
        let mut data = vec![0; f.count * 16];
        for (i, v) in values.iter().enumerate() {
            for (j, c) in v.to_array().iter().enumerate() {
                data[i * 16 + j * 4..i * 16 + j * 4 + 4].copy_from_slice(&c.to_ne_bytes());
            }
        }
        self.put(name, FieldKind::Vec4, &data);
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
    clock: f32,
    fov: f32,
    aspect: f32,
    live_climate: Option<crate::meridian::sky::Climate>,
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
            clock: 4.,
            fov: 62f32.to_radians(),
            aspect: w as f32 / h as f32,
            live_climate: None,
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
    fn lighting(self) -> Lighting {
        let mut climate = crate::meridian::sky::Climate::default();
        climate.preset(self.climate as usize);
        if let Some(live) = self.live_climate { climate = live; }
        let cold = crate::winter::climate(self.eye.xz());
        let urban = ((-self.eye.z - 325.) / 365.).clamp(0., 1.);
        let urban = urban * urban * (3. - 2. * urban);
        let sun = Vec3::new(0.367, 0.125, -0.922)
            .normalize()
            .lerp(Vec3::new(-0.54, 0.64, -0.55).normalize(), cold)
            .normalize()
            .lerp(climate.sun(), urban)
            .normalize();
        let city_light = Vec4::new(1., 0.20, 0., 0.).lerp(climate.light(), urban);
        Lighting {
            sun,
            city_light,
            urban,
            winter: Vec4::new(cold, 0.1 * cold, 0., 0.),
            light: Mat4::orthographic_rh_gl(-63., 63., -63., 63., 0.5, 282.)
                * Mat4::look_at_rh(self.eye + sun * 139., self.eye, Vec3::Y),
            film: if self.family == Family::City {
                climate.film
            } else {
                self.wet as u8 as f32
            },
        }
    }
    fn params(&self, lighting: Lighting) -> Params {
        let mut p = Params::new(self.family);
        p.mat("vp", self.vp);
        p.mat("light", lighting.light);
        p.mat("mirroredVP", self.vp);
        p.vec("eye", self.eye.extend(self.clock));
        p.vec("sun", lighting.sun.extend(2.));
        p.vec("car", Vec4::new(-9999., -9999., 0., 1.));
        if self.family == Family::City {
            p.vec("weather", lighting.city_light);
            p.vec("dyn", Vec4::new(0., lighting.film, 0., 0.));
            p.vec("carPaint", Vec4::ONE);
        } else {
            p.mat("model", Mat4::IDENTITY);
            p.int("terrainQuality", 2);
            p.vec("dynamics", Vec4::new(0., lighting.film, 0., 0.));
            p.vec("urbanLight", lighting.urban_sky());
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
                p.vec("winterWeather", lighting.winter)
            }
        }
        p
    }
}
// All islands use a coherent light/atmosphere snapshot. The original
// world and city shader equations remain intact; no per-island shadow hacks.
#[derive(Clone, Copy)]
struct Lighting {
    sun: Vec3,
    city_light: Vec4,
    urban: f32,
    winter: Vec4,
    light: Mat4,
    film: f32,
}
impl Lighting {
    fn urban_sky(self) -> Vec4 {
        Vec4::new(
            self.urban,
            self.city_light.x,
            self.city_light.y,
            self.city_light.z,
        )
    }
    fn depth_params(self) -> Params {
        let mut p = Params::new(Family::Depth);
        p.mat("light", self.light);
        p
    }
    fn sky_params(self, view: View) -> Params {
        let mut p = Params::new(if view.family == Family::Winter {
            Family::WinterSky
        } else {
            Family::Sky
        });
        p.mat("inv_vp", view.vp.inverse());
        p.vec("eye", view.eye.extend(view.clock));
        p.vec("sun", self.sun.extend(2.));
        p.vec("dynamics", Vec4::new(0., self.film, 0., 0.));
        if p.family == Family::WinterSky {
            p.vec("winterWeather", self.winter)
        } else {
            p.vec("urbanSky", self.urban_sky())
        }
        p
    }
}
const SHADOW_SIZE: u32 = 1536;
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
        city("meridian-morning").climate(1),
        city("meridian-sunset").climate(3),
        city("meridian-overcast").climate(6),
    ]
}
fn world_candidates(prepared: &indexed::PreparedWorld, view: View, depth: bool) -> Vec<Candidate> {
    world_pass_candidates(prepared, view, depth, 0, Vec4::ZERO)
}
fn world_pass_candidates(
    prepared: &indexed::PreparedWorld,
    view: View,
    depth: bool,
    pass: u32,
    clip: Vec4,
) -> Vec<Candidate> {
    let aspect = view.aspect;
    let (s, c) = ((view.fov * 0.5).tan() * (1. + aspect * aspect).sqrt())
        .atan()
        .sin_cos();
    let mut out = Vec::new();
    let frustum = crate::visibility::Frustum::from_matrix(view.vp);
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
        if pass == 3 && parent.range < 1000. && (dist > parent.radius + 132. || parent.range < 160.)
        {
            continue;
        }
        if pass == 2 && parent.range < 1000. && (dist > parent.radius + 316. || parent.range < 160.)
        {
            continue;
        }
        if pass == 2
            && parent.range < 1000.
            && parent.center.x < 151.
            && parent.center.z.abs() < 277.
        {
            continue;
        }
        if pass == 1 && (parent.range < 100. || parent.range > 1000. || dist > parent.radius + 105.)
        {
            continue;
        }
        let dot = view.dir.dot(delta);
        let lateral = (delta.length_squared() - dot * dot).max(0.).sqrt();
        if if depth {
            parent.range < 100. || parent.range > 1000. || dist > parent.radius + 118.
        } else {
            dist > parent.range + parent.radius
                || dot < -parent.radius
                || lateral * c - dot * s > parent.radius
        } {
            continue;
        }
        let clipped = |b: crate::visibility::Bounds, wet: bool| match pass {
            1 => !wet || b.projection(clip).1 < 0.003,
            2 => b.hi.y < 0.,
            3 => b.projection(clip).1 < 0.012,
            _ => false,
        };
        for chunk in &tile.chunks {
            if clipped(chunk.bounds,chunk.reflects_wet) { continue; }
            // For the color pass, reuse existing source microchunk bounds
            // when the parent crosses a clip/frustum boundary. Shadow
            // geometry instead uses the light's own frustum in compact draws.
            if !depth && chunk.sub_count > 0 {
                let Some(mask) = frustum.mask(chunk.bounds,63) else { continue; };
                let boundary = match pass {
                    1 => true,
                    2 => chunk.bounds.lo.y < 0.,
                    3 => chunk.bounds.projection(clip).0 < 0.012,
                    _ => false,
                };
                if mask!=0 || boundary {
                    for run in &prepared.micro_chunks[chunk.sub_first..chunk.sub_first+chunk.sub_count] {
                        if frustum.mask(run.bounds,mask).is_some() && !clipped(run.bounds,run.reflects_wet) {
                            out.push(Candidate::new(run.bounds.lo,run.bounds.hi,u32::from(run.count),run.first));
                        }
                    }
                    continue;
                }
            }
            out.push(Candidate::new(chunk.bounds.lo,chunk.bounds.hi,chunk.count as u32,chunk.first as u32));
        }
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
    fn one_light_snapshot_controls_depth_sky_and_material() {
        for (f, eye) in [
            (Family::Summer, Vec3::new(239., 3., 109.)),
            (Family::Winter, Vec3::new(3000., 3., 0.)),
            (Family::City, Vec3::new(100., 9., -2190.)),
        ] {
            for climate in 0..7 {
                let v = View::new(f, "test", eye, eye + Vec3::X, WIDTH, HEIGHT).climate(climate);
                let light = v.lighting();
                let map = v.params(light);
                let depth = light.depth_params();
                let sky = light.sky_params(v);
                let bytes = |p: &Params, name: &str, size: usize| {
                    let start = p
                        .family
                        .fields()
                        .iter()
                        .find(|f| f.name == name)
                        .unwrap()
                        .offset;
                    p.bytes[start..start + size].to_vec()
                };
                assert_eq!(bytes(&map, "light", 64), bytes(&depth, "light", 64));
                assert_eq!(bytes(&map, "sun", 16), bytes(&sky, "sun", 16));
                assert!(light.light.is_finite() && (light.sun.length() - 1.).abs() < 1e-5);
            }
        }
    }
    #[test]
    fn lighting_transitions_do_not_jump_at_region_boundaries() {
        for (a, b) in [
            (Vec3::new(100., 3., -325.01), Vec3::new(100., 3., -324.99)),
            (Vec3::new(100., 3., -690.01), Vec3::new(100., 3., -689.99)),
            (Vec3::new(2450.01, 3., 0.), Vec3::new(2449.99, 3., 0.)),
            (Vec3::new(2980.01, 3., 0.), Vec3::new(2979.99, 3., 0.)),
        ] {
            let l = |eye| {
                View::new(Family::Summer, "test", eye, eye + Vec3::X, WIDTH, HEIGHT).lighting()
            };
            assert!(l(a).sun.distance(l(b).sun) < 0.001);
            assert!(l(a).urban_sky().distance(l(b).urban_sky()) < 0.001);
            assert!(l(a).winter.distance(l(b).winter) < 0.001);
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
    pub shadow_candidates: usize,
    pub shadow_visible: usize,
    pub shadow_outside_camera: usize,
    pub shadow_changed_pixels: usize,
    pub sky_changed_pixels: usize,
    pub exact_cache_match: bool,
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
/// Render original opaque world/city materials, static shadows and sky
/// through Vulkan with independent GLES reference against identical inputs.
/// Output frames are isolated pass evidence, not full gameplay captures.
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
            (&prepared.geometry, world_candidates(&prepared, view, false))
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
        let shadows = if view.family == Family::City {
            candidates.clone()
        } else {
            world_candidates(&prepared, view, true)
        };
        let a = gl.render(gl_mesh, &candidates, &shadows, view)?;
        let b = vk.render(mesh, &candidates, &shadows, view)?;
        // The preceding capture ended with an empty caster set (or this
        // is the first capture). A non-empty map must always be regenerated.
        if vk.last_shadow_cache_hit() {
            return Err(format!("{}: stale map reused", view.name));
        }
        let no_sky = vk.render_options(mesh, &candidates, &shadows, view, false)?;
        let repeated = vk.render(mesh, &candidates, &shadows, view)?;
        if repeated != b || !vk.last_shadow_cache_hit() {
            return Err(format!(
                "{}: exact static shadow-cache parity failed",
                view.name
            ));
        }
        let unshadowed = vk.render(mesh, &candidates, &[], view)?;
        if vk.last_shadow_cache_hit() {
            return Err(format!(
                "{}: caster removal failed to invalidate map",
                view.name
            ));
        }
        let shadow_pixels = b
            .chunks_exact(4)
            .zip(unshadowed.chunks_exact(4))
            .filter(|(x, y)| x[..3] != y[..3])
            .count();
        let sky_pixels = b
            .chunks_exact(4)
            .zip(no_sky.chunks_exact(4))
            .filter(|(x, y)| x[..3] != y[..3])
            .count();
        let planes = PlaneSet::from_matrix(view.vp, ClipDepth::GlMinusOneToOne);
        let light_planes = PlaneSet::from_matrix(view.lighting().light, ClipDepth::GlMinusOneToOne);
        let shadow_visible = shadows.iter().filter(|c| light_planes.visible(c)).count();
        let shadow_outside_camera = shadows
            .iter()
            .filter(|c| light_planes.visible(c) && !planes.visible(c))
            .count();
        if shadow_visible == 0
            || shadow_outside_camera == 0
            || (view.name != "meridian-night" && shadow_pixels < 100)
        {
            return Err(format!(
                "{}: depth map did not affect real geometry",
                view.name
            ));
        }
        let opaque_pixels = no_sky
            .chunks_exact(4)
            .filter(|p| p[..3] != [31, 46, 61])
            .count();
        if sky_pixels < 100 || opaque_pixels < (WIDTH * HEIGHT / 20) as usize {
            return Err(format!(
                "{}: sky or actual opaque geometry missing",
                view.name
            ));
        }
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
            shadow_candidates: shadows.len(),
            shadow_visible,
            shadow_outside_camera,
            shadow_changed_pixels: shadow_pixels,
            sky_changed_pixels: sky_pixels,
            exact_cache_match: true,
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
/// startup, no gameplay settings touched. Returns an isolated RGB(A)
/// material, static shadow and sky raster only for a diagnostic caller.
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
        (&prepared.geometry, world_candidates(&prepared, view, false))
    };
    let mesh = vk.mesh(geometry)?;
    println!(
        "Vulkan-only {} material capture: {} geometry bytes, {} index bytes, {} draw records",
        view.name,
        mesh.bytes,
        mesh.index_bytes,
        mesh.commands(&candidates).len()
    );
    let shadows = if view.family == Family::City {
        candidates.clone()
    } else {
        world_candidates(&prepared, view, true)
    };
    vk.set_quarry_detail(&world,view.eye)?;
    let pixels = vk.render(&mesh, &candidates, &shadows, view)?;
    #[cfg(feature="software-meshlets")] println!("MESHLET_RASTER {} {:?}",view.name,vk.draw_summary);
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
#[cfg(all(target_os="linux",feature="meridian-transit"))]
pub use live::verify_transit_runtime;

/// Real source geometry from every island and multiple city views. Measures
/// output work without mistaking software Vulkan time for a phone benchmark.
/// Compute readback is diagnostic only, never used in the gameplay frame.
#[cfg(all(feature="software-meshlets",target_os="linux"))]
pub fn verify_software_meshlets()->LabResult<()>{
    use crate::engine2::{culling::{compact_commands,PlaneSet,ClipDepth},meshlets::{self,MeshletIndex,Stats}};
    use std::time::Instant;
    let ctx=Context::new()?;
    let mut world=World::new();let mut raw=crate::scenery::build(&mut world);
    vegetation::shape_canopies(&mut raw);
    let prepared=indexed::prepare(raw,true);
    let start=Instant::now();let global=MeshletIndex::from_geometry(&prepared.geometry);
    assert!(!global.is_empty(),"world meshlet memory budget exceeded");
    println!("WORLD_MESHLETS count={} bytes={} build_ms={:.3}",global.count(),global.bytes(),start.elapsed().as_secs_f64()*1000.);
    let all=global.diagnostics();
    let sample=all.iter().step_by((all.len()/8192).max(1)).take(8192).copied().collect::<Vec<_>>();
    let mut compute=super::ComputeCuller::new(&ctx,sample.len())?;
    let mut total_before=0u64;let mut total_after=0u64;
    for (i,view) in scene_views(&world).into_iter().enumerate(){
        let city;let city_index;
        let (idx,ranges)=if view.family==Family::City{
            city=crate::meridian::engine2_opaque_geometry_botanical(view.eye,true);
            city_index=MeshletIndex::from_geometry(&city.0);
            (&city_index,city.1.clone())
        }else{(&global,world_candidates(&prepared,view,false))};
        let planes=PlaneSet::from_matrix(view.vp,ClipDepth::GlMinusOneToOne);
        let mut stats=Stats::default();let mut scratch=Vec::with_capacity(8);
        let mut selected=Vec::new();
        let baseline=compact_commands(&planes,&ranges);
        for &c in &ranges{meshlets::select(idx,&planes,c,&mut scratch,&mut stats,true);selected.extend_from_slice(&scratch);}
        let result=compact_commands(&planes,&selected);
        let triangles=|ds:&[DrawCommand]|ds.iter().map(|r|u64::from(r.index_count)/3).sum::<u64>();
        let (before,after)=(triangles(&baseline),triangles(&result));
        let mut live_stats=Stats::default();let live=baseline.iter().filter_map(|d|meshlets::trim_draw(idx,&planes,*d,&mut live_stats)).collect::<Vec<_>>();
        let live_after=triangles(&live);assert!(live.len()<=baseline.len()&&live_after<=before);
        assert_eq!(before-live_after,live_stats.removed_triangles);
        assert!(after<=before);
        assert_eq!(before-after,stats.removed_triangles);
        let mut cpu_old=Vec::new();let mut cpu_new=Vec::new();let mut cpu_live=Vec::new();
        for _ in 0..12{
            let start=Instant::now();std::hint::black_box(compact_commands(&planes,&ranges));cpu_old.push(start.elapsed().as_micros());
            let start=Instant::now();selected.clear();let mut s=Stats::default();
            for &c in &ranges{meshlets::select(idx,&planes,c,&mut scratch,&mut s,true);selected.extend_from_slice(&scratch);}
            std::hint::black_box(compact_commands(&planes,&selected));cpu_new.push(start.elapsed().as_micros());
            let start=Instant::now();let mut live=compact_commands(&planes,&ranges);let mut stats=Stats::default();
            live.retain_mut(|d|match meshlets::trim_draw(idx,&planes,*d,&mut stats){Some(x)=>{*d=x;true},None=>false});
            std::hint::black_box(live);cpu_live.push(start.elapsed().as_micros());
        }
        cpu_old.sort_unstable();cpu_new.sort_unstable();cpu_live.sort_unstable();
        total_before+=before;total_after+=live_after;
        println!("MESHLET_SCENE {} before_tris={} after_tris={} old_draws={} new_draws={} old_cpu_us={} new_cpu_us={} clusters={} bytes={} stats={:?} live_tris={} live_draws={} live_cpu_us={} live_stats={:?}",view.name,before,after,baseline.len(),result.len(),cpu_old[6],cpu_new[6],idx.count(),idx.bytes(),stats,live_after,live.len(),cpu_live[6],live_stats);
        if matches!(i,0|2|6|7|8|11){
            let begin=Instant::now();let cpu=planes.commands(&sample);let cpu_us=begin.elapsed().as_micros();
            let begin=Instant::now();let gpu=compute.dispatch(&planes,&sample)?;let gpu_wall=begin.elapsed().as_micros();
            assert_eq!(cpu,gpu,"CPU/compute cluster identity mismatch {}",view.name);
            println!("MESHLET_COMPUTE {} count={} cpu_us={} gpu_kernel_ns={:?} gpu_sync_wall_us={} same=true",view.name,sample.len(),cpu_us,compute.last_compute_ns(),gpu_wall);
        }
    }
    println!("MESHLET_TOTAL before_tris={total_before} after_tris={total_after}");
    Ok(())
}

#[cfg(all(feature="software-hiz",target_os="linux"))]
pub fn verify_hiz_indirect()->LabResult<()>{gpu::verify_hiz_indirect(&Context::new()?)}
