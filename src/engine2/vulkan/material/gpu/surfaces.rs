//! Device-local water and three independent sampled reflection targets.
//! Render all enabled passes in the same command buffer before composition.
use super::*;

fn family_index(f: Family) -> usize {
    match f {
        Family::Summer => 0,
        Family::Winter => 1,
        Family::City => 2,
        _ => unreachable!(),
    }
}
fn water_index(f: Family) -> usize {
    usize::from(f == Family::SeaWinter)
}
fn prepare_culler<'a>(
    ctx: &'a Context,
    slot: &mut Option<ComputeCuller<'a>>,
    commands: &[Candidate],
) -> LabResult<()> {
    if commands.is_empty() {
        return Ok(());
    }
    if slot.as_ref().map_or(true, |c| c.capacity < commands.len()) {
        *slot = Some(ComputeCuller::new(ctx, commands.len().next_power_of_two())?);
    }
    slot.as_ref().unwrap().input.write_candidates(commands)
}
unsafe fn bind_mesh(d: &Device, cmd: vk::CommandBuffer, mesh: &GpuMesh<'_>) {
    d.cmd_bind_vertex_buffers(cmd, 0, &[mesh.vertex.handle], &[0]);
    d.cmd_bind_index_buffer(cmd, mesh.index.handle, 0, mesh.index_type());
}
unsafe fn indirect(
    ctx: &Context,
    cmd: vk::CommandBuffer,
    mesh: &GpuMesh<'_>,
    c: &ComputeCuller<'_>,
    count: usize,
) {
    if count == 0 {
        return;
    }
    let d = &ctx.device;
    bind_mesh(d, cmd, mesh);
    let max = if ctx.caps.multi_draw_indirect {
        ctx.caps.max_indirect_count.max(1) as usize
    } else {
        1
    };
    for start in (0..count).step_by(max) {
        d.cmd_draw_indexed_indirect(
            cmd,
            c.output.handle,
            (start * size_of::<DrawCommand>()) as u64,
            (count - start).min(max) as u32,
            size_of::<DrawCommand>() as u32,
        );
    }
}
struct ReflectionGpu<'a> {
    target: Target<'a>,
    uniform: Buffer<'a>,
    sky_uniform: Buffer<'a>,
    pipelines: Vec<Pipeline<'a>>,
    sky: Vec<Pipeline<'a>>,
    culler: Option<ComputeCuller<'a>>,
    count: usize,
    layer: Option<LayerGpu<'a>>,
}
impl<'a> ReflectionGpu<'a> {
    fn new(ctx: &'a Context, bank: &Bank<'a>, kind: ReflectionKind) -> LabResult<Self> {
        let (w, h) = kind.dimensions();
        let target = Target::with_sampling(ctx, w, h, true)?;
        let uniform = Buffer::new(
            ctx,
            layout::CITY_BYTES.max(layout::WORLD_BYTES) as u64,
            vk::BufferUsageFlags::UNIFORM_BUFFER,
        )?;
        let sky_uniform = Buffer::new(
            ctx,
            layout::SKY_BYTES.max(layout::WINTER_SKY_BYTES) as u64,
            vk::BufferUsageFlags::UNIFORM_BUFFER,
        )?;
        let pipelines = [Family::Summer, Family::Winter, Family::City]
            .into_iter()
            .map(|f| Pipeline::new(ctx, f, target.pass, w, h, bank, &uniform))
            .collect::<LabResult<Vec<_>>>()?;
        let sky = [Family::Sky, Family::WinterSky]
            .into_iter()
            .map(|f| Pipeline::new(ctx, f, target.pass, w, h, bank, &sky_uniform))
            .collect::<LabResult<Vec<_>>>()?;
        Ok(Self {
            target,
            uniform,
            sky_uniform,
            pipelines,
            sky,
            culler: None,
            count: 0,
            layer: None,
        })
    }
    fn prepare(
        &mut self,
        ctx: &'a Context,
        mesh: &GpuMesh<'a>,
        plan: &FramePlan,
        job: &ReflectionJob,
    ) -> LabResult<()> {
        self.uniform
            .write_bytes(&plan.material_params(Some(job), false).bytes)?;
        self.sky_uniform
            .write_bytes(&plan.sky_params(job.view).bytes)?;
        let commands = mesh.commands(&job.candidates);
        self.count = commands.len();
        prepare_culler(ctx, &mut self.culler, &commands)
    }
    unsafe fn record(
        &self,
        ctx: &Context,
        cmd: vk::CommandBuffer,
        mesh: &GpuMesh<'_>,
        job: &ReflectionJob,
        actors: Option<&ActorGpu<'_>>,
        doors: Option<&DoorGpu<'_>>,
        mixed: Option<&MixedInput<'_, 'a>>,
    ) -> LabResult<()> {
        let d = &ctx.device;
        if self.count != 0 {
            self.culler.as_ref().unwrap().record_compute_on(
                cmd,
                &PlaneSet::from_matrix(job.view.vp, ClipDepth::GlMinusOneToOne),
                self.count as u32,
                crate::engine2::graph::Access::IndirectRead,
            )?;
        }
        if let (Some(gpu), Some(layer)) = (&self.layer, mixed) {
            if let Some(mixed_job) = layer.plan.job(job.kind) {
                gpu.compute(cmd, mixed_job.view)?;
            }
        }
        self.target.begin(cmd);
        if let (Some(gpu), Some(layer)) = (&self.layer, mixed) {
            if layer.plan.view.family == Family::Summer {
                gpu.draw(ctx, cmd, layer.mesh);
            }
        }
        if self.count != 0 {
            let p = &self.pipelines[family_index(job.view.family)];
            p.bind(cmd);
            indirect(ctx, cmd, mesh, self.culler.as_ref().unwrap(), self.count);
        }
        if let (Some(gpu), Some(layer)) = (&self.layer, mixed) {
            if layer.plan.view.family == Family::City {
                gpu.draw(ctx, cmd, layer.mesh);
            }
        }
        if job.view.family != Family::City {
            if let Some(doors) = doors.filter(|d| d.visible()) {
                self.pipelines[family_index(job.view.family)].bind(cmd);
                doors.draw(ctx, cmd);
            }
        }
        if let Some(actors) = actors {
            actors.record_color(cmd, job.kind.index() + 1)?;
        }
        self.sky[usize::from(job.view.family == Family::Winter)].bind(cmd);
        d.cmd_draw(cmd, 3, 1, 0, 0);
        d.cmd_end_render_pass(cmd);
        Ok(())
    }
}

