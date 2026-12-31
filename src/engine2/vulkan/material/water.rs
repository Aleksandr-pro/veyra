//! Shared immutable frame planning for the real planar reflection and surface
//! passes. All cameras retain the same source lighting snapshot.
use super::*;
use crate::indexed::{Chunk, PreparedWorld};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ReflectionKind {
    Road,
    Sea,
    Window,
}
impl ReflectionKind {
    pub(super) const ALL: [Self; 3] = [Self::Road, Self::Sea, Self::Window];
    pub(super) fn index(self) -> usize {
        match self {
            Self::Road => 0,
            Self::Sea => 1,
            Self::Window => 2,
        }
    }
    pub(super) fn pass(self) -> u32 {
        match self {
            Self::Road => 1,
            Self::Sea => 2,
            Self::Window => 3,
        }
    }
    pub(super) fn dimensions(self) -> (u32, u32) {
        match self {
            Self::Road => (WIDTH / 2, HEIGHT / 2),
            Self::Sea | Self::Window => (WIDTH / 3, HEIGHT / 3),
        }
    }
}
#[derive(Clone)]
pub(super) struct ReflectionJob {
    pub kind: ReflectionKind,
    pub view: View,
    pub clip: Vec4,
    pub candidates: Vec<Candidate>,
}
#[derive(Clone)]
pub(super) struct FramePlan {
    pub view: View,
    pub light: Lighting,
    pub road_plane: Vec4,
    pub car: Vec4,
    pub jobs: Vec<ReflectionJob>,
    pub water: Vec<Candidate>,
    pub glass: bool,
    pub glass_side: Option<usize>,
}
pub(super) struct SurfaceGeometry {
    pub water: Geometry,
    pub chunks: Vec<Chunk>,
    pub summer_count: usize,
    pub panes: [Geometry; 2],
}
impl SurfaceGeometry {
    pub fn new() -> Self {
        let (water, chunks, summer_count) = crate::sea::engine2_geometry();
        let panes = [0, 1].map(|side| {
            let mesh = crate::garage::glass(side);
            let mut geo = Geometry::default();
            geo.append(&mesh.0, 96., 1, 0.);
            geo
        });
        Self {
            water,
            chunks,
            summer_count,
            panes,
        }
    }
}
/// General reflection across n*x+d=0, n normalized. Never alter the original
/// projection, winding, sky ray convention or shared sun matrix.
pub(super) fn reflect_matrix(plane: Vec4) -> Mat4 {
    let n = plane.truncate().extend(0.);
    let col = |v: Vec4| v - n * (2. * plane.dot(v));
    Mat4::from_cols(col(Vec4::X), col(Vec4::Y), col(Vec4::Z), col(Vec4::W))
}
fn reflected_view(view: View, plane: Vec4) -> View {
    let m = reflect_matrix(plane);
    View {
        eye: m.transform_point3(view.eye),
        dir: m.transform_vector3(view.dir),
        vp: view.vp * m,
        ..view
    }
}
impl FramePlan {
    pub fn new(
        world: &World,
        prepared: &PreparedWorld,
        surfaces: &SurfaceGeometry,
        view: View,
        city: &[Candidate],
        city_distances: &[f32],
    ) -> Self {
        Self::for_car(world, prepared, surfaces, view, city, city_distances, None)
    }
    pub fn for_car(
        world: &World,
        prepared: &PreparedWorld,
        surfaces: &SurfaceGeometry,
        view: View,
        city: &[Candidate],
        city_distances: &[f32],
        actual: Option<&crate::physics::Car>,
    ) -> Self {
        let light = view.lighting();
        let eye = view.eye.xz();
        let f = view.dir.xz().normalize_or_zero();
        let f = if f.length_squared() < 0.5 { Vec2::Y } else { f };
        let car_pos = if view.family == Family::City {
            eye + f * 5.
        } else {
            world.nearest(eye + f * 5.).pos
        };
        let (car_pos, f, slope) = if let Some(car) = actual {
            (
                car.pos,
                crate::road::forward(car.yaw),
                crate::suspension::Suspension::plane(car.ride.ground),
            )
        } else {
            let r = crate::road::right(f);
            let ground = crate::physics::AXLES.map(|(x, y)| world.ground(car_pos + r * x + f * y));
            (car_pos, f, crate::suspension::Suspension::plane(ground))
        };
        let r = crate::road::right(f);
        let n = crate::road::lift(-f * slope.y - r * slope.z, 1.).normalize();
        let plane = n.extend(-n.dot(crate::road::lift(car_pos, slope.x + 0.022)));
        let water = surfaces
            .chunks
            .iter()
            .enumerate()
            .filter(|(i, _)| view.eye.x >= 1690. || *i < surfaces.summer_count)
            .map(|(_, c)| Candidate::new(c.bounds.lo, c.bounds.hi, c.count as u32, c.first as u32))
            .collect::<Vec<_>>();
        let cold = light.winter.x;
        let storm = if view.wet {
            0.85 + 0.15 * (view.clock * 0.18).sin()
        } else {
            0.10 + 0.07 * (view.clock * 0.12).sin()
        };
        let range = 410. * (1. - cold * (0.18 + 0.50 * storm));
        let frustum = crate::visibility::Frustum::from_matrix(view.vp);
        let water_near = surfaces.chunks.iter().enumerate().any(|(i, c)| {
            (view.eye.x >= 1690. || i < surfaces.summer_count)
                && c.bounds.distance_squared(view.eye) < range * range
                && frustum.classify(c.bounds) != crate::visibility::Visibility::Outside
        });
        let sea = (view.eye.x > 118. || view.eye.z.abs() > 252.)
            && view.eye.y > 0.3
            && !(view.eye.x > 470. && crate::road::island_radius(eye) < 0.64 && view.eye.y < 22.)
            && !(view.eye.x > 1080.
                && crate::taiga::radius(eye) < 0.68
                && eye.distance(crate::taiga::LAKE) > 110.)
            && !(cold > 0.99
                && crate::winter::radius(eye) < 0.54
                && view.eye.y - world.ground(eye) < 7.)
            && !(crate::meridian::island(eye)
                && (eye.x - 100.).abs() < 838.
                && (eye.y + 2304.).abs() < 724.)
            && water_near;
        let wet =
            (light.film > 0.08 || light.urban * (1. - light.city_light.x) > 0.36) && cold < 0.25;
        let reflective_road = prepared.tiles.iter().any(|t| {
            t.bounds.distance_squared(view.eye) < 50. * 50.
                && frustum.classify(t.bounds) != crate::visibility::Visibility::Outside
                && t.chunks.iter().any(|c| {
                    c.uses_wet
                        && c.bounds.distance_squared(view.eye) < 50. * 50.
                        && frustum.classify(c.bounds) != crate::visibility::Visibility::Outside
                })
        });
        let road = wet
            && !crate::garage::inside(car_pos)
            && (reflective_road || light.urban > 0.01 && light.film > 0.08);
        let center = crate::road::lift(crate::garage::CENTER, crate::garage::floor() + 2.7);
        let look = (center - view.eye).normalize_or_zero();
        let glass = view.family != Family::City
            && view.eye.distance(center) < 160.
            && (crate::garage::inside(eye) || view.dir.dot(look) >= -0.40);
        let side = if glass && view.eye.distance(center) < 55. && view.dir.dot(look) > 0.25 {
            if view.eye.z < crate::garage::WINDOW_PLANE[0] - 0.24 {
                Some(0)
            } else if view.eye.z > crate::garage::WINDOW_PLANE[1] + 0.24 {
                Some(1)
            } else {
                None
            }
        } else {
            None
        };
        let mut jobs = Vec::new();
        let mut add = |kind: ReflectionKind, clip: Vec4| {
            let camera = reflected_view(view, clip);
            let candidates = if view.family == Family::City {
                assert_eq!(city.len(), city_distances.len());
                let max = match kind {
                    ReflectionKind::Road => 395.,
                    ReflectionKind::Sea => 720.,
                    ReflectionKind::Window => f32::MAX,
                };
                city.iter()
                    .zip(city_distances)
                    .filter(|(_, d)| **d <= max)
                    .map(|(c, _)| *c)
                    .collect()
            } else {
                world_pass_candidates(prepared, camera, false, kind.pass(), clip)
            };
            jobs.push(ReflectionJob {
                kind,
                view: camera,
                clip,
                candidates,
            });
        };
        if road {
            add(ReflectionKind::Road, plane);
        }
        if sea {
            add(ReflectionKind::Sea, Vec4::Y);
        }
        if let Some(side) = side {
            let sign = if side == 0 { -1. } else { 1. };
            add(
                ReflectionKind::Window,
                Vec4::new(0., 0., sign, -sign * crate::garage::WINDOW_PLANE[side]),
            );
        }
        Self {
            view,
            light,
            road_plane: plane,
            car: Vec4::new(car_pos.x, car_pos.y, f.x, f.y),
            jobs,
            water,
            glass,
            glass_side: side,
        }
    }
    pub fn job(&self, kind: ReflectionKind) -> Option<&ReflectionJob> {
        self.jobs.iter().find(|j| j.kind == kind)
    }
    pub fn material_params(&self, job: Option<&ReflectionJob>, enabled: bool) -> Params {
        let view = job.map_or(self.view, |j| j.view);
        let pass = job.map_or(0, |j| j.kind.pass());
        let mut p = view.params(self.light);
        let road = self.job(ReflectionKind::Road);
        p.mat("mirroredVP", road.map_or(self.view.vp, |j| j.view.vp));
        p.vec("clipPlane", self.road_plane);
        p.vec("car", self.car);
        let local = enabled && road.is_some() && pass == 0;
        if view.family == Family::City {
            p.vec(
                "dyn",
                Vec4::new(0., self.light.film, local as u8 as f32, pass as f32),
            );
        } else {
            let wet = (self.light.film > 0.08
                || self.light.urban * (1. - self.light.city_light.x) > 0.36)
                && self.light.winter.x < 0.25;
            p.vec(
                "dynamics",
                Vec4::new(0., wet as u8 as f32, local as u8 as f32, pass as f32),
            );
            p.vec(
                "windowClip",
                job.filter(|j| j.kind == ReflectionKind::Window)
                    .map_or(Vec4::ZERO, |j| j.clip),
            );
        }
        p
    }
    pub fn sky_params(&self, view: View) -> Params {
        let mut p = self.light.sky_params(view);
        let wet = (self.light.film > 0.08
            || self.light.urban * (1. - self.light.city_light.x) > 0.36)
            && self.light.winter.x < 0.25;
        p.vec("dynamics", Vec4::new(0., wet as u8 as f32, 0., 0.));
        p
    }
    pub fn water_params(&self, reflection: bool) -> Params {
        let view = self.view;
        let mut p = Params::new(if view.eye.x < 1690. {
            Family::SeaSummer
        } else {
            Family::SeaWinter
        });
        p.mat("vp", view.vp);
        p.vec("eye", view.eye.extend(view.clock));
        p.vec("sun", self.light.sun.extend(2.));
        let cold = self.light.winter.x;
        let storm = if view.wet {
            0.85 + 0.15 * (view.clock * 0.18).sin()
        } else {
            0.10 + 0.07 * (view.clock * 0.12).sin()
        };
        let evening = (self.light.urban * (1. - self.light.city_light.x))
            .max(self.light.film * self.light.urban * 0.62);
        p.vec(
            "params",
            Vec4::new(
                evening.max((view.wet && view.eye.z > -350. && cold < 0.25) as u8 as f32),
                (reflection && self.job(ReflectionKind::Sea).is_some()) as u8 as f32,
                1. / (crate::road::STEP * crate::road::GRID_X as f32),
                1. / (crate::road::STEP * crate::road::GRID_Z as f32),
            ),
        );
        let off = crate::road::HALF + crate::road::STEP * 0.5;
        p.vec("bedOffset", Vec4::new(off, off, 0., 0.));
        if p.family == Family::SeaWinter {
            p.vec(
                "winterBedInfo",
                Vec4::new(
                    -crate::winter::ORIGIN.x + 1.5,
                    -crate::winter::ORIGIN.y + 1.5,
                    1. / (3. * crate::winter::NX as f32),
                    1. / (3. * crate::winter::NZ as f32),
                ),
            );
            p.vec(
                "winterWeather",
                Vec4::new(cold, storm, 410. * (1. - cold * (0.18 + 0.50 * storm)), 0.),
            );
        }
        p
    }
    pub fn glass_params(&self, side: usize, enabled: bool) -> Params {
        let mut p = Params::new(Family::Glass);
        p.mat("vp", self.view.vp);
        p.mat("model", Mat4::IDENTITY);
        p.mat(
            "glassVP",
            self.job(ReflectionKind::Window)
                .map_or(self.view.vp, |j| j.view.vp),
        );
        p.vec("eye", self.view.eye.extend(self.view.clock));
        p.vec("sun", self.light.sun.extend(2.));
        let wet = self.light.film > 0.08;
        p.vec(
            "glassInfo",
            Vec4::new(
                crate::garage::WINDOW_PLANE[side],
                if side == 0 { -1. } else { 1. },
                (enabled
                    && self.glass_side == Some(side)
                    && self.job(ReflectionKind::Window).is_some()) as u8 as f32,
                wet as u8 as f32,
            ),
        );
        p.vec("garageRoom", Vec4::new(crate::garage::floor(), 0., 0., 0.));
        p
    }
    pub fn pane_order(&self) -> [usize; 2] {
        if self.view.eye.z >= crate::garage::CENTER.y {
            [0, 1]
        } else {
            [1, 0]
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn glass_falls_back_when_local_reflection_is_not_scheduled() {
        let view = View::new(
            Family::Summer,
            "test",
            Vec3::new(540., 10., 190.),
            Vec3::new(540., 10., 205.),
            WIDTH,
            HEIGHT,
        );
        let p = FramePlan {
            view,
            light: view.lighting(),
            road_plane: Vec4::Y,
            car: Vec4::ZERO,
            jobs: vec![],
            water: vec![],
            glass: true,
            glass_side: Some(0),
        };
        let bytes = p.glass_params(0, true).bytes;
        // glassInfo.z is the local-reflection flag: do not sample the fallback
        // as though it were a rendered reflection when the job is omitted.
        assert_eq!(&bytes[168..172], &0f32.to_ne_bytes());
    }
    #[test]
    fn planar_reflection_is_involutive_and_preserves_plane() {
        for p in [
            Vec4::Y,
            Vec4::new(0., 0., 1., -3.),
            Vec3::new(0.3, 1., -0.2).normalize().extend(2.),
        ] {
            let m = reflect_matrix(p);
            let x = Vec3::new(4., 7., -2.);
            let y = m.transform_point3(x);
            assert!((p.dot(x.extend(1.)) + p.dot(y.extend(1.))).abs() < 1e-4);
            assert!(m.transform_point3(y).distance(x) < 1e-4);
            assert!((m.determinant() + 1.).abs() < 1e-5);
        }
    }
}

pub(super) fn surface_views(world: &World) -> Vec<View> {
    let mut v = scene_views(world);
    let garage = crate::garage::floor();
    let z = crate::garage::WINDOW_PLANE[0];
    v.extend([
        View::new(
            Family::Summer,
            "coast-bay",
            Vec3::new(315., 12., 245.),
            Vec3::new(450., 1., 185.),
            WIDTH,
            HEIGHT,
        ),
        View::new(
            Family::Summer,
            "bridge-bay",
            Vec3::new(445., 13., 175.),
            Vec3::new(340., 1., 260.),
            WIDTH,
            HEIGHT,
        ),
        View::new(
            Family::Winter,
            "nordvik-coast",
            Vec3::new(4110., 18., 980.),
            Vec3::new(3800., 18., 980.),
            WIDTH,
            HEIGHT,
        ),
        View::new(
            Family::City,
            "port-bay",
            Vec3::new(1250., 15., -2304.),
            Vec3::new(750., 2., -2304.),
            WIDTH,
            HEIGHT,
        ),
        View::new(
            Family::City,
            "port-bay-sunset",
            Vec3::new(1250., 15., -2304.),
            Vec3::new(750., 2., -2304.),
            WIDTH,
            HEIGHT,
        )
        .climate(3),
        View::new(
            Family::Summer,
            "garage-exterior",
            Vec3::new(crate::garage::CENTER.x, garage + 2.3, z - 8.),
            Vec3::new(crate::garage::CENTER.x + 2., garage + 2.3, z + 4.),
            WIDTH,
            HEIGHT,
        ),
        View::new(
            Family::Summer,
            "garage-exterior-wet",
            Vec3::new(crate::garage::CENTER.x, garage + 2.3, z - 8.),
            Vec3::new(crate::garage::CENTER.x + 2., garage + 2.3, z + 4.),
            WIDTH,
            HEIGHT,
        )
        .wet(),
        View {
            name: "coast-bay-wave-later",
            clock: 5.7,
            ..View::new(
                Family::Summer,
                "coast-bay",
                Vec3::new(315., 12., 245.),
                Vec3::new(450., 1., 185.),
                WIDTH,
                HEIGHT,
            )
        },
    ]);
    debug_assert!(v
        .iter()
        .find(|x| x.name == "nordvik-coast")
        .is_some_and(|x| x.eye.y > world.ground(x.eye.xz()) + 1.));
    v
}
#[cfg(target_os = "linux")]
#[derive(Debug)]
pub struct SurfaceEvidence {
    pub scene: &'static str,
    pub main_candidates: usize,
    pub water_candidates: usize,
    pub water_visible: usize,
    pub road_reflection: usize,
    pub sea_reflection: usize,
    pub window_reflection: usize,
    pub surface_changed_pixels: usize,
    pub reflection_changed_pixels: usize,
    pub road_changed_pixels: usize,
    pub sea_changed_pixels: usize,
    pub window_changed_pixels: usize,
    pub mean_abs_rgb: f64,
    pub within_8_pct: f64,
    pub within_32_pct: f64,
    pub exact_pct: f64,
}
#[cfg(target_os = "linux")]
pub fn compare_surface_passes(
    output: &std::path::Path,
    only: Option<&str>,
) -> LabResult<Vec<SurfaceEvidence>> {
    std::fs::create_dir_all(output).map_err(err)?;
    let ctx = Context::new()?;
    let mut world = World::new();
    let prepared = indexed::prepare(crate::scenery::build(&mut world), false);
    let geometry = SurfaceGeometry::new();
    println!(
        "Actual sea geometry: {} vertices, {} indices; {} chunks, {} summer chunks",
        geometry.water.vertices.len(),
        geometry.water.indices.len(),
        geometry.chunks.len(),
        geometry.summer_count
    );
    let mut vk = gpu::MaterialRenderer::new(&ctx)?;
    vk.enable_surfaces(&world, &geometry)?;
    let mut gl = gles::Reference::new()?;
    gl.enable_surfaces(&world, &geometry)?;
    let vk_world = vk.mesh(&prepared.geometry)?;
    let gl_world = gles::Mesh::new(&prepared.geometry);
    let mut results = vec![];
    for view in surface_views(&world) {
        if only.is_some_and(|s| s != view.name) {
            continue;
        }
        let city;
        let (g, candidates, distances) = if view.family == Family::City {
            city = crate::meridian::engine2_opaque_geometry_with_distances(view.eye);
            (&city.0, city.1, city.2)
        } else {
            (
                &prepared.geometry,
                world_candidates(&prepared, view, false),
                vec![],
            )
        };
        let shadows = if view.family == Family::City {
            candidates.clone()
        } else {
            world_candidates(&prepared, view, true)
        };
        let city_gpu;
        let city_gl;
        let (mesh, reference) = if view.family == Family::City {
            city_gpu = vk.mesh(g)?;
            city_gl = gles::Mesh::new(g);
            (&city_gpu, &city_gl)
        } else {
            (&vk_world, &gl_world)
        };
        let plan = FramePlan::new(&world, &prepared, &geometry, view, &candidates, &distances);
        let a = gl.render_surface_frame(reference, &candidates, &shadows, &plan, true, true)?;
        let b = vk.render_surface_frame(mesh, &candidates, &shadows, &plan, true, true)?;
        let plain = vk.render_surface_frame(mesh, &candidates, &shadows, &plan, false, true)?;
        let no_surfaces =
            vk.render_surface_frame(mesh, &candidates, &shadows, &plan, true, false)?;
        let changed = |x: &[u8], y: &[u8]| {
            x.chunks_exact(4)
                .zip(y.chunks_exact(4))
                .filter(|(a, b)| a[..3] != b[..3])
                .count()
        };
        let mut individual = [0usize; 3];
        for job in &plan.jobs {
            if plan.jobs.len() == 1 {
                individual[job.kind.index()] = changed(&b, &plain);
            } else {
                let mut reduced = plan.clone();
                reduced.jobs.retain(|j| j.kind != job.kind);
                let frame =
                    vk.render_surface_frame(mesh, &candidates, &shadows, &reduced, true, true)?;
                individual[job.kind.index()] = changed(&b, &frame);
            }
        }
        let mut sum = 0u64;
        let mut good8 = 0;
        let mut good32 = 0;
        let mut exact = 0;
        for (x, y) in a.chunks_exact(4).zip(b.chunks_exact(4)) {
            let diffs = [
                x[0].abs_diff(y[0]),
                x[1].abs_diff(y[1]),
                x[2].abs_diff(y[2]),
            ];
            sum += diffs.iter().map(|&v| v as u64).sum::<u64>();
            if diffs.iter().all(|&v| v <= 8) {
                good8 += 1;
            }
            if diffs.iter().all(|&v| v <= 32) {
                good32 += 1;
            }
            if diffs == [0, 0, 0] {
                exact += 1;
            }
        }
        let n = (WIDTH * HEIGHT) as f64;
        let planes = PlaneSet::from_matrix(view.vp, ClipDepth::GlMinusOneToOne);
        let reflected = |kind| {
            plan.job(kind).map_or(0, |j| {
                let p = PlaneSet::from_matrix(j.view.vp, ClipDepth::GlMinusOneToOne);
                j.candidates.iter().filter(|c| p.visible(c)).count()
            })
        };
        let e = SurfaceEvidence {
            scene: view.name,
            main_candidates: candidates.len(),
            water_candidates: plan.water.len(),
            water_visible: plan.water.iter().filter(|c| planes.visible(c)).count(),
            road_reflection: reflected(ReflectionKind::Road),
            sea_reflection: reflected(ReflectionKind::Sea),
            window_reflection: reflected(ReflectionKind::Window),
            surface_changed_pixels: changed(&b, &no_surfaces),
            reflection_changed_pixels: changed(&b, &plain),
            road_changed_pixels: individual[0],
            sea_changed_pixels: individual[1],
            window_changed_pixels: individual[2],
            mean_abs_rgb: sum as f64 / (n * 3.),
            within_8_pct: good8 as f64 / n * 100.,
            within_32_pct: good32 as f64 / n * 100.,
            exact_pct: exact as f64 / n * 100.,
        };
        println!("SURFACE {e:?}");
        write_ppm(&output.join(format!("{}-gles.ppm", view.name)), &a)?;
        write_ppm(&output.join(format!("{}-vulkan.ppm", view.name)), &b)?;
        write_ppm(
            &output.join(format!("{}-without-reflections.ppm", view.name)),
            &plain,
        )?;
        write_ppm(
            &output.join(format!("{}-without-surfaces.ppm", view.name)),
            &no_surfaces,
        )?;
        if e.mean_abs_rgb > 1.5 || e.within_8_pct < 95. || e.within_32_pct < 99.5 {
            return Err(format!("{}: surface parity failed {e:?}", view.name));
        }
        results.push(e);
    }
    if results.is_empty() {
        return Err("no selected surface views".into());
    }
    if only.is_none() {
        if !results.iter().any(|r| r.road_changed_pixels > 1000)
            || !results.iter().any(|r| r.sea_changed_pixels > 1000)
            || !results.iter().any(|r| r.window_changed_pixels > 1000)
        {
            return Err(
                "one or more real reflection consumers did not sample rendered geometry".into(),
            );
        }
        let first = std::fs::read(output.join("coast-bay-vulkan.ppm")).map_err(err)?;
        let later = std::fs::read(output.join("coast-bay-wave-later-vulkan.ppm")).map_err(err)?;
        if first == later {
            return Err("animated surface did not change with elapsed clock".into());
        }
    }
    Ok(results)
}
pub fn render_offscreen_surface_scene(scene_index: usize) -> LabResult<Vec<u8>> {
    let ctx = Context::new()?;
    let mut world = World::new();
    let prepared = indexed::prepare(crate::scenery::build(&mut world), false);
    let geometry = SurfaceGeometry::new();
    let mut vk = gpu::MaterialRenderer::new(&ctx)?;
    vk.enable_surfaces(&world, &geometry)?;
    let view = *surface_views(&world)
        .get(scene_index)
        .ok_or("invalid water scene")?;
    let city;
    let (g, candidates, distances) = if view.family == Family::City {
        city = crate::meridian::engine2_opaque_geometry_with_distances(view.eye);
        (&city.0, city.1, city.2)
    } else {
        (
            &prepared.geometry,
            world_candidates(&prepared, view, false),
            vec![],
        )
    };
    let shadows = if view.family == Family::City {
        candidates.clone()
    } else {
        world_candidates(&prepared, view, true)
    };
    let mesh = vk.mesh(g)?;
    let plan = FramePlan::new(&world, &prepared, &geometry, view, &candidates, &distances);
    vk.render_surface_frame(&mesh, &candidates, &shadows, &plan, true, true)
}
#[cfg(all(target_os = "android", feature = "android-vulkan-material-lab"))]
#[no_mangle]
pub extern "C" fn veyra_surface_lab_probe(scene_index: u32) -> i32 {
    match std::panic::catch_unwind(|| render_offscreen_surface_scene(scene_index as usize)) {
        Ok(Ok(p)) if p.len() == (WIDTH * HEIGHT * 4) as usize => 0,
        _ => -1,
    }
}
