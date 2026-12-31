//! Exact source four-bay animated garage doors. Small host-visible vertex
//! stream updated only when the existing gate animation changes, then reused
//! across main world, reflections and the dynamic shadow overlay.
use super::*;
fn source_vertices(open: f32) -> Vec<Vertex> {
    // GLES flat material uses last provoking vertex, Vulkan uses first.
    let source = crate::garage::doors(open);
    source
        .0
        .chunks_exact(3)
        .flat_map(|t| [t[2], t[0], t[1]])
        .collect()
}
pub(super) struct DoorGpu<'a> {
    depth: Pipeline<'a>,
    vertices: Buffer<'a>,
    count: u32,
    open: Option<f32>,
    visible: bool,
}
impl<'a> DoorGpu<'a> {
    pub fn new(
        ctx: &'a Context,
        pass: vk::RenderPass,
        bank: &Bank<'a>,
        uniform: &Buffer<'a>,
    ) -> LabResult<Self> {
        let size = source_vertices(0.).len() * size_of::<Vertex>();
        let vertices = Buffer::new(
            ctx,
            size.max(20) as u64,
            vk::BufferUsageFlags::VERTEX_BUFFER,
        )?;
        let depth = Pipeline::new(
            ctx,
            Family::Depth,
            pass,
            bank.images["shade"].w,
            bank.images["shade"].h,
            bank,
            uniform,
        )?;
        Ok(Self {
            depth,
            vertices,
            count: 0,
            open: None,
            visible: false,
        })
    }
    pub fn prepare(&mut self, ctx: &'a Context, open: f32, eye: Vec3) -> LabResult<()> {
        self.visible = eye.distance(crate::road::lift(
            crate::garage::CENTER,
            crate::garage::floor(),
        )) < 530.;
        if !self.visible {
            return Ok(());
        }
        let open = open.clamp(0., 1.);
        let changed = self.open.is_none_or(|old| {
            (old - open).abs() > 0.006 || (open == 0. || open == 1.) && old != open
        });
        if !changed {
            return Ok(());
        }
        let v = source_vertices(open);
        let bytes = vertex_bytes(&v);
        if !bytes.is_empty() {
            if bytes.len() as u64 > self.vertices.size {
                self.vertices = Buffer::new(
                    ctx,
                    bytes.len().next_power_of_two() as u64,
                    vk::BufferUsageFlags::VERTEX_BUFFER,
                )?;
            }
            self.vertices.write_bytes(bytes)?;
        }
        self.count = u32::try_from(v.len()).map_err(err)?;
        self.open = Some(open);
        Ok(())
    }
    pub fn visible(&self) -> bool {
        self.visible && self.count != 0
    }
    pub unsafe fn draw(&self, ctx: &Context, cmd: vk::CommandBuffer) {
        if !self.visible() {
            return;
        }
        ctx.device
            .cmd_bind_vertex_buffers(cmd, 0, &[self.vertices.handle], &[0]);
        ctx.device.cmd_draw(cmd, self.count, 1, 0, 0);
    }
    pub unsafe fn draw_shadow(&self, ctx: &Context, cmd: vk::CommandBuffer) {
        if !self.visible() {
            return;
        }
        self.depth.bind(cmd);
        self.draw(ctx, cmd);
    }
}
#[test]
fn door_source_is_exact_and_retracts() {
    let closed = source_vertices(0.);
    let partial = source_vertices(0.5);
    assert!(!closed.is_empty() && !partial.is_empty() && partial.len() < closed.len());
    assert!(source_vertices(1.).is_empty());
    for (a, b) in crate::garage::doors(0.)
        .0
        .chunks_exact(3)
        .zip(closed.chunks_exact(3))
    {
        assert_eq!(a[2].p, b[0].p);
        assert_eq!(a[0].p, b[1].p);
        assert_eq!(a[1].p, b[2].p);
        assert_eq!(a[2].c, b[0].c);
    }
}
