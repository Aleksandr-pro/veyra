//! Continuous native gameplay composition using the existing Game clock and
//! input. This feature-gated migration path is not a release backend yet.
use super::super::wsi::{FrameOutcome, Presenter};
use super::*;
use crate::meridian::traffic::Visible;

struct CityMesh<'a> {
    key: Vec<i8>,
    origin: Vec3,
    mesh: gpu::GpuMesh<'a>,
    ranges: Vec<Candidate>,
    distances: Vec<f32>,
}

#[derive(Default)]
struct ProfileWindow {
    count: u64,
    cached: u64,
    sums: [f64; 6],
    max_us: f64,
    total_us: f64,
    totals: Vec<f64>,
}
impl ProfileWindow {
    fn record(&mut self, s: gpu::GpuSample) {
        self.count += 1;
        self.cached += u64::from(s.static_shadow_cached);
        for (sum, value) in self.sums.iter_mut().zip(s.intervals_us) {
            *sum += value;
        }
        self.total_us += s.total_us;
        self.totals.push(s.total_us);
        self.max_us = self.max_us.max(s.total_us);
    }
    fn report(&self) -> String {
        let n = self.count.max(1) as f64;
        let ranges = gpu::PASS_NAMES
            .iter()
            .zip(self.sums)
            .map(|(name, s)| format!("{name}_mean_us={:.1}", s / n))
            .collect::<Vec<_>>()
            .join(" ");
        let mut sorted = self.totals.clone();
        sorted.sort_by(f64::total_cmp);
        let percentile = |q: f64| {
            sorted
                .get(((sorted.len() as f64 * q).ceil() as usize).saturating_sub(1))
                .copied()
                .unwrap_or(0.)
        };
        format!("gpu_samples={} static_cache_hits={} gpu_total_mean_us={:.1} gpu_total_max_us={:.1} gpu_total_p50_us={:.1} gpu_total_p95_us={:.1} gpu_first_us={:.1} {ranges}",self.count,self.cached,self.total_us/n,self.max_us,percentile(0.50),percentile(0.95),self.totals.first().copied().unwrap_or(0.))
    }
}
pub(crate) struct LiveRenderer<'a> {
    // Presenter must retire submitted work before the resources it references.
    presenter: Presenter<'a>,
    display: gpu::DisplayGpu<'a>,
    vk: gpu::MaterialRenderer<'a>,
    common: gpu::GpuMesh<'a>,
    city: Option<CityMesh<'a>>,
    prepared: indexed::PreparedWorld,
    surfaces: SurfaceGeometry,
    geometry: ActorGeometry,
    grass: GrassScene<'static>,
    parked: Vec<Visible>,
    effects: particles::System,
    extent: vk::Extent2D,
    winter: bool,
    last_pos: Vec2,
    last_vehicle: crate::physics::Vehicle,
    pending_dt: f32,
    pub(super) city_uploads: usize,
    profile: ProfileWindow,
    timestamp_supported: bool,
}
impl<'a> LiveRenderer<'a> {
    pub(crate) fn new(ctx: &'a Context, game: &mut crate::Game, w: u32, h: u32) -> LabResult<Self> {
        // The previous renderer's map can be rebuilt from the same world on
        // fallback. No player settings, pose or game clock are replaced.
        let mut map = game
            .first_map
            .take()
            .unwrap_or_else(|| crate::scenery::build(&mut World::new()));
        vegetation::shape_canopies(&mut map);
        let mut prepared = indexed::prepare(map, false);
        let mut surfaces = SurfaceGeometry::new();
        let mut geometry = ActorGeometry::new();
        let mut vk = gpu::MaterialRenderer::with_final_extent(ctx, w, h)?;
        vk.enable_surfaces(&game.world, &surfaces)?;
        vk.enable_actors(&geometry)?;
        vk.enable_grass()?;
        vk.enable_particles()?;
        vk.enable_decals()?;
        let timestamp_supported = vk.enable_timer();
        let grass = GrassScene::owned(std::mem::take(&mut prepared.meadow));
        let common = vk.mesh(&prepared.geometry)?;
        // Device local copy is authoritative. Retain only CPU culling metadata.
        prepared.geometry = Geometry::default();
        surfaces.water = Geometry::default();
        geometry.meshes.clear();
        let display = vk.display()?;
        let presenter = Presenter::for_renderer(ctx)?;
        Ok(Self {
            presenter,
            display,
            vk,
            common,
            city: None,
            prepared,
            surfaces,
            geometry,
            grass,
            parked: crate::meridian::engine2_parked(),
            effects: particles::System::default(),
            extent: vk::Extent2D {
                width: w,
                height: h,
            },
            winter: game.car.pos.x > 1690.,
            last_pos: game.car.pos,
            last_vehicle: game.car.model,
            pending_dt: 0.,
            city_uploads: 0,
            profile: ProfileWindow::default(),
            timestamp_supported,
        })
    }
    pub(crate) fn dimensions(&self) -> (u32, u32) {
        (self.extent.width, self.extent.height)
    }
    pub(crate) fn step(&mut self, game: &mut crate::Game, dt: f32) -> LabResult<FrameOutcome> {
        if game.paused {
            self.pending_dt = 0.;
        } else {
            self.pending_dt = (self.pending_dt + dt.clamp(0., 0.1)).min(0.1);
        }
        if !self.presenter.wait_renderer_ready()? {
            return Ok(FrameOutcome::Deferred);
        }
        self.collect_profile();
        let dt = std::mem::take(&mut self.pending_dt);
        // Fast travel/restart must not carry a cloud from the old location.
        if self.last_pos.distance_squared(game.car.pos) > 120. * 120.
            || self.last_vehicle != game.car.model
        {
            self.effects = particles::System::default();
        }
        let (w, h) = self.dimensions();
        game.prepare_frame(w, h, dt, |g| self.effects.tick(&g.world, &g.car, g.climate));
        self.last_pos = game.car.pos;
        self.last_vehicle = game.car.model;
        self.winter = if self.winter {
            game.car.pos.x > 1620.
        } else {
            game.car.pos.x > 1690.
        };
        let family = if crate::meridian::in_world(game.car.pos) {
            Family::City
        } else if self.winter {
            Family::Winter
        } else {
            Family::Summer
        };
        let (view, s) = actors::live_snapshot(game, family, w, h, &self.parked);
        let (mesh, ranges, distances, shadows) = if family == Family::City {
            let key = crate::meridian::engine2_city_tier_key(view.eye);
            if self.city.as_ref().is_none_or(|m| m.key != key) {
                let (g, ranges, distances) =
                    crate::meridian::engine2_opaque_geometry_botanical(view.eye, true);
                let mesh = self.vk.mesh(&g)?;
                self.city = Some(CityMesh {
                    key,
                    origin: view.eye,
                    mesh,
                    ranges,
                    distances,
                });
                self.city_uploads += 1;
            }
            let city = self.city.as_ref().unwrap();
            // Lower bound on current sector distance; does not prematurely
            // reject reflection casters while the cached layout is reused.
            let moved = city.origin.xz().distance(view.eye.xz());
            (
                &city.mesh,
                city.ranges.clone(),
                city.distances
                    .iter()
                    .map(|d| (d - moved).max(0.))
                    .collect::<Vec<_>>(),
                city.ranges.clone(),
            )
        } else {
            self.city = None;
            (
                &self.common,
                world_candidates(&self.prepared, view, false),
                vec![],
                world_candidates(&self.prepared, view, true),
            )
        };
        let plan = FramePlan::for_car(
            &game.world,
            &self.prepared,
            &self.surfaces,
            view,
            &ranges,
            &distances,
            Some(&s.car),
        );
        let actors = ActorPasses::new(&plan, &s, &self.geometry);
        self.vk.set_grass(&self.grass.frame(&plan))?;
        self.vk.set_particles(&self.effects.frame(&plan))?;
        self.vk.set_decals(&DecalFrame::from_game(game, &plan))?;
        self.vk
            .set_final(&FinalFrame::from_game(game, &plan, w, h, true, true))?;
        self.vk.present_actor_frame(
            mesh,
            &ranges,
            &shadows,
            &plan,
            &actors,
            &mut self.presenter,
            &mut self.display,
            self.extent,
        )
    }
    fn collect_profile(&mut self) {
        if let Some(s) = self.vk.collect_timing() {
            self.profile.record(s)
        }
    }
    #[cfg(all(target_os = "android", feature = "android-vulkan-live"))]
    fn take_profile_report(&mut self) -> Option<String> {
        if self.profile.count < 30 {
            return None;
        }
        Some(std::mem::take(&mut self.profile).report())
    }
    pub(crate) fn suspend(&mut self) -> LabResult<()> {
        self.presenter.suspend()?;
        self.collect_profile();
        Ok(())
    }
    pub(crate) fn resume(&mut self) {
        self.presenter.resume();
    }
    pub(crate) fn stats(&self) -> super::super::wsi::PresentStats {
        self.presenter.stats.clone()
    }
}

