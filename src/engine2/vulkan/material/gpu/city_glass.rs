//! Original Meridian glass shaders with depth test, alpha blend, no depth
//! writes. The input retains far-to-near sector ordering; frustum rejection
//! uses the same stable indirect command order as opaque geometry.
use super::*;
pub(super) struct CityGlassGpu<'a> {
    pipeline: Pipeline<'a>,
    commands: Vec<DrawCommand>,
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
            commands: vec![],
        })
    }
    pub fn prepare(
        &mut self,
        _ctx: &'a Context,
        mesh: &GpuMesh<'a>,
        ranges: &[Candidate],
        vp: Mat4,
        shade: vk::DescriptorImageInfo,
        mirror: vk::DescriptorImageInfo,
    ) -> LabResult<()> {
        self.commands = compact_mesh_commands(mesh,ranges,vp);
        if !self.commands.is_empty() {
            self.pipeline.image(Family::CityContact,"shade",shade);
            self.pipeline.image(Family::CityContact,"mirror",mirror);
        }
        Ok(())
    }
    pub unsafe fn draw(&self, ctx: &Context, cmd: vk::CommandBuffer, mesh: &GpuMesh<'_>) {
        if self.commands.is_empty() { return; }
        self.pipeline.bind(cmd);
        draw_compact(&ctx.device,cmd,mesh,&self.commands);
    }
}
