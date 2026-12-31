//! Independent source world/city layers share the scene depth, but keep their
//! own material uniforms, visibility lists and indirect command buffers.
use super::*;
pub(in crate::engine2::vulkan::material) struct MixedInput<'b, 'a> {
    pub mesh: &'b GpuMesh<'a>,
    pub candidates: &'b [Candidate],
    pub shadows: &'b [Candidate],
    pub glass: &'b [Candidate],
    pub plan: &'b FramePlan,
}
#[derive(Default)]
struct Draws<'a> {
    culler: Option<ComputeCuller<'a>>,
    count: usize,
}
impl<'a> Draws<'a> {
    fn prepare(
        &mut self,
        ctx: &'a Context,
        mesh: &GpuMesh<'a>,
        ranges: &[Candidate],
    ) -> LabResult<()> {
        self.count = 0;
        if ranges.is_empty() {
            return Ok(());
        }
        let candidates = mesh.commands(ranges);
        if candidates.is_empty() {
            return Ok(());
        }
        if self
            .culler
            .as_ref()
            .is_none_or(|c| c.capacity < candidates.len())
        {
            self.culler = Some(ComputeCuller::new(
                ctx,
                candidates.len().next_power_of_two(),
            )?)
        }
        self.culler
            .as_ref()
            .unwrap()
            .input
            .write_candidates(&candidates)?;
        self.count = candidates.len();
        Ok(())
    }
    unsafe fn compute(&self, cmd: vk::CommandBuffer, planes: &PlaneSet) -> LabResult<()> {
        if self.count > 0 {
            self.culler.as_ref().unwrap().record_compute_on(
                cmd,
                planes,
                self.count as u32,
                crate::engine2::graph::Access::IndirectRead,
            )?;
        }
        Ok(())
    }
    unsafe fn draw(&self, ctx: &Context, cmd: vk::CommandBuffer, mesh: &GpuMesh<'_>) {
        if self.count == 0 {
            return;
        }
        let d = &ctx.device;
        d.cmd_bind_vertex_buffers(cmd, 0, &[mesh.vertex.handle], &[0]);
        d.cmd_bind_index_buffer(cmd, mesh.index.handle, 0, mesh.index_type());
        let max = if ctx.caps.multi_draw_indirect {
            ctx.caps.max_indirect_count.max(1) as usize
        } else {
            1
        };
        for start in (0..self.count).step_by(max) {
            d.cmd_draw_indexed_indirect(
                cmd,
                self.culler.as_ref().unwrap().output.handle,
                (start * size_of::<DrawCommand>()) as u64,
                (self.count - start).min(max) as u32,
                size_of::<DrawCommand>() as u32,
            );
        }
    }
}
pub(super) struct LayerGpu<'a> {
    uniform: Buffer<'a>,
    pipelines: [Pipeline<'a>; 2],
    glass_pipeline: Pipeline<'a>,
    opaque: Draws<'a>,
    glass: Draws<'a>,
    shadow: Draws<'a>,
    family: Family,
}
impl<'a> LayerGpu<'a> {
    pub fn new(ctx: &'a Context, bank: &Bank<'a>, target: &Target<'a>) -> LabResult<Self> {
        let uniform = Buffer::new(
            ctx,
            layout::CITY_BYTES.max(layout::WORLD_BYTES) as u64,
            vk::BufferUsageFlags::UNIFORM_BUFFER,
        )?;
        let pipelines = [Family::Summer, Family::City]
            .map(|f| Pipeline::new(ctx, f, target.pass, target.w, target.h, bank, &uniform));
        let [a, b] = pipelines;
        let glass_pipeline = Pipeline::new(
            ctx,
            Family::CityContact,
            target.pass,
            target.w,
            target.h,
            bank,
            &uniform,
        )?;
        Ok(Self {
            uniform,
            pipelines: [a?, b?],
            glass_pipeline,
            opaque: Draws::default(),
            glass: Draws::default(),
            shadow: Draws::default(),
            family: Family::Summer,
        })
    }
    pub fn prepare(
        &mut self,
        ctx: &'a Context,
        layer: &MixedInput<'_, 'a>,
        job: Option<&ReflectionJob>,
        main: bool,
        shade: vk::DescriptorImageInfo,
        mirror: vk::DescriptorImageInfo,
    ) -> LabResult<()> {
        let view = job.map_or(layer.plan.view, |j| j.view);
        self.family = view.family;
        if !matches!(self.family, Family::Summer | Family::City) {
            return Err("invalid mixed layer family".into());
        }
        self.uniform
            .write_bytes(&layer.plan.material_params(job, main).bytes)?;
        let p = &self.pipelines[usize::from(self.family == Family::City)];
        p.image(self.family, "shade", shade);
        p.image(self.family, "mirror", mirror);
        self.opaque.prepare(
            ctx,
            layer.mesh,
            job.map_or(layer.candidates, |j| j.candidates.as_slice()),
        )?;
        if main && self.family == Family::City {
            self.glass_pipeline
                .image(Family::CityContact, "shade", shade);
            self.glass_pipeline
                .image(Family::CityContact, "mirror", mirror);
            self.glass.prepare(ctx, layer.mesh, layer.glass)?;
        } else {
            self.glass.count = 0;
        }
        if main {
            self.shadow.prepare(ctx, layer.mesh, layer.shadows)?;
        } else {
            self.shadow.count = 0;
        }
        Ok(())
    }
    pub fn set_shade(&self, shade: vk::DescriptorImageInfo) {
        self.pipelines[usize::from(self.family == Family::City)].image(self.family, "shade", shade);
        if self.glass.count > 0 {
            self.glass_pipeline
                .image(Family::CityContact, "shade", shade);
        }
    }
    pub fn clear(&mut self) {
        self.opaque.count = 0;
        self.glass.count = 0;
        self.shadow.count = 0;
    }
    pub unsafe fn compute(&self, cmd: vk::CommandBuffer, view: View) -> LabResult<()> {
        let planes = PlaneSet::from_matrix(view.vp, ClipDepth::GlMinusOneToOne);
        self.opaque.compute(cmd, &planes)?;
        self.glass.compute(cmd, &planes)
    }
    pub unsafe fn compute_shadow(&self, cmd: vk::CommandBuffer, light: Mat4) -> LabResult<()> {
        self.shadow.compute(
            cmd,
            &PlaneSet::from_matrix(light, ClipDepth::GlMinusOneToOne),
        )
    }
    pub unsafe fn draw(&self, ctx: &Context, cmd: vk::CommandBuffer, mesh: &GpuMesh<'_>) {
        if self.opaque.count == 0 {
            return;
        }
        self.pipelines[usize::from(self.family == Family::City)].bind(cmd);
        self.opaque.draw(ctx, cmd, mesh);
    }
    pub unsafe fn draw_glass(&self, ctx: &Context, cmd: vk::CommandBuffer, mesh: &GpuMesh<'_>) {
        if self.glass.count == 0 {
            return;
        }
        self.glass_pipeline.bind(cmd);
        self.glass.draw(ctx, cmd, mesh);
    }
    pub unsafe fn draw_shadow(
        &self,
        ctx: &Context,
        cmd: vk::CommandBuffer,
        mesh: &GpuMesh<'_>,
        pipeline: &Pipeline<'_>,
    ) {
        if self.shadow.count == 0 {
            return;
        }
        pipeline.bind(cmd);
        self.shadow.draw(ctx, cmd, mesh);
    }
}
