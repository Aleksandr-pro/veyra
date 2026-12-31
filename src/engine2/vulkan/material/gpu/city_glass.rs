//! Original Meridian glass shaders with depth test, alpha blend, no depth
//! writes. The input retains far-to-near sector ordering; frustum rejection
//! uses the same stable indirect command order as opaque geometry.
use super::*;
pub(super) struct CityGlassGpu<'a> {
    pipeline: Pipeline<'a>,
    culler: Option<ComputeCuller<'a>>,
    count: usize,
}
impl<'a> CityGlassGpu<'a> {
    pub fn new(
        ctx: &'a Context,
        target: &Target<'a>,
        bank: &Bank<'a>,
        uniform: &Buffer<'a>,
    ) -> LabResult<Self> {
        // CityContact is the same original Meridian vertex/fragment shader
        // and source-alpha/no-depth-write state, also suitable for glazing.
        let pipeline = Pipeline::new(
            ctx,
            Family::CityContact,
            target.pass,
            target.w,
            target.h,
            bank,
            uniform,
        )?;
        Ok(Self {
            pipeline,
            culler: None,
            count: 0,
        })
    }
    pub fn prepare(
        &mut self,
        ctx: &'a Context,
        mesh: &GpuMesh<'a>,
        ranges: &[Candidate],
        shade: vk::DescriptorImageInfo,
        mirror: vk::DescriptorImageInfo,
    ) -> LabResult<()> {
        self.count = 0;
        if ranges.is_empty() {
            return Ok(());
        }
        let commands = mesh.commands(ranges);
        if commands.is_empty() {
            return Ok(());
        }
        self.pipeline.image(Family::CityContact, "shade", shade);
        self.pipeline.image(Family::CityContact, "mirror", mirror);
        if self
            .culler
            .as_ref()
            .is_none_or(|c| c.capacity < commands.len())
        {
            self.culler = Some(ComputeCuller::new(ctx, commands.len().next_power_of_two())?);
        }
        self.culler
            .as_ref()
            .unwrap()
            .input
            .write_candidates(&commands)?;
        self.count = commands.len();
        Ok(())
    }
    pub unsafe fn compute(&self, cmd: vk::CommandBuffer, planes: &PlaneSet) -> LabResult<()> {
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
    pub unsafe fn draw(&self, ctx: &Context, cmd: vk::CommandBuffer, mesh: &GpuMesh<'_>) {
        if self.count == 0 {
            return;
        }
        self.pipeline.bind(cmd);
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
