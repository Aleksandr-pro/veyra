//! Persistent device-local actor geometry, aligned dynamic uniform arena and
//! a merged depth map. Static depth is copied exactly on GPU; the dynamic
//! casters are depth tested into that copy and never invalidate the cache.
use super::*;
const MAX_DRAWS: usize = 1024;
const COLOR_FAMILIES: [Family; 5] = [
    Family::Summer,
    Family::Winter,
    Family::Suv,
    Family::City,
    Family::CityContact,
];
fn color_index(f: Family) -> usize {
    COLOR_FAMILIES
        .iter()
        .position(|&x| x == f)
        .expect("actor color family")
}
struct DrawRecord {
    mesh: usize,
    family: Family,
    instances: u32,
    offset: u32,
}
struct ActorMesh<'a> {
    gpu: GpuMesh<'a>,
    commands: Vec<Candidate>,
}
pub(super) struct ActorGpu<'a> {
    ctx: &'a Context,
    meshes: Vec<ActorMesh<'a>>,
    arena: Buffer<'a>,
    stride: usize,
    color: Vec<Vec<Pipeline<'a>>>,
    depth: Vec<Pipeline<'a>>,
    merged_target: ShadowTarget<'a>,
    merged: Image<'a>,
    records: [Vec<DrawRecord>; 4],
    casters: Vec<DrawRecord>,
}
impl<'a> ActorGpu<'a> {
    pub(super) fn new(
        ctx: &'a Context,
        upload: &mut Upload<'a>,
        bank: &Bank<'a>,
        target: &Target<'a>,
        surfaces: &SurfaceGpu<'a>,
        geometry: &ActorGeometry,
    ) -> LabResult<Self> {
        for refresh in [false, true] {
            for dynamic in [false, true] {
                crate::engine2::graph::vehicle_shadow_graph(refresh, dynamic)
                    .compile()
                    .map_err(|e| format!("actor shadow graph: {e:?}"))?;
            }
        }
        let align = unsafe {
            ctx.owner
                .instance
                .get_physical_device_properties(ctx.physical)
                .limits
                .min_uniform_buffer_offset_alignment
        }
        .max(1) as usize;
        let max = [
            layout::WORLD_BYTES,
            layout::CITY_BYTES,
            layout::SUV_BYTES,
            layout::ACTOR_DEPTH_BYTES,
            layout::TRAFFIC_DEPTH_BYTES,
        ]
        .into_iter()
        .max()
        .unwrap();
        let stride = max.div_ceil(align) * align;
        let arena = Buffer::new(
            ctx,
            (stride * MAX_DRAWS) as u64,
            vk::BufferUsageFlags::UNIFORM_BUFFER,
        )?;
        let mut meshes = Vec::new();
        for g in &geometry.meshes {
            let gpu = GpuMesh::upload(ctx, upload, g)?;
            let commands = gpu.commands(&[Candidate::new(
                Vec3::splat(-10000.),
                Vec3::splat(10000.),
                g.indices.len() as u32,
                0,
            )]);
            meshes.push(ActorMesh { gpu, commands });
        }
        let mut color = vec![];
        for t in std::iter::once(target)
            .chain(ReflectionKind::ALL.into_iter().map(|k| surfaces.target(k)))
        {
            let ps = COLOR_FAMILIES
                .into_iter()
                .map(|f| Pipeline::dynamic(ctx, f, t.pass, t.w, t.h, bank, &arena))
                .collect::<LabResult<Vec<_>>>()?;
            color.push(ps);
        }
        let merged = Image::shadow(ctx, bank.images["shade"].w)?;
        if merged.format != bank.images["shade"].format {
            return Err("static and dynamic depth formats differ".into());
        }
        let merged_target = ShadowTarget::for_image(ctx, &merged, true)?;
        let depth = [Family::ActorDepth, Family::TrafficDepth]
            .into_iter()
            .map(|f| {
                Pipeline::dynamic(ctx, f, merged_target.pass, merged.w, merged.h, bank, &arena)
            })
            .collect::<LabResult<Vec<_>>>()?;
        println!("Actor GPU {} original meshes, {} geometry bytes, uniform stride {}, {} depth-overlay bytes",meshes.len(),meshes.iter().map(|m|m.gpu.bytes).sum::<usize>(),stride,merged.allocation_bytes);
        Ok(Self {
            ctx,
            meshes,
            arena,
            stride,
            color,
            depth,
            merged_target,
            merged,
            records: std::array::from_fn(|_| vec![]),
            casters: vec![],
        })
    }
    pub(super) fn prepare_shadow_resize(&self,ctx:&'a Context,size:u32)->LabResult<(ShadowTarget<'a>,Image<'a>)>{
        let image=Image::shadow(ctx,size)?;
        if image.format!=self.merged.format{return Err("incompatible merged shadow format".into());}
        Ok((ShadowTarget::for_image(ctx,&image,true)?,image))
    }
    pub(super) fn install_shadow_resize(&mut self,(target,image):(ShadowTarget<'a>,Image<'a>)){
        // Framebuffer is retired before its image view.
        self.merged_target=target;
        self.merged=image;
    }
    #[cfg(target_os="linux")]
    pub(super) fn geometry_signature(&self)->u64{
        use ash::vk::Handle;
        self.meshes.iter().fold(0u64,|sum,m|sum.wrapping_add(m.gpu.vertex.handle.as_raw()).wrapping_add(m.gpu.index.handle.as_raw()))
    }
    #[cfg(target_os="linux")]
    pub(super) fn shadow_bytes(&self)->u64{self.merged.allocation_bytes}
    pub(super) fn shadow_desc(&self) -> vk::DescriptorImageInfo {
        vk::DescriptorImageInfo::default()
            .sampler(self.merged.sampler)
            .image_view(self.merged.view)
            .image_layout(vk::ImageLayout::DEPTH_STENCIL_READ_ONLY_OPTIMAL)
    }
    pub(super) fn prepare(
        &mut self,
        passes: &ActorPasses,
        dynamic: bool,
        bank: &Bank<'a>,
        plan: &FramePlan,
        surfaces: &SurfaceGpu<'a>,
    ) -> LabResult<()> {
        let shade = if dynamic {
            self.shadow_desc()
        } else {
            bank.desc("shade")
        };
        for (i, ps) in self.color.iter().enumerate() {
            for (&f, p) in COLOR_FAMILIES.iter().zip(ps) {
                p.image(f, "shade", shade);
                if f == Family::Suv {
                    p.image(f, "winterSky", bank.desc("winterPanorama"));
                }
                if matches!(
                    f,
                    Family::City | Family::CityContact | Family::Summer | Family::Winter
                ) {
                    let desc = if i == 0 && plan.job(ReflectionKind::Road).is_some() {
                        surfaces.desc(ReflectionKind::Road)
                    } else {
                        bank.desc("mirror")
                    };
                    p.image(f, "mirror", desc);
                }
            }
        }
        let total = passes.main.len()
            + passes.reflected.iter().map(Vec::len).sum::<usize>()
            + if dynamic { passes.depth.len() } else { 0 };
        if total > MAX_DRAWS {
            return Err(format!("actor uniform arena capacity {total}>{MAX_DRAWS}"));
        }
        let mut bytes = vec![0u8; self.stride * total.max(1)];
        let mut offset = 0usize;
        let mut fill = |source: &[ActorDraw], records: &mut Vec<DrawRecord>| {
            records.clear();
            for draw in source {
                let p = &draw.params.bytes;
                bytes[offset..offset + p.len()].copy_from_slice(p);
                records.push(DrawRecord {
                    mesh: draw.mesh,
                    family: draw.params.family,
                    instances: draw.instances,
                    offset: offset as u32,
                });
                offset += self.stride;
            }
        };
        fill(&passes.main, &mut self.records[0]);
        for i in 0..3 {
            fill(&passes.reflected[i], &mut self.records[i + 1]);
        }
        fill(if dynamic { &passes.depth } else { &[] }, &mut self.casters);
        self.arena.write_bytes(&bytes)
    }
    unsafe fn draw(&self, cmd: vk::CommandBuffer, pipeline: &Pipeline<'_>, r: &DrawRecord) {
        let d = &self.ctx.device;
        let mesh = &self.meshes[r.mesh];
        pipeline.bind_dynamic(cmd, r.offset);
        d.cmd_bind_vertex_buffers(cmd, 0, &[mesh.gpu.vertex.handle], &[0]);
        d.cmd_bind_index_buffer(cmd, mesh.gpu.index.handle, 0, mesh.gpu.index_type());
        for c in &mesh.commands {
            d.cmd_draw_indexed(
                cmd,
                c.index_count,
                r.instances,
                c.first_index,
                c.vertex_offset,
                0,
            );
        }
    }
    pub(super) unsafe fn record_color(
        &self,
        cmd: vk::CommandBuffer,
        index: usize,
    ) -> LabResult<()> {
        for r in &self.records[index] {
            self.draw(cmd, &self.color[index][color_index(r.family)], r);
        }
        Ok(())
    }
    pub(super) fn shadow_pass(&self) -> vk::RenderPass {
        self.merged_target.pass
    }
    pub(super) unsafe fn record_shadow(
        &self,
        cmd: vk::CommandBuffer,
        static_map: &Image<'_>,
        grass: Option<&GrassGpu<'a>>,
        doors: Option<&DoorGpu<'a>>,
    ) -> LabResult<()> {
        use vk::{AccessFlags as A, ImageLayout as L, PipelineStageFlags as S};
        let d = &self.ctx.device;
        // Preserve the already rendered static map bit-for-bit and restore its
        // original sampling layout, irrespective of the dynamic caster count.
        static_map.barrier(
            cmd,
            0,
            1,
            L::DEPTH_STENCIL_READ_ONLY_OPTIMAL,
            L::TRANSFER_SRC_OPTIMAL,
            S::EARLY_FRAGMENT_TESTS | S::LATE_FRAGMENT_TESTS | S::FRAGMENT_SHADER,
            S::TRANSFER,
            A::DEPTH_STENCIL_ATTACHMENT_WRITE | A::SHADER_READ,
            A::TRANSFER_READ,
        );
        self.merged.barrier(
            cmd,
            0,
            1,
            L::UNDEFINED,
            L::TRANSFER_DST_OPTIMAL,
            S::ALL_COMMANDS,
            S::TRANSFER,
            A::MEMORY_READ | A::MEMORY_WRITE,
            A::TRANSFER_WRITE,
        );
        let copy = [vk::ImageCopy::default()
            .src_subresource(static_map.levels(0))
            .dst_subresource(self.merged.levels(0))
            .extent(vk::Extent3D {
                width: self.merged.w,
                height: self.merged.h,
                depth: 1,
            })];
        d.cmd_copy_image(
            cmd,
            static_map.image,
            L::TRANSFER_SRC_OPTIMAL,
            self.merged.image,
            L::TRANSFER_DST_OPTIMAL,
            &copy,
        );
        static_map.barrier(
            cmd,
            0,
            1,
            L::TRANSFER_SRC_OPTIMAL,
            L::DEPTH_STENCIL_READ_ONLY_OPTIMAL,
            S::TRANSFER,
            S::FRAGMENT_SHADER,
            A::TRANSFER_READ,
            A::SHADER_READ,
        );
        self.merged.barrier(
            cmd,
            0,
            1,
            L::TRANSFER_DST_OPTIMAL,
            L::DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
            S::TRANSFER,
            S::EARLY_FRAGMENT_TESTS | S::LATE_FRAGMENT_TESTS,
            A::TRANSFER_WRITE,
            A::DEPTH_STENCIL_ATTACHMENT_READ | A::DEPTH_STENCIL_ATTACHMENT_WRITE,
        );
        d.cmd_begin_render_pass(
            cmd,
            &vk::RenderPassBeginInfo::default()
                .render_pass(self.merged_target.pass)
                .framebuffer(self.merged_target.fb)
                .render_area(vk::Rect2D {
                    offset: vk::Offset2D { x: 0, y: 0 },
                    extent: vk::Extent2D {
                        width: self.merged.w,
                        height: self.merged.h,
                    },
                }),
            vk::SubpassContents::INLINE,
        );
        pass_extent(d,cmd,self.merged.w,self.merged.h);
        for r in &self.casters {
            let i = usize::from(r.family == Family::TrafficDepth);
            self.draw(cmd, &self.depth[i], r);
        }
        if let Some(doors) = doors {
            doors.draw_shadow(self.ctx, cmd);
        }
        if let Some(grass) = grass {
            grass.record_depth(cmd);
        }
        d.cmd_end_render_pass(cmd);
        Ok(())
    }
}