#[cfg(all(target_os = "android", feature = "android-vulkan-live"))]
pub(crate) struct AndroidWindow {
    live: Option<LiveRenderer<'static>>,
    ctx: std::ptr::NonNull<Context>,
}
#[cfg(all(target_os = "android", feature = "android-vulkan-live"))]
impl AndroidWindow {
    /// Only called on the NativeActivity rendering thread, with the EGL
    /// surface absent. The destruction callback synchronizes with this owner.
    pub(crate) unsafe fn open(
        window: *mut std::ffi::c_void,
        game: &mut crate::Game,
        w: u32,
        h: u32,
    ) -> LabResult<Self> {
        let ctx =
            std::ptr::NonNull::new(Box::into_raw(Box::new(Context::android_present(window)?)))
                .unwrap();
        // The context lives in a dedicated allocation and is never moved or
        // mutably borrowed. All borrows are private to this owner; Drop
        // destroys all GPU resources (including presenter fences) first.
        let mut this = Self { live: None, ctx };
        this.ensure_extent(game, w, h)?;
        Ok(this)
    }
    fn ensure_extent(&mut self, game: &mut crate::Game, w: u32, h: u32) -> LabResult<()> {
        if self
            .live
            .as_ref()
            .is_some_and(|live| live.dimensions() == (w, h))
        {
            return Ok(());
        }
        drop(self.live.take());
        let ctx: &'static Context = unsafe { self.ctx.as_ref() };
        self.live = Some(LiveRenderer::new(ctx, game, w, h)?);
        Ok(())
    }
    pub(crate) fn stats(&self) -> super::super::wsi::PresentStats {
        self.live
            .as_ref()
            .map_or(Default::default(), LiveRenderer::stats)
    }
    pub(crate) fn take_profile_report(&mut self) -> Option<String> {
        self.live.as_mut()?.take_profile_report()
    }
    pub(crate) fn draw(
        &mut self,
        game: &mut crate::Game,
        w: u32,
        h: u32,
        dt: f32,
    ) -> LabResult<FrameOutcome> {
        if w == 0 || h == 0 {
            return Ok(FrameOutcome::Deferred);
        }
        self.ensure_extent(game, w, h)?;
        self.live
            .as_mut()
            .expect("extent initialized")
            .step(game, dt)
    }
}
#[cfg(all(target_os = "android", feature = "android-vulkan-live"))]
impl Drop for AndroidWindow {
    fn drop(&mut self) {
        drop(self.live.take());
        unsafe { drop(Box::from_raw(self.ctx.as_ptr())) }
    }
}

