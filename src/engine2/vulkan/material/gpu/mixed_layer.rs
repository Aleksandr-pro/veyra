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
struct Draws { commands: Vec<DrawCommand> }
impl Draws {
    fn prepare(&mut self, mesh:&GpuMesh<'_>, ranges:&[Candidate], vp:Mat4) {
        self.commands = compact_meshlet_commands(mesh,ranges,vp);
    }
    unsafe fn draw(&self, ctx:&Context, cmd:vk::CommandBuffer, mesh:&GpuMesh<'_>) {
        draw_compact(&ctx.device,cmd,mesh,&self.commands);
    }
}
pub(super) struct LayerGpu<'a> {
    uniform: Buffer<'a>,
    pipelines: [Pipeline<'a>; 2],
    glass_pipeline: Pipeline<'a>,
    opaque: Draws,
    glass: Draws,
    shadow: Draws,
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
        _ctx: &'a Context,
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
            layer.mesh,
            job.map_or(layer.candidates, |j| j.candidates.as_slice()),
            view.vp,
        );
        if main && self.family == Family::City {
            self.glass_pipeline
                .image(Family::CityContact, "shade", shade);
            self.glass_pipeline
                .image(Family::CityContact, "mirror", mirror);
            self.glass.prepare(layer.mesh, layer.glass, view.vp);
        } else {
            self.glass.commands.clear();
        }
        if main {
            self.shadow.prepare(layer.mesh, layer.shadows, layer.plan.light.light);
        } else {
            self.shadow.commands.clear();
        }
        Ok(())
    }
    pub fn set_shade(&self, shade: vk::DescriptorImageInfo) {
        self.pipelines[usize::from(self.family == Family::City)].image(self.family, "shade", shade);
        if !self.glass.commands.is_empty() {
            self.glass_pipeline
                .image(Family::CityContact, "shade", shade);
        }
    }
    pub fn clear(&mut self) {
        self.opaque.commands.clear();
        self.glass.commands.clear();
        self.shadow.commands.clear();
    }
    pub unsafe fn draw(&self, ctx: &Context, cmd: vk::CommandBuffer, mesh: &GpuMesh<'_>) {
        if self.opaque.commands.is_empty() {
            return;
        }
        self.pipelines[usize::from(self.family == Family::City)].bind(cmd);
        self.opaque.draw(ctx, cmd, mesh);
    }
    pub unsafe fn draw_glass(&self, ctx: &Context, cmd: vk::CommandBuffer, mesh: &GpuMesh<'_>) {
        if self.glass.commands.is_empty() {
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
        if self.shadow.commands.is_empty() {
            return;
        }
        pipeline.bind(cmd);
        self.shadow.draw(ctx, cmd, mesh);
    }
}
