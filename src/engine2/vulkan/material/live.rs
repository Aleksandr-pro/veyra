//! Continuous native gameplay composition using the existing Game clock and
//! input. This feature-gated migration path is not a release backend yet.
use super::super::wsi::{FrameOutcome, Presenter};
use super::*;
use crate::meridian::traffic::Visible;

/// Keep the same camera and shared weather/shadow/reflective planes, changing
/// only the material family and source candidate list for the other layer.
fn other_layer_plan(
    primary: &FramePlan,
    family: Family,
    prepared: &indexed::PreparedWorld,
    city: &[Candidate],
    distances: &[f32],
) -> FramePlan {
    let mut plan = primary.clone();
    plan.view.family = family;
    for job in &mut plan.jobs {
        job.view.family = family;
        job.candidates = if family == Family::City {
            let max = match job.kind {
                ReflectionKind::Road => 395.,
                ReflectionKind::Sea => 720.,
                ReflectionKind::Window => f32::MAX,
            };
            city.iter()
                .zip(distances)
                .filter(|(_, d)| **d <= max)
                .map(|(c, _)| *c)
                .collect()
        } else {
            world_pass_candidates(prepared, job.view, false, job.kind.pass(), job.clip)
        };
    }
    plan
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
#[derive(Default)]
struct LiveRate {
    stamps: std::collections::VecDeque<std::time::Instant>,
}
impl LiveRate {
    fn reset(&mut self) {
        self.stamps.clear();
    }
    fn observe(&mut self) {
        let now = std::time::Instant::now();
        self.stamps.push_back(now);
        while self.stamps.len() > 240
            || self
                .stamps
                .front()
                .is_some_and(|t| now.duration_since(*t).as_secs_f32() > 2.)
        {
            self.stamps.pop_front();
        }
    }
    fn fps(&self) -> Option<f32> {
        let span = self
            .stamps
            .back()?
            .duration_since(*self.stamps.front()?)
            .as_secs_f32();
        (self.stamps.len() > 1 && span >= 0.5).then(|| (self.stamps.len() - 1) as f32 / span)
    }
}
#[test]
fn submit_rate_is_wall_clock_not_simulation_delta() {
    let mut rate = LiveRate::default();
    let start = std::time::Instant::now();
    for i in 0..=30 {
        rate.stamps
            .push_back(start + std::time::Duration::from_millis(i * 33));
    }
    assert!((rate.fps().unwrap() - 30.303).abs() < 0.01);
    rate.reset();
    assert!(rate.fps().is_none());
}
struct StaticShadowWindow {
    anchor: Vec3,
    sun: Vec3,
    projection: Mat4,
    family: Family,
    city_epoch: usize,
    has_city: bool,
    primary: Vec<Candidate>,
    other: Vec<Candidate>,
}
impl StaticShadowWindow {
    fn needs_refresh(&self, plan: &FramePlan, city_epoch: usize, has_city: bool) -> bool {
        self.family != plan.view.family
            || self.city_epoch != city_epoch
            || self.has_city != has_city
            || self.anchor.distance(plan.view.eye) > 8.
            || plan.light.urban > 0. && self.sun.distance(plan.light.sun) > 0.018
    }
}
pub(crate) struct LiveRenderer<'a> {
    // Presenter must retire submitted work before the resources it references.
    presenter: Presenter<'a>,
    display: gpu::DisplayGpu<'a>,
    vk: gpu::MaterialRenderer<'a>,
    common: gpu::GpuMesh<'a>,
    city: Option<gpu::CityArena<'a>>,
    prepared: indexed::PreparedWorld,
    surfaces: SurfaceGeometry,
    geometry: ActorGeometry,
    grass: GrassScene<'static>,
    parked: Vec<Visible>,
    effects: particles::System,
    extent: vk::Extent2D,
    requested_extent:vk::Extent2D,
    configuration_changes:u64,
    configuration_ms:f32,
    scene_extent: (u32, u32),
    shadow_size: u32,
    shadow_window: Option<StaticShadowWindow>,
    winter: bool,
    last_pos: Vec2,
    last_vehicle: crate::physics::Vehicle,
    pending_dt: f32,
    pub(super) city_uploads: usize,
    profile: ProfileWindow,
    timestamp_supported: bool,
    rate: LiveRate,
    last_paused: bool,
    last_stats: bool,
    last_gpu_ms: Option<f32>,
    last_pass_ms: Option<[f32;6]>,
    last_cpu_ms: Option<[f32;7]>,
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
        let mut prepared = indexed::prepare(map, true);
        let mut surfaces = SurfaceGeometry::new();
        let mut geometry = ActorGeometry::new();
        let scene_extent = crate::render::scene_extent(w, h, game.quality, game.scale);
        let shadow_size = crate::render::shadow_extent(game.quality);
        let mut vk =
            gpu::MaterialRenderer::with_final_split_shadow(ctx, scene_extent, (w, h), shadow_size)?;
        vk.enable_surfaces(&game.world, &surfaces)?;
        vk.enable_actors(&geometry)?;
        vk.enable_grass()?;
        vk.enable_particles()?;
        vk.enable_decals()?;
        vk.enable_city_glass()?;
        vk.enable_garage_doors()?;
        vk.enable_mixed_layers()?;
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
            requested_extent:vk::Extent2D{width:w,height:h},
            configuration_changes:0,
            configuration_ms:0.,
            scene_extent,
            shadow_size,
            shadow_window: None,
            winter: game.car.pos.x > 1690.,
            last_pos: game.car.pos,
            last_vehicle: game.car.model,
            pending_dt: 0.,
            city_uploads: 0,
            profile: ProfileWindow::default(),
            timestamp_supported,
            rate: LiveRate::default(),
            last_paused: game.paused,
            last_stats: game.stats,
            last_gpu_ms: None,
            last_pass_ms: None,
            last_cpu_ms:None,
        })
    }
    pub(crate) fn dimensions(&self) -> (u32, u32) {
        (self.extent.width, self.extent.height)
    }
    /// A surface callback requests dimensions; the newest request wins. The
    /// actual replacement occurs only after frame fences have completed.
    fn request_extent(&mut self,w:u32,h:u32){
        if w>=h&&h!=0{self.requested_extent=vk::Extent2D{width:w,height:h};}
    }
    fn apply_configuration(&mut self,game:&crate::Game)->LabResult<()>{
        let screen=(self.requested_extent.width,self.requested_extent.height);
        let scene=crate::render::scene_extent(screen.0,screen.1,game.quality,game.scale);
        let shadow=crate::render::shadow_extent(game.quality);
        if self.extent==self.requested_extent&&self.scene_extent==scene&&self.shadow_size==shadow{return Ok(());}
        let started=std::time::Instant::now();
        self.vk.resize_live(scene,screen,shadow)?;
        if self.shadow_size!=shadow||self.extent!=self.requested_extent{self.shadow_window=None;}
        self.extent=self.requested_extent;
        self.scene_extent=scene;
        self.shadow_size=shadow;
        self.configuration_changes+=1;
        self.configuration_ms=started.elapsed().as_secs_f32()*1000.;
        // Metrics windows must not mix two render sizes or present modes.
        self.rate.reset();
        self.presenter.reset_display_window();
        self.profile=ProfileWindow::default();
        self.last_gpu_ms=None;
        self.last_pass_ms=None;
        self.last_cpu_ms=None;
        Ok(())
    }
    pub(crate) fn step(&mut self, game: &mut crate::Game, dt: f32) -> LabResult<FrameOutcome> {
        if game.stats != self.last_stats {
            if game.stats {
                self.presenter.reset_display_window();
                self.rate.reset();
            }
            self.last_stats = game.stats;
        }
        if game.paused != self.last_paused {
            self.rate.reset();
            self.presenter.reset_display_window();
            self.last_gpu_ms = None;
            self.last_pass_ms = None;
            self.last_cpu_ms = None;
            self.last_paused = game.paused;
        }
        if game.paused {
            self.pending_dt = 0.;
        } else {
            self.pending_dt = (self.pending_dt + dt.clamp(0., 0.1)).min(0.1);
        }
        let start=std::time::Instant::now();
        if !self.presenter.wait_renderer_ready()? {
            return Ok(FrameOutcome::Deferred);
        }
        self.collect_profile();
        // Quality/scale changes never destroy the resident renderer. A slow
        // GPU returns Deferred in wait_renderer_ready (16 ms), so Android
        // input/lifecycle dispatch gets another chance before any allocation.
        self.apply_configuration(game)?;
        #[cfg(all(target_os="android",feature="npc-test"))]
        game.crowd.observe_gpu(game.car.pos,self.last_gpu_ms);
        let ready=std::time::Instant::now();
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
        let simulation=std::time::Instant::now();
        // Original GLES streams Meridian even when the player is on the
        // coast; visibility culling, not a region toggle, decides what draws.
        let city_frame = if crate::meridian::engine2_city_specs(view.eye).is_empty() {
            self.city = None;
            None
        } else {
            let arena = self.city.get_or_insert_with(gpu::CityArena::with_prefetch);
            let frame = self.vk.stream_city(arena, view.eye)?;
            if frame.changed {
                self.city_uploads += 1;
            }
            Some(frame)
        };
        let streamed=std::time::Instant::now();
        let city_mesh = self.city.as_ref().map(|a| a.mesh()).transpose()?;
        let city_ranges = city_frame.as_ref().map_or(&[][..], |f| f.ranges.as_slice());
        let city_visible = city_frame.as_ref().map_or_else(Vec::new,|f|f.visible_opaque(view));
        let city_distances = city_frame
            .as_ref()
            .map_or(&[][..], |f| f.distances.as_slice());
        let city_glass = city_frame.as_ref().map_or(&[][..], |f| f.glass.as_slice());
        let world_family = if self.winter {
            Family::Winter
        } else {
            Family::Summer
        };
        let world_view = View {
            family: world_family,
            ..view
        };
        let world_ranges = world_candidates(&self.prepared, world_view, false);
        let world_shadows = world_candidates(&self.prepared, world_view, true);
        let (mesh, ranges, distances, shadows) = if family == Family::City {
            (
                city_mesh.ok_or("city geometry unavailable")?,
                city_ranges,
                city_distances,
                city_ranges,
            )
        } else {
            (
                &self.common,
                world_ranges.as_slice(),
                &[][..],
                world_shadows.as_slice(),
            )
        };
        let mut plan = FramePlan::for_car(
            &game.world,
            &self.prepared,
            &self.surfaces,
            view,
            ranges,
            distances,
            Some(&s.car),
        );
        // Restore the original GLES static shadow refresh policy. All dynamic
        // casters still use this same projection and are rendered every frame.
        let has_city = city_mesh.is_some();
        if self
            .shadow_window
            .as_ref()
            .is_none_or(|s| s.needs_refresh(&plan, self.city_uploads, has_city))
        {
            self.shadow_window = Some(StaticShadowWindow {
                anchor: view.eye,
                sun: plan.light.sun,
                projection: plan.light.light,
                family,
                city_epoch: self.city_uploads,
                has_city,
                primary: shadows.to_vec(),
                other: if family == Family::City {
                    world_shadows.clone()
                } else {
                    city_ranges.to_vec()
                },
            });
        }
        let shadow_window = self.shadow_window.as_ref().unwrap();
        plan.light.light = shadow_window.projection;
        let shadows = shadow_window.primary.as_slice();
        let mixed_plan = if family == Family::City {
            Some(other_layer_plan(
                &plan,
                Family::Summer,
                &self.prepared,
                city_ranges,
                city_distances,
            ))
        } else if city_mesh.is_some() {
            Some(other_layer_plan(
                &plan,
                Family::City,
                &self.prepared,
                city_ranges,
                city_distances,
            ))
        } else {
            None
        };
        let mixed = mixed_plan.as_ref().map(|p| {
            if p.view.family == Family::City {
                gpu::MixedInput {
                    mesh: city_mesh.unwrap(),
                    candidates: &city_visible,
                    shadows: &shadow_window.other,
                    glass: city_glass,
                    plan: p,
                }
            } else {
                gpu::MixedInput {
                    mesh: &self.common,
                    candidates: &world_ranges,
                    shadows: &shadow_window.other,
                    glass: &[],
                    plan: p,
                }
            }
        });
        let actor_plan = mixed_plan
            .as_ref()
            .filter(|p| p.view.family == Family::City)
            .unwrap_or(&plan);
        let planned=std::time::Instant::now();
        let actors = ActorPasses::new(actor_plan, &s, &self.geometry);
        let actors_ready=std::time::Instant::now();
        self.vk.set_city_glass(if family == Family::City {
            city_glass.to_vec()
        } else {
            vec![]
        });
        self.vk.set_garage_doors(game.world.garage_open, view.eye)?;
        self.vk.set_quarry_detail(&game.world,view.eye)?;
        self.vk.set_grass(&self.grass.frame(&plan))?;
        self.vk.set_particles(&self.effects.frame(&plan))?;
        self.vk.set_decals(&DecalFrame::from_game(game, &plan))?;
        self.vk.set_final(&FinalFrame::from_game_live(
            game,
            &plan,
            self.scene_extent,
            (w, h),
            true,
            true,
        ))?;
        let prepared=std::time::Instant::now();
        let outcome = self.vk.present_actor_frame_mixed(
            mesh,
            if family == Family::City { &city_visible } else { ranges },
            shadows,
            &plan,
            &actors,
            &mut self.presenter,
            &mut self.display,
            self.extent,
            mixed.as_ref(),
        )?;
        let submitted=std::time::Instant::now();
        let stamps=[start,ready,simulation,streamed,planned,actors_ready,prepared,submitted];
        self.last_cpu_ms=Some(std::array::from_fn(|i|stamps[i+1].duration_since(stamps[i]).as_secs_f32()*1000.));
        if !game.paused && matches!(outcome, FrameOutcome::Presented { .. }) {
            self.rate.observe();
        }
        let actual = self.presenter.actual_display_sample();
        game.engine2_fallback = false;
        game.vulkan_stats = Some(crate::VulkanHudStats {
            submit_fps: self.rate.fps(),
            display_fps: actual.map(|x| x.fps),
            display_p95_ms: actual.map(|x| x.p95_ms),
            gpu_ms: self.last_gpu_ms,
            pass_ms: self.last_pass_ms,
            cpu_ms:self.last_cpu_ms,
            route_seconds: self.presenter.display_route_seconds(),
            route_result: self.presenter.display_route(),
            scene: self.scene_extent,
            screen: (w, h),
            shadow_size: self.shadow_size,
            #[cfg(feature="astc-textures")]
            astc:self.vk.astc_stats(),
        });
        Ok(outcome)
    }
    fn collect_profile(&mut self) {
        if let Some(s) = self.vk.collect_timing() {
            self.last_gpu_ms = Some((s.total_us / 1000.) as f32);
            self.last_pass_ms = Some(s.intervals_us.map(|x| (x / 1000.) as f32));
            self.profile.record(s)
        }
    }
    #[cfg(all(target_os = "android", feature = "android-vulkan-live"))]
    fn take_profile_report(&mut self) -> Option<String> {
        if self.profile.count < 30 {
            return None;
        }
        let mut report = std::mem::take(&mut self.profile).report();
        let d=self.vk.draw_summary;
        report+=&format!(" main_source_commands={} main_draws={} main_triangles={} solid_triangles={} specialized_triangles={}",d.source_commands,d.emitted_commands,d.triangles,d.solid_triangles,d.specialized_triangles);
        #[cfg(feature="software-meshlets")]
        {report+=&format!(" meshlet_count={} meshlet_bytes={} meshlet_tested={} meshlet_rejected={} meshlet_removed_triangles={} meshlet_extra_ranges={} material_draw_us={}",d.meshlet_count,d.meshlet_bytes,d.meshlets.tested,d.meshlets.rejected,d.meshlets.removed_triangles,d.meshlets.extra_ranges,d.material_draw_us);}
        #[cfg(feature="software-hiz")] {report+=&format!(" hiz_faces={} hiz_cells={} hiz_tested={} hiz_rejected={} hiz_triangles={} hiz_cpu_us={} hiz_indirect_calls={}",d.hiz.faces,d.hiz.cells,d.hiz.tested,d.hiz.rejected,d.hiz.triangles,d.hiz.prep_us,d.hiz.indirect_calls);}
        if let Some(city) = &self.city {
            let s = city.stats();
            report+=&format!(" city_batches={} city_added={} city_evicted={} city_upload_bytes={} city_growths={} city_resident={} city_resident_bytes={} city_capacity_bytes={} prefetch_hits={} sync_builds={} prefetch_requested={} prefetch_ready_bytes={}",s.batches,s.added,s.evicted,s.uploaded_bytes,s.growths,s.resident_sectors,s.resident_bytes,s.capacity_bytes,s.prefetch_hits,s.sync_builds,s.prefetch_requested,s.prefetch_ready_bytes);
        }
        Some(report)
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
    // ANativeWindow_getWidth/Height can start reporting the rotated producer
    // buffers after swapchain creation. Never feed those dimensions to touch
    // layout or camera. Android WSI reports the logical display extent.
    observed_native: (u32, u32),
    logical: (u32, u32),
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
        cache_path: Option<std::path::PathBuf>,
    ) -> LabResult<Self> {
        let mut context = Context::android_present(window)?;
        if let Some(path) = cache_path {
            context.load_pipeline_cache(path);
        }
        let ctx = std::ptr::NonNull::new(Box::into_raw(Box::new(context))).unwrap();
        // The context lives in a dedicated allocation and is never moved or
        // mutably borrowed. All borrows are private to this owner; Drop
        // destroys all GPU resources (including presenter fences) first.
        let mut this = Self { live: None, ctx, observed_native: (0, 0), logical: (0, 0) };
        let (w, h) = this.logical_extent(w, h)?;
        if w >= h && h != 0 {
            this.ensure_extent(game, w, h)?;
        }
        Ok(this)
    }
    fn logical_extent(&mut self, w: u32, h: u32) -> LabResult<(u32, u32)> {
        if self.observed_native != (w, h) || self.logical.0 == 0 || self.logical.1 == 0 {
            let ctx = unsafe { self.ctx.as_ref() };
            let (loader, surface) = ctx.owner.surface.as_ref().ok_or("no Android presentation surface")?;
            let caps = unsafe { loader.get_physical_device_surface_capabilities(ctx.physical, *surface) }.map_err(err)?;
            let e = caps.current_extent;
            self.logical = if e.width == u32::MAX && e.height == u32::MAX {
                // In the rare undefined-extent case, render only once the
                // native activity actually reports its landscape dimensions.
                // Reuse the prior logical size if the only change is that the
                // surface now reports its natural-orientation buffer dimensions.
                if self.logical == (h, w) && w < h { self.logical } else { (w, h) }
            } else {
                (e.width, e.height)
            };
            self.observed_native = (w, h);
        }
        Ok(self.logical)
    }
    fn ensure_extent(&mut self, game: &mut crate::Game, w: u32, h: u32) -> LabResult<()> {
        if let Some(live)=self.live.as_mut(){
            live.request_extent(w,h);
            return Ok(());
        }
        let ctx: &'static Context = unsafe { self.ctx.as_ref() };
        self.live=Some(LiveRenderer::new(ctx,game,w,h)?);
        // Cache serialization happens once after initial construction (and
        // on context destruction), never on each quality button press.
        ctx.flush_pipeline_cache();
        Ok(())
    }
    pub(crate) fn stats(&self) -> super::super::wsi::PresentStats {
        self.live
            .as_ref()
            .map_or(Default::default(), LiveRenderer::stats)
    }
    pub(crate) fn take_profile_report(&mut self) -> Option<String> {
        let live = self.live.as_mut()?;
        let (w, h) = live.scene_extent;
        let changes=live.configuration_changes;let ms=live.configuration_ms;
        live.take_profile_report()
            .map(|s| format!("scene={}x{} shadow={} quality_changes={changes} last_resize_ms={ms:.2} {s}", w, h, live.shadow_size))
    }
    pub(crate) fn actual_display_sample(&self) -> Option<super::super::wsi::DisplaySample> {
        self.live.as_ref()?.presenter.actual_display_sample()
    }
    pub(crate) fn scene_extent(&self) -> (u32, u32) {
        self.live.as_ref().map_or((0, 0), |l| l.scene_extent)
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
        let (w, h) = self.logical_extent(w, h)?;
        // The app is landscape-only; do not initialize render targets or accept
        // a transient portrait layout while NativeActivity is rotating.
        if h == 0 || w < h {
            return Ok(FrameOutcome::Deferred);
        }
        self.ensure_extent(game, w, h)?;
        let outcome = self.live.as_mut().expect("extent initialized").step(game, dt)?;
        if outcome == FrameOutcome::Rebuild {
            self.observed_native = (0, 0);
        }
        Ok(outcome)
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
            if i == 0 && live.profile.cached < 8 {
                return Err(format!(
                    "static shadow did not reuse source 8m window: {}",
                    live.profile.cached
                ));
            }
            if live.profile.count != presented || live.profile.total_us <= 0. {
                return Err(format!(
                    "missing or invalid GPU queries: {} samples for {presented} frames",
                    live.profile.count
                ));
            }
            println!("GPU_PROFILE extent={w}x{h} {}", live.profile.report());
            println!("MOBILE_DRAWS extent={w}x{h} {:?}",live.vk.draw_summary);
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

/// Reproducible, HUD-free source photography for the Android loading
/// screen. Uses the already-shipped world, cars, actual Vulkan materials,
/// shadows, planar reflections and final composition; no image generator,
/// replacement models, text or controls.
#[cfg(target_os="linux")]
pub fn capture_loading_scenes(output:&std::path::Path)->LabResult<()>{
    use std::io::Write;
    let ctx=Context::headless_present()?;
    let mut game=crate::Game::new();game.quality=2;game.scale=1.;
    let(w,h)=(1440,810);
    let mut live=LiveRenderer::new(&ctx,&mut game,w,h)?;
    std::fs::create_dir_all(output).map_err(err)?;
    let specs=[
        ("coast",crate::road::START,0.,crate::physics::Vehicle::Panther,Family::Summer,3,8.5,-4.5,2.55),
        ("coast-bridge",glam::vec2(236.,152.),0.,crate::physics::Vehicle::Panther,Family::Summer,3,10.,-5.8,3.4),
        ("meridian",glam::vec2(247.,-2050.),0.,crate::physics::Vehicle::Panther,Family::City,4,8.5,-4.6,2.25),
        ("meridian-rain",glam::vec2(106.,-2160.),0.,crate::physics::Vehicle::X6,Family::City,5,9.5,-4.8,3.0),
        ("taiga",glam::vec2(1479.,201.),1.57,crate::physics::Vehicle::X6,Family::Summer,2,10.,-6.,4.8),
        ("village-bridge",glam::vec2(390.,175.),1.57,crate::physics::Vehicle::X6,Family::Summer,3,10.,-5.8,3.1),
    ];
    for (name,pos,yaw,model,family,climate,back,side,height) in specs{
        let pos=if family==Family::City{pos}else{game.world.nearest(pos).pos};
        game.place_car(pos,yaw,model);
        game.climate.preset(climate);
        game.world.traffic.tick(game.car.pos,game.car.ride.height,game.clock,1./60.);
        let (base,s)=actors::live_snapshot(&game,family,w,h,&live.parked);
        let forward=crate::road::forward(game.car.yaw);let right=crate::road::right(forward);
        let y=game.car.ride.height;
        let eye=crate::road::lift(game.car.pos-forward*back+right*side,y+height);
        let look=crate::road::lift(game.car.pos+forward*6.,y+1.1);
        let mut view=View::new(family,name,eye,look,w,h);
        view.live_climate=base.live_climate;view.climate=base.climate;view.clock=base.clock;view.wet=base.wet;
        let mut arena=gpu::CityArena::with_prefetch();
        let city_frame=if family==Family::City{Some(live.vk.stream_city(&mut arena,view.eye)?)}else{None};
        let city_candidates=city_frame.as_ref().map(|f|f.visible_opaque(view));
        let world_ranges=world_candidates(&live.prepared,view,false);
        let world_shadows=world_candidates(&live.prepared,view,true);
        let (mesh,candidates,shadows,distances)=if let Some(ref frame)=city_frame{
            live.vk.set_city_glass(frame.glass.clone());
            (arena.mesh()?,city_candidates.as_ref().unwrap().as_slice(),frame.ranges.as_slice(),frame.distances.as_slice())
        }else{
            live.vk.set_city_glass(vec![]);
            (&live.common,world_ranges.as_slice(),world_shadows.as_slice(),&[][..])
        };
        let plan=FramePlan::for_car(&game.world,&live.prepared,&live.surfaces,view,
            city_frame.as_ref().map_or(candidates,|f|f.ranges.as_slice()),distances,Some(&s.car));
        let actors=ActorPasses::new(&plan,&s,&live.geometry);
        live.vk.set_grass(&live.grass.frame(&plan))?;
        live.vk.set_particles(&live.effects.frame(&plan))?;
        live.vk.set_decals(&DecalFrame::from_game(&game,&plan))?;
        let final_frame=FinalFrame::from_game_live(&game,&plan,(w,h),(w,h),true,false);
        assert!(!final_frame.draw_hud,"loading source must not draw driving HUD");
        live.vk.set_final(&final_frame)?;
        let pixels=live.vk.render_actor_frame(mesh,candidates,shadows,&plan,&actors,true)?;
        let mut file=std::fs::File::create(output.join(format!("{name}.ppm"))).map_err(err)?;
        write!(file,"P6\n{w} {h}\n255\n").map_err(err)?;
        for row in pixels.chunks_exact(w as usize*4).rev(){
            file.write_all(&row.chunks_exact(4).flat_map(|p|p[..3].iter().copied()).collect::<Vec<_>>()).map_err(err)?;
        }
        println!("LOADING_CAPTURE {name} {w}x{h} HUD=false camera={eye:?} car={:?} DRAWS={:?}",game.car.pos,live.vk.draw_summary);
    }
    Ok(())
}

/// Startup state with actual native WSI first frame, then actual original
/// GLES fallback swap. The Java UI uses the same stage IDs.
#[cfg(target_os="linux")]
pub fn verify_loading_startup(output:&std::path::Path)->LabResult<()>{
    use crate::startup::{Startup,Stage,Frame};
    std::fs::create_dir_all(output).map_err(err)?;
    {
        let mut progress=Startup::default();assert_eq!(progress.stage(Stage::World),Some(Stage::World));
        let mut game=crate::Game::new();progress.stage(Stage::Renderer);
        let ctx=Context::headless_present()?;
        let mut live=LiveRenderer::new(&ctx,&mut game,WIDTH,HEIGHT)?;
        progress.stage(Stage::FirstFrame);
        for _ in 0..180{
            let frame=live.step(&mut game,0.)?;
            let outcome=if matches!(frame,FrameOutcome::Presented{..}){Frame::Presented}else{Frame::Deferred};
            if let Some(stage)=progress.frame(outcome){assert_eq!(stage,Stage::Ready);break;}
            assert!(!progress.ready());
        }
        if !progress.ready(){return Err("startup never reached real Vulkan presentation".into());}
        for _ in 0..180{
            if live.presenter.wait_renderer_ready()?{break;}
        }
        let pixels=live.vk.read_presented_output()?;
        write_ppm(&output.join("first-frame-vulkan.ppm"),&pixels)?;
        assert_eq!(progress.stage(Stage::Renderer),None);
        live.suspend()?;
        println!("PASS startup Vulkan NativeActivity renderer first real WSI presentation");
    }
    std::env::set_var("EGL_PLATFORM","surfaceless");
    gles::verify_loading_fallback(output)
}

/// Android quality-switch regression on the production material renderer
/// and native WSI. Deliberately exercises the actual pause-menu hit box.
#[cfg(target_os="linux")]
pub fn verify_live_quality_switch(output:&std::path::Path)->LabResult<()>{
    let ctx=Context::headless_present()?;
    let mut game=crate::Game::new();
    let screen=(2340,1080);
    game.quality=1;game.scale=1.;
    game.place_car(glam::vec2(106.,-2160.),0.,crate::physics::Vehicle::X6);
    game.climate.preset(2);
    if !game.paused{game.pause();}
    game.stats=false;
    let mut live=LiveRenderer::new(&ctx,&mut game,screen.0,screen.1)?;
    std::fs::create_dir_all(output).map_err(err)?;
    let mut max_step=0f32;let mut max_resize=0f32;let mut presented=0usize;
    let present=|live:&mut LiveRenderer<'_>,game:&mut crate::Game,max_step:&mut f32,presented:&mut usize|->LabResult<()>{
        for _ in 0..500{
            let started=std::time::Instant::now();
            let result=live.step(game,0.)?;
            *max_step=max_step.max(started.elapsed().as_secs_f32()*1000.);
            if matches!(result,FrameOutcome::Presented{..}){*presented+=1;return Ok(());}
        }
        Err("quality-switch WSI stalled".into())
    };
    let wait=|live:&mut LiveRenderer<'_>|->LabResult<()>{
        for _ in 0..500{if live.presenter.wait_renderer_ready()?{return Ok(());}}
        Err("quality-switch submission fence did not complete".into())
    };
    let tap=|game:&mut crate::Game|{
        let at=crate::ui_layout::PauseLayout::new(game.layout).tiles[0].center*game.unit;
        let before=game.quality;
        game.touch(91,at.x,at.y,true);game.touch(91,at.x,at.y,false);
        assert_eq!(game.quality,(before+1)%3,"real Graphics button must switch preset");
    };
    let write=|name:&str,pixels:&[u8],display:(u32,u32)|->LabResult<()>{
        use std::io::Write;
        let mut f=std::fs::File::create(output.join(format!("{name}.ppm"))).map_err(err)?;
        write!(f,"P6\n{} {}\n255\n",display.0,display.1).map_err(err)?;
        for row in pixels.chunks_exact(display.0 as usize*4).rev(){
            let rgb=row.chunks_exact(4).flat_map(|p|[p[0],p[1],p[2]]).collect::<Vec<_>>();
            f.write_all(&rgb).map_err(err)?;
        }
        Ok(())
    };
    for _ in 0..2{present(&mut live,&mut game,&mut max_step,&mut presented)?;}
    wait(&mut live)?;
    let signature=live.vk.resident_signature();
    let common=live.common.resident_handles();
    let city=live.city.as_ref().unwrap().mesh()?.resident_handles();
    let uploads=live.city_uploads;
    let swap_rebuilds=live.stats().rebuilds;
    let initial=live.vk.read_presented_output()?;
    write("balance-before",&initial,screen)?;
    let mut allocations=[0u64;3];
    allocations[1]=live.vk.live_attachment_sizes().3;
    max_step=0.;
    for i in 0..12{
        tap(&mut game);
        present(&mut live,&mut game,&mut max_step,&mut presented)?;
        max_resize=max_resize.max(live.configuration_ms);
        let q=game.quality as usize;
        let info=live.vk.live_attachment_sizes();
        let expected=[(1170,540),(1755,810),(2340,1080)][q];
        assert_eq!(info.0,expected);
        assert_eq!(info.1,screen);
        assert_eq!(info.2,[512,1024,1536][q]);
        assert_eq!(live.vk.resident_signature(),signature);
        assert_eq!(live.common.resident_handles(),common);
        assert_eq!(live.city.as_ref().unwrap().mesh()?.resident_handles(),city);
        assert_eq!(live.city_uploads,uploads);
        assert_eq!(live.stats().rebuilds,swap_rebuilds);
        if allocations[q]==0{allocations[q]=info.3;}else{assert_eq!(allocations[q],info.3,"attachment allocation accumulated");}
        if i<3{
            wait(&mut live)?;
            let output_pixels=live.vk.read_presented_output()?;
            write(&format!("quality-{q}"),&output_pixels,screen)?;
            if q==1{
                let changed=initial.chunks_exact(4).zip(output_pixels.chunks_exact(4)).filter(|(a,b)|a!=b).count();
                println!("QUALITY_RETURN balance changed_pixels={changed}");
                if changed>screen.0 as usize*screen.1 as usize/100{return Err("return to balance changed stable scene pixels".into());}
            }
        }
        println!("QUALITY_SWITCH {i} preset={q} scene={:?} shadow={} allocation={} resize_ms={:.2} resident_source_unchanged=true swap_unchanged=true",info.0,info.2,info.3,live.configuration_ms);
    }
    let changes=live.configuration_changes;
    // Rapid taps are coalesced: a complete cycle before another frame must
    // not allocate anything. Two taps similarly create only the latest mode.
    tap(&mut game);tap(&mut game);tap(&mut game);
    present(&mut live,&mut game,&mut max_step,&mut presented)?;
    assert_eq!(live.configuration_changes,changes);
    tap(&mut game);tap(&mut game);
    present(&mut live,&mut game,&mut max_step,&mut presented)?;
    assert_eq!(live.configuration_changes,changes+1);
    assert_eq!(game.quality,0);
    // Pause/recreate WSI only; never re-upload the static world.
    live.suspend()?;live.resume();
    tap(&mut game);tap(&mut game);
    live.request_extent(2400,1080);
    live.request_extent(screen.0,screen.1);
    present(&mut live,&mut game,&mut max_step,&mut presented)?;
    assert_eq!(game.quality,2);
    assert_eq!(live.scene_extent,screen);
    assert_eq!(live.shadow_size,1536);
    assert_eq!(live.vk.resident_signature(),signature);
    assert_eq!(live.common.resident_handles(),common);
    assert_eq!(live.city_uploads,uploads);
    // A genuine logical display resize may rebuild the swapchain, but it
    // must still preserve static source resources and exact quality targets.
    live.request_extent(1600,900);
    present(&mut live,&mut game,&mut max_step,&mut presented)?;
    assert_eq!(live.scene_extent,(1600,900));
    assert_eq!(live.vk.resident_signature(),signature);
    live.request_extent(screen.0,screen.1);
    present(&mut live,&mut game,&mut max_step,&mut presented)?;
    assert_eq!(live.scene_extent,screen);
    assert_eq!(live.vk.resident_signature(),signature);
    game.pause();game.stats=true;
    present(&mut live,&mut game,&mut max_step,&mut presented)?;
    let old_pos=game.car.pos;let old_clock=game.clock;
    game.key(0,true);
    for _ in 0..15{
        let mut done=false;
        for attempt in 0..500{
            if matches!(live.step(&mut game,if attempt==0{1./30.}else{0.})?,FrameOutcome::Presented{..}){presented+=1;done=true;break;}
        }
        if !done{return Err("Ultra driving after quality switch did not present".into());}
    }
    game.key(0,false);
    if game.car.pos.distance(old_pos)<0.2||game.clock<=old_clock{return Err("Ultra renderer presented but driving did not advance".into());}
    wait(&mut live)?;
    let pixels=live.vk.read_presented_output()?;
    write("ultra-live",&pixels,screen)?;
    let stat=game.vulkan_stats.ok_or("missing Ultra diagnostics")?;
    assert_eq!(stat.scene,screen);assert_eq!(stat.shadow_size,1536);
    live.suspend()?;
    println!("PASS live quality switching {presented} native presentations, {} attachment changes, max_quality_resize_ms={max_resize:.2} max_step_ms={max_step:.2} attachment_bytes={allocations:?}, resident_source_unchanged, city_upload_delta=0",live.configuration_changes);
    Ok(())
}