#[cfg(target_os = "linux")]
pub fn verify_live_runtime() -> LabResult<()> {
    let ctx = Context::headless_present()?;
    let mut game = crate::Game::new();
    let start = game.car.pos;
    let obstacle_count = game.world.lamps.len();
    let mut total = 0u64;
    for (i, (w, h)) in [(1040, 520), (1229, 567)].into_iter().enumerate() {
        let mut live = LiveRenderer::new(&ctx, &mut game, w, h)?;
        let mut presented = 0u64;
        let mut present =
            |live: &mut LiveRenderer<'_>, game: &mut crate::Game, dt: f32| -> LabResult<()> {
                for attempt in 0..120 {
                    if matches!(
                        live.step(game, if attempt == 0 { dt } else { 0. })?,
                        FrameOutcome::Presented { .. }
                    ) {
                        presented += 1;
                        return Ok(());
                    }
                }
                Err("live frame did not present".into())
            };
        let last = game.clock;
        game.key(0, true);
        for _ in 0..12 {
            present(&mut live, &mut game, 1. / 30.)?;
        }
        game.key(0, false);
        if game.clock <= last || game.car.pos.distance(start) < 0.01 {
            return Err("game did not advance".into());
        }
        game.pause();
        let now = game.clock;
        present(&mut live, &mut game, 1. / 30.)?;
        if game.clock != now {
            return Err("paused simulation advanced".into());
        }
        live.suspend()?;
        live.resume();
        present(&mut live, &mut game, 0.)?;
        game.pause();
        if i == 1 {
            game.place_car(glam::vec2(106., -2160.), 0., crate::physics::Vehicle::X6);
            game.climate.preset(5);
            game.key(0, true);
            for _ in 0..8 {
                present(&mut live, &mut game, 1. / 30.)?;
            }
            game.key(0, false);
            if live.city_uploads > 3 {
                return Err("city cache rebuilt every frame".into());
            }
            game.place_car(
                glam::vec2(106., -2160.),
                0.,
                crate::physics::Vehicle::Panther,
            );
            present(&mut live, &mut game, 0.)?;
        }
        live.suspend()?;
        if live.timestamp_supported {
            if live.profile.count != presented || live.profile.total_us <= 0. {
                return Err(format!(
                    "missing or invalid GPU queries: {} samples for {presented} frames",
                    live.profile.count
                ));
            }
            println!("GPU_PROFILE extent={w}x{h} {}", live.profile.report());
        } else {
            return Err("headless device timestamp queries unavailable".into());
        }
        let actual = live.stats();
        assert_eq!(presented, actual.presented);
        assert_eq!(game.world.lamps.len(), obstacle_count);
        println!("LIVE_RUNTIME extent={w}x{h} presents={} rebuilds={} city_uploads={} clock={:.3} model={:?}",actual.presented,actual.rebuilds,live.city_uploads,game.clock,game.car.model);
        total += actual.presented;
    }
    println!("PASS live continuous native runtime {total} presents");
    Ok(())
}