pub(super) struct SurfaceGpu<'a> {
    reflections: Vec<ReflectionGpu<'a>>,
    water_mesh: GpuMesh<'a>,
    water_pipelines: Vec<Pipeline<'a>>,
    water_uniform: Buffer<'a>,
    water_culler: Option<ComputeCuller<'a>>,
    water_count: usize,
    panes: Vec<GpuMesh<'a>>,
    pane_draws: Vec<Vec<Candidate>>,
    glass_pipelines: Vec<Pipeline<'a>>,
    glass_uniforms: Vec<Buffer<'a>>,
}
impl<'a> SurfaceGpu<'a> {
    pub(super) fn new(
        ctx: &'a Context,
        upload: &mut Upload<'a>,
        bank: &Bank<'a>,
        target: &Target<'a>,
        geometry: &SurfaceGeometry,
    ) -> LabResult<Self> {
        let reflections = ReflectionKind::ALL
            .into_iter()
            .map(|kind| ReflectionGpu::new(ctx, bank, kind))
            .collect::<LabResult<Vec<_>>>()?;
        let water_mesh = GpuMesh::upload(ctx, upload, &geometry.water)?;
        let water_uniform = Buffer::new(
            ctx,
            layout::SEA_SUMMER_BYTES.max(layout::SEA_WINTER_BYTES) as u64,
            vk::BufferUsageFlags::UNIFORM_BUFFER,
        )?;
        let water_pipelines = [Family::SeaSummer, Family::SeaWinter]
            .into_iter()
            .map(|f| {
                Pipeline::new(
                    ctx,
                    f,
                    target.pass,
                    target.w,
                    target.h,
                    bank,
                    &water_uniform,
                )
            })
            .collect::<LabResult<Vec<_>>>()?;
        let mut panes = Vec::new();
        let mut pane_draws = Vec::new();
        let mut glass_pipelines = Vec::new();
        let mut glass_uniforms = Vec::new();
        for g in &geometry.panes {
            let mesh = GpuMesh::upload(ctx, upload, g)?;
            pane_draws.push(mesh.commands(&[Candidate::new(
                Vec3::splat(-10000.),
                Vec3::splat(10000.),
                g.indices.len() as u32,
                0,
            )]));
            panes.push(mesh);
            let uniform = Buffer::new(
                ctx,
                layout::GLASS_BYTES as u64,
                vk::BufferUsageFlags::UNIFORM_BUFFER,
            )?;
            glass_pipelines.push(Pipeline::new(
                ctx,
                Family::Glass,
                target.pass,
                target.w,
                target.h,
                bank,
                &uniform,
            )?);
            glass_uniforms.push(uniform);
        }
        let attachment_bytes = reflections
            .iter()
            .map(|r| r.target.color.allocation_bytes + r.target.depth.allocation_bytes)
            .sum::<u64>();
        println!("Surface GPU: {} water geometry bytes, {} pane geometry bytes, {} planar color/depth allocation bytes",water_mesh.bytes,panes.iter().map(|p|p.bytes).sum::<usize>(),attachment_bytes);
        Ok(Self {
            reflections,
            water_mesh,
            water_pipelines,
            water_uniform,
            water_culler: None,
            water_count: 0,
            panes,
            pane_draws,
            glass_pipelines,
            glass_uniforms,
        })
    }
    pub(super) fn enable_mixed(&mut self, ctx: &'a Context, bank: &Bank<'a>) -> LabResult<()> {
        for r in &mut self.reflections {
            r.layer = Some(LayerGpu::new(ctx, bank, &r.target)?);
        }
        Ok(())
    }
    pub(super) fn desc(&self, kind: ReflectionKind) -> vk::DescriptorImageInfo {
        self.reflections[kind.index()].target.desc()
    }
    pub(super) fn target(&self, kind: ReflectionKind) -> &Target<'a> {
        &self.reflections[kind.index()].target
    }
    pub(super) fn set_shade(&self, desc: vk::DescriptorImageInfo) {
        for r in &self.reflections {
            if let Some(layer) = &r.layer {
                layer.set_shade(desc);
            }

            for (f, p) in [Family::Summer, Family::Winter, Family::City]
                .into_iter()
                .zip(&r.pipelines)
            {
                p.image(f, "shade", desc);
            }
        }
    }
    pub(super) fn prepare(
        &mut self,
        ctx: &'a Context,
        mesh: &GpuMesh<'a>,
        plan: &FramePlan,
        reflection: bool,
        surfaces: bool,
        bank: &Bank<'a>,
        mixed: Option<&MixedInput<'_, 'a>>,
    ) -> LabResult<()> {
        for r in &mut self.reflections {
            if let Some(layer) = r.layer.as_mut() {
                layer.clear();
            }
        }
        if reflection {
            for job in plan
                .jobs
                .iter()
                .filter(|j| surfaces || j.kind == ReflectionKind::Road)
            {
                let r = &mut self.reflections[job.kind.index()];
                r.prepare(ctx, mesh, plan, job)?;
                if let (Some(gpu), Some(layer)) = (r.layer.as_mut(), mixed) {
                    if let Some(mixed_job) = layer.plan.job(job.kind) {
                        gpu.prepare(
                            ctx,
                            layer,
                            Some(mixed_job),
                            false,
                            bank.desc("shade"),
                            bank.desc("mirror"),
                        )?;
                    }
                }
            }
        }
        self.water_count = 0;
        if surfaces {
            let p = plan.water_params(reflection);
            self.water_uniform.write_bytes(&p.bytes)?;
            let desc = if reflection && plan.job(ReflectionKind::Sea).is_some() {
                self.desc(ReflectionKind::Sea)
            } else {
                bank.desc("surfaceView")
            };
            self.water_pipelines[water_index(p.family)].image(p.family, "surfaceView", desc);
            let commands = self.water_mesh.commands(&plan.water);
            self.water_count = commands.len();
            prepare_culler(ctx, &mut self.water_culler, &commands)?;
            if plan.glass {
                let desc = if reflection && plan.job(ReflectionKind::Window).is_some() {
                    self.desc(ReflectionKind::Window)
                } else {
                    bank.desc("windowMirror")
                };
                for side in 0..2 {
                    self.glass_uniforms[side]
                        .write_bytes(&plan.glass_params(side, reflection).bytes)?;
                    self.glass_pipelines[side].image(Family::Glass, "windowMirror", desc);
                }
            }
        }
        Ok(())
    }
    pub(super) unsafe fn record_prepasses(
        &self,
        ctx: &Context,
        cmd: vk::CommandBuffer,
        mesh: &GpuMesh<'_>,
        plan: &FramePlan,
        reflection: bool,
        surfaces: bool,
        actors: Option<&ActorGpu<'_>>,
        doors: Option<&DoorGpu<'_>>,
        mixed: Option<&MixedInput<'_, 'a>>,
    ) -> LabResult<()> {
        if reflection {
            for job in plan
                .jobs
                .iter()
                .filter(|j| surfaces || j.kind == ReflectionKind::Road)
            {
                self.reflections[job.kind.index()]
                    .record(ctx, cmd, mesh, job, actors, doors, mixed)?;
            }
        }
        if surfaces && self.water_count != 0 {
            self.water_culler.as_ref().unwrap().record_compute_on(
                cmd,
                &PlaneSet::from_matrix(plan.view.vp, ClipDepth::GlMinusOneToOne),
                self.water_count as u32,
                crate::engine2::graph::Access::IndirectRead,
            )?;
        }
        Ok(())
    }
    pub(super) unsafe fn record_surfaces(
        &self,
        ctx: &Context,
        cmd: vk::CommandBuffer,
        plan: &FramePlan,
        _reflection: bool,
        surfaces: bool,
    ) {
        if !surfaces {
            return;
        }
        if self.water_count != 0 {
            let p = &self.water_pipelines[usize::from(plan.view.eye.x >= 1690.)];
            p.bind(cmd);
            indirect(
                ctx,
                cmd,
                &self.water_mesh,
                self.water_culler.as_ref().unwrap(),
                self.water_count,
            );
        }
        if plan.glass {
            for side in plan.pane_order() {
                self.glass_pipelines[side].bind(cmd);
                bind_mesh(&ctx.device, cmd, &self.panes[side]);
                for c in &self.pane_draws[side] {
                    ctx.device.cmd_draw_indexed(
                        cmd,
                        c.index_count,
                        1,
                        c.first_index,
                        c.vertex_offset,
                        0,
                    );
                }
            }
        }
    }
}