/// Compare actual Vulkan pixels against the old combined city mesh while
/// crossing multiple tier boundaries. No GLES or interface mockup.
#[cfg(target_os = "linux")]
pub fn verify_city_residency() -> LabResult<()> {
    let ctx = Context::headless_present()?;
    let mut game = crate::Game::new();
    let (w, h) = (960, 540);
    let mut live = LiveRenderer::new(&ctx, &mut game, w, h)?;
    let mut arena = gpu::CityArena::with_prefetch();
    let mut previous = arena.stats();
    let mut edits = 0;
    let mut exact = 0;
    let mut exact_glass = 0;
    let mut visible_glass = 0;
    for (i, z) in [-500., -2160., -2205., -2250., -2250., -2160.]
        .into_iter()
        .enumerate()
    {
        game.place_car(glam::vec2(106., z), 0., crate::physics::Vehicle::X6);
        game.climate.preset(5);
        let (view, s) = actors::live_snapshot(&game, Family::City, w, h, &live.parked);
        // Test worker availability deterministically, never done in live
        // frame code. It must produce at least one future changed sector.
        if i == 2 || i == 3 || i == 5 {
            let start = std::time::Instant::now();
            while arena.diagnostic_warm(view.eye) == 0 && start.elapsed().as_secs() < 4 {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
        let frame = live.vk.stream_city(&mut arena, view.eye)?;
        let current = arena.stats();
        if i == 4 {
            if frame.changed || current.uploaded_bytes != previous.uploaded_bytes {
                return Err("unchanged city camera uploaded geometry".into());
            }
        } else if i > 1 && frame.changed {
            let added = current.added - previous.added;
            if added == 0 || added >= current.resident_sectors as u64 {
                return Err("sector boundary rebuilt the complete city".into());
            }
            edits += 1;
        }
        let (g, refs, dist) = crate::meridian::engine2_opaque_geometry_botanical(view.eye, true);
        if refs.len() != frame.ranges.len() || dist != frame.distances {
            return Err("sector selection differs from original".into());
        }
        let old = live.vk.mesh(&g)?;
        let plan = FramePlan::for_car(
            &game.world,
            &live.prepared,
            &live.surfaces,
            view,
            &refs,
            &dist,
            Some(&s.car),
        );
        let passes = ActorPasses::new(&plan, &s, &live.geometry);
        live.vk.set_grass(&live.grass.frame(&plan))?;
        live.vk.set_particles(&live.effects.frame(&plan))?;
        live.vk.set_decals(&DecalFrame::from_game(&game, &plan))?;
        live.vk
            .set_final(&FinalFrame::from_game(&game, &plan, w, h, true, true))?;
        let a = live
            .vk
            .render_actor_frame(&old, &refs, &refs, &plan, &passes, true)?;
        let plan = FramePlan::for_car(
            &game.world,
            &live.prepared,
            &live.surfaces,
            view,
            &frame.ranges,
            &frame.distances,
            Some(&s.car),
        );
        let visible_opaque=frame.visible_opaque(view);
        let planes=PlaneSet::from_matrix(view.vp,ClipDepth::GlMinusOneToOne);
        let triangles=|r:&[Candidate]|r.iter().filter(|c|planes.visible(c)).map(|c|u64::from(c.index_count)/3).sum::<u64>();
        println!("CITY_OCCLUSION pose={i} before_triangles={} after_triangles={}",triangles(&frame.ranges),triangles(&visible_opaque));
        let b = live.vk.render_actor_frame(
            arena.mesh()?,
            &visible_opaque,
            &frame.ranges,
            &plan,
            &passes,
            true,
        )?;
        let different = a
            .chunks_exact(4)
            .zip(b.chunks_exact(4))
            .filter(|(a, b)| a != b)
            .count();
        if different != 0 {
            return Err(format!(
                "city residency changed {different} pixels at pose {i}"
            ));
        }
        exact += 1;
        let (g, reference_ranges, reference_distances, reference_glass) =
            crate::meridian::engine2_combined_city_glazing(view.eye);
        if reference_glass.len() != frame.glass.len() {
            return Err("city glass selection differs from source".into());
        }
        let glass_mesh = live.vk.mesh(&g)?;
        let glass_plan = FramePlan::for_car(
            &game.world,
            &live.prepared,
            &live.surfaces,
            view,
            &reference_ranges,
            &reference_distances,
            Some(&s.car),
        );
        live.vk.set_city_glass(reference_glass);
        let c = live.vk.render_actor_frame(
            &glass_mesh,
            &reference_ranges,
            &reference_ranges,
            &glass_plan,
            &passes,
            true,
        )?;
        live.vk.set_city_glass(frame.glass.clone());
        let d = live.vk.render_actor_frame(
            arena.mesh()?,
            &visible_opaque,
            &frame.ranges,
            &plan,
            &passes,
            true,
        )?;
        live.vk.set_city_glass(vec![]);
        let glass_diff = c
            .chunks_exact(4)
            .zip(d.chunks_exact(4))
            .filter(|(a, b)| a != b)
            .count();
        if glass_diff != 0 {
            return Err(format!(
                "city glazing changed {glass_diff} pixels versus source at pose {i}"
            ));
        }
        let visible = a
            .chunks_exact(4)
            .zip(c.chunks_exact(4))
            .filter(|(a, b)| a != b)
            .count();
        visible_glass += visible;
        exact_glass += 1;
        println!("CITY_GLASS pose={i} ranges={} visible_changed_pixels={visible} different_pixels={glass_diff}",frame.glass.len());
        println!("CITY_ARENA pose={i} resident={} reused={} added={} evicted={} uploaded_bytes={} resident_bytes={} capacity_bytes={} growths={} different_pixels={different}",current.resident_sectors,current.resident_sectors as u64-(current.added-previous.added),current.added-previous.added,current.evicted-previous.evicted,current.uploaded_bytes-previous.uploaded_bytes,current.resident_bytes,current.capacity_bytes,current.growths);
        previous = current;
    }
    let prefetch = arena.stats();
    if prefetch.prefetch_hits < 3 {
        return Err(format!(
            "worker prefetch did not supply changed sectors: {}",
            prefetch.prefetch_hits
        ));
    }
    println!(
        "PREFETCH_STATS hits={} sync_builds={} requested={} ready_bytes={}",
        prefetch.prefetch_hits,
        prefetch.sync_builds,
        prefetch.prefetch_requested,
        prefetch.prefetch_ready_bytes
    );
    if edits < 2 {
        return Err("test did not cross enough city tier boundaries".into());
    }
    if previous.growths < 2 {
        return Err("approach-to-city test did not trigger arena growth".into());
    }
    println!(
        "PASS city sector GPU residency {exact} exact frames, {edits} partial tier transitions"
    );
    if exact_glass != exact || visible_glass == 0 {
        return Err("city glazing did not visibly render".into());
    }
    println!("PASS city glazing {exact_glass} exact reference frames, {visible_glass} visible changed pixels");
    Ok(())
}

#[cfg(target_os = "linux")]
pub fn verify_garage_doors(output: &std::path::Path) -> LabResult<()> {
    let ctx = Context::headless_present()?;
    let mut game = crate::Game::new();
    let (w, h) = (960, 540);
    let mut live = LiveRenderer::new(&ctx, &mut game, w, h)?;
    std::fs::create_dir_all(output).map_err(err)?;
    let mut total_changed = 0;
    let mut reflected = 0;
    for (i, (pos, yaw)) in [
        (crate::garage::SPAWN, -std::f32::consts::FRAC_PI_2),
        (glam::vec2(553., 191.), -2.2),
    ]
    .into_iter()
    .enumerate()
    {
        game.place_car(pos, yaw, crate::physics::Vehicle::Panther);
        game.world.wet = true;
        let (view, s) = actors::live_snapshot(&game, Family::Summer, w, h, &live.parked);
        let ranges = world_candidates(&live.prepared, view, false);
        let shadows = world_candidates(&live.prepared, view, true);
        let plan = FramePlan::for_car(
            &game.world,
            &live.prepared,
            &live.surfaces,
            view,
            &[],
            &[],
            Some(&s.car),
        );
        let actors = ActorPasses::new(&plan, &s, &live.geometry);
        live.vk.set_grass(&live.grass.frame(&plan))?;
        live.vk.set_particles(&live.effects.frame(&plan))?;
        live.vk.set_decals(&DecalFrame::from_game(&game, &plan))?;
        live.vk
            .set_final(&FinalFrame::from_game(&game, &plan, w, h, true, true))?;
        let mut frames = vec![];
        for (j, open) in [0., 0.5, 1.].into_iter().enumerate() {
            live.vk.set_garage_doors(open, view.eye)?;
            let b = live.vk.render_actor_frame(
                &live.common,
                &ranges,
                &shadows,
                &plan,
                &actors,
                true,
            )?;
            if j > 0 && !live.vk.last_shadow_cache_hit() {
                return Err("garage door invalidated the unchanged static shadow".into());
            }
            write_ppm(&output.join(format!("garage-{i}-{j}.ppm")), &b)?;
            frames.push(b);
        }
        let diff = |a: &[u8], b: &[u8]| {
            a.chunks_exact(4)
                .zip(b.chunks_exact(4))
                .filter(|(a, b)| a != b)
                .count()
        };
        let closed = diff(&frames[0], &frames[2]);
        let half = diff(&frames[1], &frames[2]);
        if closed < 100 || half < 20 || diff(&frames[0], &frames[1]) < 20 {
            return Err(format!(
                "gate not visible or moving in pose {i}: {closed}/{half}"
            ));
        }
        total_changed += closed;
        reflected += plan.jobs.len();
        println!("GARAGE_DOORS pose={i} closed_vs_open={closed} partial_vs_open={half} reflections={} static_cache_hits=2",plan.jobs.len());
    }
    if reflected == 0 {
        return Err("garage reflection prepass not exercised".into());
    }
    println!("PASS exact source door geometry, 6 rendered frames, {total_changed} closed-door changed pixels, {reflected} reflection jobs");
    Ok(())
}

#[cfg(target_os = "linux")]
pub fn verify_mixed_layers(output: &std::path::Path) -> LabResult<()> {
    let ctx = Context::headless_present()?;
    let mut game = crate::Game::new();
    let (w, h) = (960, 540);
    let mut live = LiveRenderer::new(&ctx, &mut game, w, h)?;
    let mut arena = gpu::CityArena::default();
    std::fs::create_dir_all(output).map_err(err)?;
    let mut reflections = 0usize;
    for (i, (pos, yaw, family)) in [
        (glam::vec2(103., -315.), 0., Family::Summer),
        (glam::vec2(103., -342.), std::f32::consts::PI, Family::City),
    ]
    .into_iter()
    .enumerate()
    {
        game.place_car(pos, yaw, crate::physics::Vehicle::X6);
        game.camera = 3;
        game.world.wet = true;
        game.climate.preset(5);
        let (view, s) = actors::live_snapshot(&game, family, w, h, &live.parked);
        let city = live.vk.stream_city(&mut arena, view.eye)?;
        let world_view = View {
            family: Family::Summer,
            ..view
        };
        let world = world_candidates(&live.prepared, world_view, false);
        let world_shadow = world_candidates(&live.prepared, world_view, true);
        let (mesh, ranges, distances, shadows) = if family == Family::City {
            (
                arena.mesh()?,
                city.ranges.as_slice(),
                city.distances.as_slice(),
                city.ranges.as_slice(),
            )
        } else {
            (
                &live.common,
                world.as_slice(),
                &[][..],
                world_shadow.as_slice(),
            )
        };
        let plan = FramePlan::for_car(
            &game.world,
            &live.prepared,
            &live.surfaces,
            view,
            ranges,
            distances,
            Some(&s.car),
        );
        let other = other_layer_plan(
            &plan,
            if family == Family::City {
                Family::Summer
            } else {
                Family::City
            },
            &live.prepared,
            &city.ranges,
            &city.distances,
        );
        let mixed = if family == Family::City {
            gpu::MixedInput {
                mesh: &live.common,
                candidates: &world,
                shadows: &world_shadow,
                glass: &[],
                plan: &other,
            }
        } else {
            gpu::MixedInput {
                mesh: arena.mesh()?,
                candidates: &city.ranges,
                shadows: &city.ranges,
                glass: &city.glass,
                plan: &other,
            }
        };
        let actors = ActorPasses::new(
            if family == Family::City {
                &plan
            } else {
                &other
            },
            &s,
            &live.geometry,
        );
        live.vk.set_city_glass(if family == Family::City {
            city.glass.clone()
        } else {
            vec![]
        });
        live.vk.set_garage_doors(game.world.garage_open, view.eye)?;
        live.vk.set_grass(&live.grass.frame(&plan))?;
        live.vk.set_particles(&live.effects.frame(&plan))?;
        live.vk.set_decals(&DecalFrame::from_game(&game, &plan))?;
        live.vk
            .set_final(&FinalFrame::from_game(&game, &plan, w, h, true, true))?;
        let a = live
            .vk
            .render_actor_frame_mixed(mesh, ranges, shadows, &plan, &actors, None)?;
        let b = live.vk.render_actor_frame_mixed(
            mesh,
            ranges,
            shadows,
            &plan,
            &actors,
            Some(&mixed),
        )?;
        let repeated = live.vk.render_actor_frame_mixed(
            mesh,
            ranges,
            shadows,
            &plan,
            &actors,
            Some(&mixed),
        )?;
        if b != repeated || !live.vk.last_shadow_cache_hit() {
            return Err("mixed layer is not stable at a fixed camera".into());
        }
        let different = a
            .chunks_exact(4)
            .zip(b.chunks_exact(4))
            .filter(|(a, b)| a != b)
            .count();
        write_ppm(&output.join(format!("bridge-{i}-primary.ppm")), &a)?;
        write_ppm(&output.join(format!("bridge-{i}-mixed.ppm")), &b)?;
        let plane = PlaneSet::from_matrix(view.vp, ClipDepth::GlMinusOneToOne);
        println!(
            "MIXED_DEBUG pose={i} eye={:?} dir={:?} secondary_visible={} secondary_count={}",
            view.eye,
            view.dir,
            mixed.candidates.iter().filter(|c| plane.visible(c)).count(),
            mixed.candidates.len()
        );
        if different < 100 {
            return Err(format!(
                "missing visible mixed layer at pose {i}: {different}"
            ));
        }
        reflections += other
            .jobs
            .iter()
            .filter(|j| !j.candidates.is_empty())
            .count();
        write_ppm(&output.join(format!("bridge-{i}-primary.ppm")), &a)?;
        write_ppm(&output.join(format!("bridge-{i}-mixed.ppm")), &b)?;
        println!("MIXED_WORLD pose={i} primary={family:?} source_world_ranges={} source_city_ranges={} changed_pixels={different} reflected_jobs={} static_cache_hit=true",world.len(),city.ranges.len(),other.jobs.len());
    }
    if reflections == 0 {
        return Err("no mixed reflection geometry was exercised".into());
    }
    // Actual continuous physics and WSI across the region boundary.
    game.place_car(glam::vec2(103., -315.), 0., crate::physics::Vehicle::X6);
    game.car.vel = crate::road::forward(game.car.yaw) * 20.;
    game.key(0, true);
    let mut presented = 0;
    for _ in 0..20 {
        let mut done = false;
        for attempt in 0..120 {
            if matches!(
                live.step(&mut game, if attempt == 0 { 1. / 30. } else { 0. })?,
                FrameOutcome::Presented { .. }
            ) {
                done = true;
                presented += 1;
                break;
            }
        }
        if !done {
            return Err("mixed world live presentation stalled".into());
        }
    }
    game.key(0, false);
    if game.car.pos.y >= -316. {
        return Err(format!(
            "vehicle did not cross bridge boundary: {:?}",
            game.car.pos
        ));
    }
    live.suspend()?;
    println!("PASS mixed world and city two visible layers, {reflections} reflection jobs, {presented} live bridge frames, final_z={:.3}",game.car.pos.y);
    Ok(())
}

#[cfg(target_os = "linux")]
pub fn verify_split_quality(output: &std::path::Path) -> LabResult<()> {
    let ctx = Context::headless_present()?;
    let mut game = crate::Game::new();
    game.quality = 0;
    let screen = (1440, 720);
    game.place_car(glam::vec2(106., -2160.), 0., crate::physics::Vehicle::X6);
    game.climate.preset(5);
    game.prepare_frame(screen.0, screen.1, 0., |_| {});
    let mut live = LiveRenderer::new(&ctx, &mut game, screen.0, screen.1)?;
    let scene = live.scene_extent;
    if live.shadow_size != 512 {
        return Err("source low shadow resolution not preserved".into());
    }
    if scene != (1080, 540) {
        return Err(format!("wrong internal quality extent {scene:?}"));
    }
    let (view, s) = actors::live_snapshot(&game, Family::City, screen.0, screen.1, &live.parked);
    let mut arena = gpu::CityArena::default();
    let frame = live.vk.stream_city(&mut arena, view.eye)?;
    let plan = FramePlan::for_car(
        &game.world,
        &live.prepared,
        &live.surfaces,
        view,
        &frame.ranges,
        &frame.distances,
        Some(&s.car),
    );
    let actors = ActorPasses::new(&plan, &s, &live.geometry);
    live.vk.set_city_glass(frame.glass.clone());
    live.vk.set_grass(&live.grass.frame(&plan))?;
    live.vk.set_particles(&live.effects.frame(&plan))?;
    live.vk.set_decals(&DecalFrame::from_game(&game, &plan))?;
    let final_frame = FinalFrame::from_game_live(&game, &plan, scene, screen, true, true);
    live.vk.set_final(&final_frame)?;
    let real = live.vk.render_actor_frame(
        arena.mesh()?,
        &frame.ranges,
        &frame.ranges,
        &plan,
        &actors,
        true,
    )?;
    let raw = live.vk.read_scene_color()?;
    let depth = live.vk.read_final_depth()?;
    if real.len() != (screen.0 * screen.1 * 4) as usize
        || raw.len() != (scene.0 * scene.1 * 4) as usize
    {
        return Err("split raster extent mismatch".into());
    }
    let mut reference = gles::FinalReference::new()?;
    let expected = reference.compose_split(&raw, &depth, &final_frame, scene, screen)?;
    let mut sum = 0u64;
    let mut within8 = 0usize;
    let mut within32 = 0usize;
    for (a, b) in real.chunks_exact(4).zip(expected.chunks_exact(4)) {
        let dd = std::array::from_fn::<_, 3, _>(|i| a[i].abs_diff(b[i]));
        sum += dd.iter().map(|x| u64::from(*x)).sum::<u64>();
        let max = *dd.iter().max().unwrap();
        within8 += usize::from(max <= 8);
        within32 += usize::from(max <= 32);
    }
    let n = (screen.0 * screen.1) as f64;
    let mean = sum as f64 / (n * 3.);
    let p8 = within8 as f64 / n * 100.;
    let p32 = within32 as f64 / n * 100.;
    println!("SPLIT_PARITY scene={}x{} screen={}x{} mean={mean:.6} within8={p8:.6} within32={p32:.6} hud_vertices={}",scene.0,scene.1,screen.0,screen.1,final_frame.vertices.len());
    if mean > 1.25 || p8 < 97. || p32 < 99.5 {
        return Err("split Vulkan resolve differs from original source".into());
    }
    std::fs::create_dir_all(output).map_err(err)?;
    for (name, bytes) in [("vulkan", real), ("gles-reference", expected)] {
        use std::io::Write;
        let mut f = std::fs::File::create(output.join(format!("{name}.ppm"))).map_err(err)?;
        write!(f, "P6\n{} {}\n255\n", screen.0, screen.1).map_err(err)?;
        let rgb = bytes
            .chunks_exact(4)
            .flat_map(|p| p[..3].iter().copied())
            .collect::<Vec<_>>();
        f.write_all(&rgb).map_err(err)?;
    }
    // Actual WSI uses the same split-size final target and source stats toggle.
    // Headless presentation must never produce an actual-display claim.
    game.stats = true;
    for _ in 0..6 {
        for attempt in 0..180 {
            if matches!(
                live.step(&mut game, if attempt == 0 { 1. / 30. } else { 0. })?,
                FrameOutcome::Presented { .. }
            ) {
                break;
            }
            if attempt == 179 {
                return Err("split live WSI failed".into());
            }
        }
    }
    let d = game.vulkan_stats.ok_or("missing live HUD diagnostics")?;
    if d.display_fps.is_some()
        || d.display_p95_ms.is_some()
        || d.route_result.is_some()
        || d.route_seconds.is_some()
        || d.gpu_ms.is_none()
        || d.scene != scene
        || d.screen != screen
    {
        return Err("invalid headless HUD diagnostics".into());
    }
    let mut hud = crate::hud::Hud::default();
    hud.draw(&game, (scene.0 as i32, scene.1 as i32));
    let with_stats = hud.0.len();
    game.stats = false;
    hud.draw(&game, (scene.0 as i32, scene.1 as i32));
    if with_stats <= hud.0.len() {
        return Err("optional live HUD panel did not add geometry".into());
    }
    live.suspend()?;
    println!(
        "PASS device metrics HUD, gpu query present, display N/A, optional panel {} vertices",
        with_stats - hud.0.len()
    );
    println!(
        "PASS split original quality resolve native screen, {} WSI presents",
        live.stats().presented
    );
    Ok(())
}


#[cfg(target_os="linux")]
pub fn verify_village_runtime()->LabResult<()> {
    let ctx=Context::headless_present()?;
    let mut game=crate::Game::new();
    game.quality=1;
    let mut live=LiveRenderer::new(&ctx,&mut game,1755,810)?;
    let mut total=0;
    for (name,p,yaw) in [
        ("bridge-west",glam::vec2(360.,175.),std::f32::consts::FRAC_PI_2),
        ("bridge-center",glam::vec2(447.,175.),std::f32::consts::FRAC_PI_2),
        ("village-entry",glam::vec2(535.,175.),std::f32::consts::FRAC_PI_2),
        ("berezovka",crate::road::VILLAGE_PIN,std::f32::consts::FRAC_PI_2),
        ("village-east",glam::vec2(700.,175.),std::f32::consts::FRAC_PI_2),
        ("return",glam::vec2(447.,175.),-std::f32::consts::FRAC_PI_2)
    ] {
        game.place_car(p,yaw,crate::physics::Vehicle::Panther);
        game.key(0,true);
        let mut presented=0;
        for _ in 0..4 {
            for attempt in 0..240 {
                if matches!(live.step(&mut game,if attempt==0{1./30.}else{0.})?,FrameOutcome::Presented{..}){
                    presented+=1;
                    break;
                }
            }
        }
        live.suspend()?;
        let cpu=live.last_cpu_ms.ok_or("missing CPU frame timing")?;
        println!("VILLAGE_ROUTE {name} pos={:?} presents={presented} CPU_MS wait={:.3} simulation={:.3} city={:.3} plan={:.3} actors={:.3} upload={:.3} submit={:.3} GPU_MS={:?} draws={:?}", game.car.pos,cpu[0],cpu[1],cpu[2],cpu[3],cpu[4],cpu[5],cpu[6],live.last_gpu_ms,live.vk.draw_summary);
        if presented!=4||cpu[4]>100.{return Err(format!("village actor stage unexpectedly slow: {name} {cpu:?}"))}
        total+=presented;
        live.resume();
        game.key(0,false);
    }
    println!("PASS Berezovka and bridge native runtime {total} presents");
    Ok(())
}

#[cfg(target_os="linux")]
pub fn verify_taiga_runtime()->LabResult<()> {
    let ctx=Context::headless_present()?;
    let mut game=crate::Game::new();
    game.quality=1;
    let mut live=LiveRenderer::new(&ctx,&mut game,1755,810)?;
    let mut total=0;
    for (name,p) in [
        ("control-coast",crate::road::START),
        ("bridge-west",glam::vec2(855.,175.)),
        ("bridge-center",glam::vec2(970.,175.)),
        ("taiga-entry",crate::taiga::PIN),
        ("forest-west",glam::vec2(1290.,215.)),
        ("quarry-ramp",glam::vec2(1399.,114.)),
        ("quarry-floor",crate::taiga::QUARRY_PIN),
        ("quarry-east",glam::vec2(1507.,221.)),
        ("forest-south",glam::vec2(1435.,392.)),
        ("control-village",crate::road::VILLAGE_PIN)
    ] {
        let d=game.world.nearest(p).dir;
        let yaw=d.x.atan2(d.y);
        game.place_car(p,yaw,crate::physics::Vehicle::Panther);
        game.key(0,true);
        let mut presented=0;
        for _ in 0..4 {
            for attempt in 0..240 {
                if matches!(live.step(&mut game,if attempt==0{1./30.}else{0.})?,FrameOutcome::Presented{..}){
                    presented+=1;
                    break;
                }
            }
        }
        live.suspend()?;
        let cpu=live.last_cpu_ms.ok_or("missing CPU frame timing")?;
        println!("TAIGA_ROUTE {name} pos={:?} presents={presented} CPU_MS wait={:.3} sim={:.3} city={:.3} plan={:.3} actors={:.3} prep={:.3} submit={:.3} GPU_MS={:?} PASS_MS={:?} DRAWS={:?} PROFILE={}",game.car.pos,cpu[0],cpu[1],cpu[2],cpu[3],cpu[4],cpu[5],cpu[6],live.last_gpu_ms,live.last_pass_ms,live.vk.draw_summary,std::mem::take(&mut live.profile).report());
        if presented!=4{return Err(format!("missing presentation at {name}"))}
        total+=presented;
        live.resume();
        game.key(0,false);
    }
    // Real moving Physics/Game clock, not stationary render-only probes.
    // Both dry and wet quarry conditions drive enough to refresh static
    // shadow windows and exercise the same live WSI surface and effects.
    for wet in [false,true] {
        let p=crate::taiga::QUARRY_PIN;
        let d=game.world.nearest(p).dir;
        let yaw=d.x.atan2(d.y);
        game.place_car(p,yaw,crate::physics::Vehicle::X6);
        game.world.wet=wet;
        game.car.vel=d*14.;
        game.key(0,true);
        let mut presented=0;
        for _ in 0..48 {
            for attempt in 0..240 {
                if matches!(live.step(&mut game,if attempt==0{1./30.}else{0.})?,FrameOutcome::Presented{..}){
                    presented+=1;
                    break;
                }
            }
        }
        live.suspend()?;
        let distance=p.distance(game.car.pos);
        println!("TAIGA_MOVING wet={wet} presents={presented} distance={distance:.2}m {}",std::mem::take(&mut live.profile).report());
        if presented!=48||distance<8. {return Err(format!("Taiga moving scenario failed {wet} {presented} {distance}"));}
        total+=presented;
        live.resume();
        game.key(0,false);
    }
    println!("PASS Taiga native runtime {total} presents");
    Ok(())
}

/// Real native WSI and the same live actor path, with and without the new
/// optional population. Inspect both output and GPU timings; no GLES proxy.
#[cfg(all(target_os="linux",feature="npc-test"))]
pub fn verify_pedestrian_runtime(output:&std::path::Path)->LabResult<()> {
    let ctx=Context::headless_present()?;
    let mut game=crate::Game::new();game.quality=1;
    let profile_only=std::env::var_os("VEYRA_NPC_PROFILE_ONLY").is_some();
    let (w,h)=if profile_only{(1755,810)}else{(960,540)};
    let mut live=LiveRenderer::new(&ctx,&mut game,w,h)?;
    std::fs::create_dir_all(output).map_err(err)?;
    #[allow(unused_mut)]
    let mut stops=vec![
        ("meridian",glam::vec2(106.,-1900.),0.,Family::City),
        ("meridian-retail",glam::vec2(106.,-2160.),0.,Family::City),
        ("meridian-midblock",glam::vec2(105.,-2107.),0.,Family::City),
        ("coast",crate::road::START, std::f32::consts::PI,Family::Summer),
        ("berezovka",crate::road::VILLAGE_PIN,std::f32::consts::FRAC_PI_2,Family::Summer),
        ("taiga",crate::taiga::PIN,0.,Family::Summer),
        ("winter",crate::winter::PIN,0.,Family::Winter),
    ];
    #[cfg(feature="city-life")]
    for (i,name) in ["frontage-cafe","frontage-market","frontage-garden","frontage-cycle"].into_iter().enumerate(){
        let (pos,yaw)=crate::meridian::frontage_preview(i);
        stops.push((name,pos,yaw,Family::City));
    }
    #[cfg(feature="meridian-greenway")]
    for (name,pos,yaw) in crate::meridian::greenway::preview_stops(){
        stops.push((name,pos,yaw,Family::City));
    }
    let greenway_only=cfg!(feature="meridian-greenway")&&std::env::var_os("VEYRA_GREENWAY_ONLY").is_some();
    if greenway_only{stops.retain(|s|s.0.starts_with("greenway-"));}
    let mut active=0;
    for (name,pos,yaw,family) in stops {
        game.place_car(pos,yaw,crate::physics::Vehicle::Panther);
        game.clock=12.;
        #[cfg(feature="meridian-greenway")]
        if name=="greenway-wash-night"{game.climate.preset(4);}else if name.starts_with("greenway-"){game.climate.preset(2);}
        let (_view,s)=actors::live_snapshot(&game,family,w,h,&live.parked);
        #[cfg(feature="meridian-greenway")]
        if name.starts_with("greenway-"){
            let bikes=crate::meridian::greenway::riders(_view.eye,&crate::visibility::Frustum::from_matrix(_view.vp),game.clock);
            println!("GREENWAY_RIDERS {name} {} {:?}",bikes.len(),bikes.iter().map(|b|b.pos).collect::<Vec<_>>());
        }
        let visible=s.pedestrians.len();
        if name=="taiga"||name=="winter"{assert_eq!(visible,0);}else{active+=visible;}
        println!("CROWD_VISIBLE {name} {visible} {:?}",s.pedestrians.iter().map(|p|(p.pos,p.clip)).collect::<Vec<_>>());
        // Same game state with or without NPC. Warm the geometry/pipelines,
        // then report equal-size sets of real presentation timings.
        for enabled in [false,true,true,false] {
            game.crowd.enabled=enabled;
            game.clock=12.;
            for _ in 0..3 {
                for n in 0..240 {if matches!(live.step(&mut game,if n==0{0.}else{0.})?,FrameOutcome::Presented{..}){break;}}
            }
            live.suspend()?;live.resume();live.profile=ProfileWindow::default();
            let mut presents=0;
            for _ in 0..6 {
                for _ in 0..240 {
                    if matches!(live.step(&mut game,0.)?,FrameOutcome::Presented{..}){presents+=1;break;}
                }
            }
            live.suspend()?;
            println!("CROWD_GPU {name} enabled={enabled} presents={presents} {} CPU={:?}",live.profile.report(),live.last_cpu_ms);
            if presents!=6{return Err("missing native crowd frames".into());}
            live.resume();
        }
        game.crowd.enabled=true;
        if profile_only{continue;}
        let (view,s)=actors::live_snapshot(&game,family,w,h,&live.parked);
        let mut arena=gpu::CityArena::with_prefetch();
        let (ranges,dist,mesh,shadows)=if family==Family::City {
            let frame=live.vk.stream_city(&mut arena,view.eye)?;
            // Diagnostic uses an independent resident arena: transparent
            // draw commands MUST refer to that arena, not the live one.
            live.vk.set_city_glass(frame.glass.clone());
            (frame.visible_opaque(view),frame.distances.clone(),arena.mesh()?,frame.ranges.clone())
        }else{
            live.vk.set_city_glass(vec![]);
            (world_candidates(&live.prepared,view,false),vec![],&live.common,world_candidates(&live.prepared,view,true))
        };
        let plan=FramePlan::for_car(&game.world,&live.prepared,&live.surfaces,view,&ranges,&dist,Some(&s.car));
        live.vk.set_grass(&live.grass.frame(&plan))?;
        live.vk.set_particles(&live.effects.frame(&plan))?;
        live.vk.set_decals(&DecalFrame::from_game(&game,&plan))?;
        live.vk.set_final(&FinalFrame::from_game(&game,&plan,w,h,true,true))?;
        let mut without=s.clone();without.pedestrians.clear();
        let a=live.vk.render_actor_frame(mesh,&ranges,&shadows,&plan,&ActorPasses::new(&plan,&without,&live.geometry),true)?;
        let b=live.vk.render_actor_frame(mesh,&ranges,&shadows,&plan,&ActorPasses::new(&plan,&s,&live.geometry),true)?;
        let changed=a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(a,b)|a!=b).count();
        if name=="taiga"||name=="winter"{assert_eq!(changed,0);}
        println!("CROWD_PIXELS {name} changed={changed}");
        write_ppm(&output.join(format!("{name}-without.ppm")),&a)?;
        write_ppm(&output.join(format!("{name}-with.ppm")),&b)?;
    }
    if !greenway_only&&active<10{return Err("crowd not visible in live populated locations".into());}
    println!("PASS real Vulkan crowd native presentation and captures");
    Ok(())
}

/// Same native presentation path and fixed game state with/without transport:
/// measures actor overhead independently of the already tested greenway.
#[cfg(all(target_os="linux",feature="meridian-transit"))]
pub fn verify_transit_runtime(output:&std::path::Path)->LabResult<()>{
    let ctx=Context::headless_present()?;
    let mut game=crate::Game::new();game.quality=1;
    let (w,h)=(960,540);
    let mut live=LiveRenderer::new(&ctx,&mut game,w,h)?;
    std::fs::create_dir_all(output).map_err(err)?;
    let mut frames=0;
    for (name,route,open,front,preset) in [
        ("route-07-front",0,false,true,2),
        ("route-12-doors",1,true,false,2),
        ("route-12-front",1,false,true,2),
        ("route-24-night",2,false,false,4),
        ("route-12-rain",1,false,true,5)
    ]{
        let (pos,yaw)=game.world.traffic.transit.previews(route,open,front);
        game.place_car(pos,yaw,crate::physics::Vehicle::Panther);
        game.clock=12.;game.climate.preset(preset);
        game.world.traffic.tick(game.car.pos,game.car.ride.height,game.clock,1./60.);
        let (_view,s)=actors::live_snapshot(&game,Family::City,w,h,&live.parked);
        assert!(s.buses.iter().any(|b|b.route==route&&b.pos.distance(pos)<21.));
        println!("TRANSIT_VISIBLE {name} {:?}",s.buses.iter().map(|b|(b.route,b.pos,b.speed,b.doors)).collect::<Vec<_>>());
        for enabled in [false,true,true,false]{
            game.world.traffic.transit.diagnostic_hidden=!enabled;
            for _ in 0..2{for _ in 0..240{if matches!(live.step(&mut game,0.)?,FrameOutcome::Presented{..}){break;}}}
            live.suspend()?;live.resume();live.profile=ProfileWindow::default();let mut presents=0;
            for _ in 0..5{
                for _ in 0..240{if matches!(live.step(&mut game,0.)?,FrameOutcome::Presented{..}){presents+=1;break;}}
            }
            live.suspend()?;
            println!("TRANSIT_GPU {name} enabled={enabled} presents={presents} {} CPU={:?}",live.profile.report(),live.last_cpu_ms);
            if presents!=5{return Err("missing native transit frames".into());}
            frames+=presents;live.resume();
        }
        game.world.traffic.transit.diagnostic_hidden=false;
        let (view,s)=actors::live_snapshot(&game,Family::City,w,h,&live.parked);
        let mut arena=gpu::CityArena::with_prefetch();
        let frame=live.vk.stream_city(&mut arena,view.eye)?;
        live.vk.set_city_glass(frame.glass.clone());
        let mesh=arena.mesh()?;
        let ranges=frame.visible_opaque(view);
        let plan=FramePlan::for_car(&game.world,&live.prepared,&live.surfaces,view,&frame.ranges,&frame.distances,Some(&s.car));
        live.vk.set_grass(&live.grass.frame(&plan))?;
        live.vk.set_particles(&live.effects.frame(&plan))?;
        live.vk.set_decals(&DecalFrame::from_game(&game,&plan))?;
        live.vk.set_final(&FinalFrame::from_game(&game,&plan,w,h,true,true))?;
        let mut without=s.clone();without.buses.clear();
        let a=live.vk.render_actor_frame(mesh,&ranges,&frame.ranges,&plan,&ActorPasses::new(&plan,&without,&live.geometry),true)?;
        let b=live.vk.render_actor_frame(mesh,&ranges,&frame.ranges,&plan,&ActorPasses::new(&plan,&s,&live.geometry),true)?;
        let changed=a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(a,b)|a!=b).count();
        println!("TRANSIT_PIXELS {name} changed={changed} camera={:?}",view.eye);
        if changed<400{return Err(format!("no visible transit geometry in {name}"));}
        write_ppm(&output.join(format!("{name}.ppm")),&b)?;
        if (route==0&&front)||(route==1&&open)||preset==4||preset==5{
            // Native photo-QA view of the actual live world and source bus,
            // without HUD obscuring the front optics or the opening doors.
            let bus=s.buses.iter().find(|b|b.route==route).unwrap();
            let f=crate::road::forward(bus.yaw);let right=crate::road::right(f);
            let at=bus.pos+f*if open{9.0}else{7.6}+right*if open{6.4}else{-5.5};
            let eye=crate::road::lift(at,8.2);
            let look=crate::road::lift(bus.pos+f*0.35,7.45);
            let mut photo=View::new(Family::City,"transit-photo",eye,look,w,h);
            photo.live_climate=view.live_climate;photo.climate=view.climate;photo.clock=view.clock;photo.wet=view.wet;
            let mut photo_arena=gpu::CityArena::with_prefetch();
            let pf=live.vk.stream_city(&mut photo_arena,photo.eye)?;
            live.vk.set_city_glass(pf.glass.clone());
            let pm=photo_arena.mesh()?;let pr=pf.visible_opaque(photo);
            let pp=FramePlan::for_car(&game.world,&live.prepared,&live.surfaces,photo,&pf.ranges,&pf.distances,Some(&s.car));
            live.vk.set_grass(&live.grass.frame(&pp))?;
            live.vk.set_particles(&live.effects.frame(&pp))?;
            live.vk.set_decals(&DecalFrame::from_game(&game,&pp))?;
            live.vk.set_final(&FinalFrame::from_game(&game,&pp,w,h,true,false))?;
            let photo_image=live.vk.render_actor_frame(pm,&pr,&pf.ranges,&pp,&ActorPasses::new(&pp,&s,&live.geometry),true)?;
            let name=if preset==5{"route-12-photo-rain"}else if preset==4{"route-24-photo-night"}else if open{"route-12-photo-open"}else{"route-07-photo-front"};
            write_ppm(&output.join(format!("{name}.ppm")),&photo_image)?;
            if open{
                let mut closed=s.clone();
                for b in &mut closed.buses{if b.route==route{b.doors=0.;}}
                let shut=live.vk.render_actor_frame(pm,&pr,&pf.ranges,&pp,&ActorPasses::new(&pp,&closed,&live.geometry),true)?;
                write_ppm(&output.join("route-12-photo-closed.ppm"),&shut)?;
                let changed=shut.chunks_exact(4).zip(photo_image.chunks_exact(4)).filter(|(a,b)|a!=b).count();
                println!("TRANSIT_DOOR_PIXELS {changed}");
                if changed<150{return Err("author door opening not visible in native photo view".into());}
            }
        }
    }
    // Actual native scene frame sequence of the bus taking a complete
    // real street corner; no keyframed transform or synthetic screenshot.
    let (player,yaw,eye,look,clock)=game.world.traffic.transit.preview_turn();
    game.place_car(player,yaw,crate::physics::Vehicle::Panther);
    game.climate.preset(2);game.clock=clock;
    game.world.traffic.tick(game.car.pos,game.car.ride.height,game.clock,1./60.);
    let (base,s0)=actors::live_snapshot(&game,Family::City,w,h,&live.parked);
    let mut photo=View::new(Family::City,"transit-turn",eye,look,w,h);
    photo.live_climate=base.live_climate;photo.climate=base.climate;photo.clock=base.clock;photo.wet=base.wet;
    let mut arena=gpu::CityArena::with_prefetch();
    let frame=live.vk.stream_city(&mut arena,photo.eye)?;
    live.vk.set_city_glass(frame.glass.clone());
    let mesh=arena.mesh()?;let ranges=frame.visible_opaque(photo);
    let plan=FramePlan::for_car(&game.world,&live.prepared,&live.surfaces,photo,&frame.ranges,&frame.distances,Some(&s0.car));
    live.vk.set_grass(&live.grass.frame(&plan))?;
    live.vk.set_particles(&live.effects.frame(&plan))?;
    live.vk.set_decals(&DecalFrame::from_game(&game,&plan))?;
    live.vk.set_final(&FinalFrame::from_game(&game,&plan,w,h,true,false))?;
    let turn_dir=output.join("turn");std::fs::create_dir_all(&turn_dir).map_err(err)?;
    let mut yaw_sum=0f32;let mut prev=None;let mut max_steer=0f32;
    for k in 0..100{
        for _ in 0..4{
            game.world.traffic.tick(game.car.pos,game.car.ride.height,clock,1./60.);
        }
        let (_,snapshot)=actors::live_snapshot(&game,Family::City,w,h,&live.parked);
        let bus=snapshot.buses.iter().filter(|b|b.route==1).min_by(|a,b|a.pos.distance_squared(eye.xz()).total_cmp(&b.pos.distance_squared(eye.xz()))).ok_or("turn bus absent")?;
        if let Some(y)=prev{yaw_sum+=crate::road::wrap(bus.yaw-y).abs();}
        prev=Some(bus.yaw);max_steer=max_steer.max(bus.steer.abs());
        let b=live.vk.render_actor_frame(mesh,&ranges,&frame.ranges,&plan,&ActorPasses::new(&plan,&snapshot,&live.geometry),true)?;
        write_ppm(&turn_dir.join(format!("turn-{k:03}.ppm")),&b)?;
    }
    println!("TRANSIT_TURN_VIDEO native frames=100 yaw_total={:.2} max_steer={:.2}",yaw_sum.to_degrees(),max_steer.to_degrees());
    if yaw_sum.to_degrees()<65.||max_steer<0.3{return Err("turn capture did not traverse a physical corner".into());}
    println!("PASS real Vulkan transit {frames} presentations");
    Ok(())
}
