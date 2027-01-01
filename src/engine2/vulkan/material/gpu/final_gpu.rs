//! GPU-only final composition between the real scene and final readback or
//! later swapchain presentation. No intermediate CPU image processing.
use super::*;
pub(super) struct ColorTarget<'a> {
    d: &'a Device,
    pub(super) color: Image<'a>,
    pass: vk::RenderPass,
    fb: vk::Framebuffer,
    pub(super) w: u32,
    pub(super) h: u32,
}
impl Drop for ColorTarget<'_> {
    fn drop(&mut self) {
        unsafe {
            self.d.destroy_framebuffer(self.fb, None);
            self.d.destroy_render_pass(self.pass, None);
        }
    }
}
impl<'a> ColorTarget<'a> {
    fn new(ctx: &'a Context, w: u32, h: u32, sampled: bool) -> LabResult<Self> {
        use vk::{AccessFlags as A, ImageLayout as L, PipelineStageFlags as S};
        let mut color = Image::new(
            ctx,
            w,
            h,
            1,
            1,
            false,
            vk::Format::R8G8B8A8_UNORM,
            vk::ImageAspectFlags::COLOR,
            vk::ImageUsageFlags::COLOR_ATTACHMENT
                | vk::ImageUsageFlags::SAMPLED
                | if sampled {
                    vk::ImageUsageFlags::empty()
                } else {
                    vk::ImageUsageFlags::TRANSFER_SRC
                },
        )?;
        let d = &ctx.device;
        {
            color.sampler = unsafe {
                d.create_sampler(
                    &vk::SamplerCreateInfo::default()
                        .mag_filter(vk::Filter::LINEAR)
                        .min_filter(vk::Filter::LINEAR)
                        .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                        .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE),
                    None,
                )
                .map_err(err)?
            };
        }
        let mut t = Self {
            d,
            color,
            pass: vk::RenderPass::null(),
            fb: vk::Framebuffer::null(),
            w,
            h,
        };
        unsafe {
            let a = [vk::AttachmentDescription::default()
                .format(t.color.format)
                .samples(vk::SampleCountFlags::TYPE_1)
                .load_op(vk::AttachmentLoadOp::DONT_CARE)
                .store_op(vk::AttachmentStoreOp::STORE)
                .initial_layout(L::UNDEFINED)
                .final_layout(if sampled {
                    L::SHADER_READ_ONLY_OPTIMAL
                } else {
                    L::TRANSFER_SRC_OPTIMAL
                })];
            let r = [vk::AttachmentReference {
                attachment: 0,
                layout: L::COLOR_ATTACHMENT_OPTIMAL,
            }];
            let sub = [vk::SubpassDescription::default()
                .pipeline_bind_point(vk::PipelineBindPoint::GRAPHICS)
                .color_attachments(&r)];
            let deps = [
                vk::SubpassDependency::default()
                    .src_subpass(vk::SUBPASS_EXTERNAL)
                    .dst_subpass(0)
                    .src_stage_mask(if sampled {
                        S::FRAGMENT_SHADER
                    } else {
                        S::TRANSFER | S::FRAGMENT_SHADER
                    })
                    .dst_stage_mask(S::COLOR_ATTACHMENT_OUTPUT)
                    .src_access_mask(if sampled {
                        A::SHADER_READ
                    } else {
                        A::TRANSFER_READ | A::SHADER_READ
                    })
                    .dst_access_mask(A::COLOR_ATTACHMENT_WRITE),
                vk::SubpassDependency::default()
                    .src_subpass(0)
                    .dst_subpass(vk::SUBPASS_EXTERNAL)
                    .src_stage_mask(S::COLOR_ATTACHMENT_OUTPUT)
                    .dst_stage_mask(if sampled {
                        S::FRAGMENT_SHADER
                    } else {
                        S::TRANSFER
                    })
                    .src_access_mask(A::COLOR_ATTACHMENT_WRITE)
                    .dst_access_mask(if sampled {
                        A::SHADER_READ
                    } else {
                        A::TRANSFER_READ
                    }),
            ];
            t.pass = d
                .create_render_pass(
                    &vk::RenderPassCreateInfo::default()
                        .attachments(&a)
                        .subpasses(&sub)
                        .dependencies(&deps),
                    None,
                )
                .map_err(err)?;
            t.fb = d
                .create_framebuffer(
                    &vk::FramebufferCreateInfo::default()
                        .render_pass(t.pass)
                        .attachments(&[t.color.view])
                        .width(w)
                        .height(h)
                        .layers(1),
                    None,
                )
                .map_err(err)?;
        }
        Ok(t)
    }
    pub(super) fn desc(&self) -> vk::DescriptorImageInfo {
        vk::DescriptorImageInfo::default()
            .sampler(self.color.sampler)
            .image_view(self.color.view)
            .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
    }
    unsafe fn begin(&self, cmd: vk::CommandBuffer) {
        self.d.cmd_begin_render_pass(
            cmd,
            &vk::RenderPassBeginInfo::default()
                .render_pass(self.pass)
                .framebuffer(self.fb)
                .render_area(vk::Rect2D {
                    offset: vk::Offset2D { x: 0, y: 0 },
                    extent: vk::Extent2D {
                        width: self.w,
                        height: self.h,
                    },
                }),
            vk::SubpassContents::INLINE,
        );
        pass_extent(self.d,cmd,self.w,self.h);
    }
}
pub(super) struct FinalResize<'a>{
    ao:Option<[ColorTarget<'a>;2]>,
    output:Option<ColorTarget<'a>>,
}
pub(super) struct FinalGpu<'a> {
    ao_pipelines: [Pipeline<'a>; 2],
    resolves: [Pipeline<'a>; 3],
    hud_pipeline: Pipeline<'a>,
    ao_uniform: Buffer<'a>,
    resolve_uniform: Buffer<'a>,
    hud_uniform: Buffer<'a>,
    vertices: Buffer<'a>,
    ao_targets: [ColorTarget<'a>; 2],
    ao_index: usize,
    pub(super) output: ColorTarget<'a>,
    prepared: bool,
    use_ao: bool,
    family: Family,
    hud_count: u32,
}
impl<'a> FinalGpu<'a> {
    pub(super) fn new(
        ctx: &'a Context,
        bank: &Bank<'a>,
        scene: &Target<'a>,
        display: (u32, u32),
    ) -> LabResult<Self> {
        // Diagnostic Ultra matches the existing half-resolution AO path.
        // Runtime resolution/tier will select dynamic sizes when wired to WSI.
        let ao_targets = [
            ColorTarget::new(ctx, (scene.w / 2).max(1), (scene.h / 2).max(1), true)?,
            ColorTarget::new(ctx, (scene.w / 3).max(1), (scene.h / 3).max(1), true)?,
        ];
        let output = ColorTarget::new(ctx, display.0, display.1, false)?;
        let ao_uniform = Buffer::new(
            ctx,
            layout::FINAL_AO_BYTES as u64,
            vk::BufferUsageFlags::UNIFORM_BUFFER,
        )?;
        let resolve_uniform = Buffer::new(
            ctx,
            layout::FINAL_WINTER_BYTES
                .max(layout::FINAL_SUMMER_BYTES)
                .max(layout::FINAL_COPY_BYTES) as u64,
            vk::BufferUsageFlags::UNIFORM_BUFFER,
        )?;
        let hud_uniform = Buffer::new(
            ctx,
            layout::HUD_BYTES as u64,
            vk::BufferUsageFlags::UNIFORM_BUFFER,
        )?;
        let ao_pipelines = ao_targets
            .iter()
            .map(|t| Pipeline::new(ctx, Family::FinalAo, t.pass, t.w, t.h, bank, &ao_uniform))
            .collect::<LabResult<Vec<_>>>()?;
        let ao_pipelines: [Pipeline<'a>; 2] =
            ao_pipelines.try_into().map_err(|_| "missing AO pipeline")?;
        let families = [Family::FinalCopy, Family::FinalSummer, Family::FinalWinter];
        let resolves = families
            .into_iter()
            .map(|f| {
                Pipeline::new(
                    ctx,
                    f,
                    output.pass,
                    output.w,
                    output.h,
                    bank,
                    &resolve_uniform,
                )
            })
            .collect::<LabResult<Vec<_>>>()?
            .try_into()
            .map_err(|_| "missing final pipeline")?;
        let hud_pipeline = Pipeline::new(
            ctx,
            Family::Hud,
            output.pass,
            output.w,
            output.h,
            bank,
            &hud_uniform,
        )?;
        let depth = vk::DescriptorImageInfo::default()
            .sampler(scene.depth.sampler)
            .image_view(scene.depth.view)
            .image_layout(vk::ImageLayout::DEPTH_STENCIL_READ_ONLY_OPTIMAL);
        for p in &ao_pipelines {
            p.image(Family::FinalAo, "sceneDepth", depth);
        }
        let resolves: [Pipeline<'a>; 3] = resolves;
        for (f, p) in families.into_iter().zip(resolves.iter()) {
            p.image(f, "scene", scene.desc());
        }
        resolves[2].image(Family::FinalWinter, "sceneDepth", depth);
        resolves[2].image(
            Family::FinalWinter,
            "ambientOcclusion",
            ao_targets[0].desc(),
        );
        hud_pipeline.image(Family::Hud, "scenePreview", scene.desc());
        let vertices = Buffer::new(ctx, 262144, vk::BufferUsageFlags::VERTEX_BUFFER)?;
        println!(
            "FINAL_GPU AO={:?} output={}x{} extra_color_allocation={}",
            ao_targets.iter().map(|t| (t.w, t.h)).collect::<Vec<_>>(),
            output.w,
            output.h,
            ao_targets
                .iter()
                .map(|t| t.color.allocation_bytes)
                .sum::<u64>()
                + output.color.allocation_bytes
        );
        Ok(Self {
            ao_pipelines,
            resolves,
            hud_pipeline,
            ao_uniform,
            resolve_uniform,
            hud_uniform,
            vertices,
            ao_targets,
            ao_index: 0,
            output,
            prepared: false,
            use_ao: false,
            family: Family::FinalCopy,
            hud_count: 0,
        })
    }
    pub(super) fn prepare_resize(&self,ctx:&'a Context,scene:&Target<'a>,display:(u32,u32))->LabResult<FinalResize<'a>>{
        let sizes=[((scene.w/2).max(1),(scene.h/2).max(1)),((scene.w/3).max(1),(scene.h/3).max(1))];
        let ao=if self.ao_targets.iter().zip(sizes).any(|(a,s)|(a.w,a.h)!=s){
            Some([ColorTarget::new(ctx,sizes[0].0,sizes[0].1,true)?,ColorTarget::new(ctx,sizes[1].0,sizes[1].1,true)?])
        }else{None};
        let output=if (self.output.w,self.output.h)!=display{Some(ColorTarget::new(ctx,display.0,display.1,false)?)}else{None};
        Ok(FinalResize{ao,output})
    }
    pub(super) fn install_resize(&mut self,scene:&Target<'a>,resize:FinalResize<'a>){
        let depth=vk::DescriptorImageInfo::default().sampler(scene.depth.sampler).image_view(scene.depth.view).image_layout(vk::ImageLayout::DEPTH_STENCIL_READ_ONLY_OPTIMAL);
        for p in &self.ao_pipelines{p.image(Family::FinalAo,"sceneDepth",depth);}
        for (f,p) in [Family::FinalCopy,Family::FinalSummer,Family::FinalWinter].into_iter().zip(&self.resolves){p.image(f,"scene",scene.desc());}
        self.resolves[2].image(Family::FinalWinter,"sceneDepth",depth);
        self.hud_pipeline.image(Family::Hud,"scenePreview",scene.desc());
        if let Some(ao)=resize.ao {
            self.resolves[2].image(Family::FinalWinter,"ambientOcclusion",ao[self.ao_index].desc());
            self.ao_targets=ao;
        }
        if let Some(output)=resize.output{self.output=output;}
        self.prepared=false;
    }
    #[cfg(target_os="linux")]
    pub(super) fn attachment_bytes(&self)->u64{
        self.output.color.allocation_bytes+self.ao_targets.iter().map(|t|t.color.allocation_bytes).sum::<u64>()
    }
    pub(super) fn prepare(&mut self, ctx: &'a Context, frame: &FinalFrame) -> LabResult<()> {
        graph(frame.use_ao, frame.draw_hud, true)
            .compile()
            .map_err(err)?;
        self.ao_uniform.write_bytes(&frame.ao.bytes)?;
        self.resolve_uniform.write_bytes(&frame.resolve.bytes)?;
        self.hud_uniform.write_bytes(&frame.hud.bytes)?;
        self.use_ao = frame.use_ao;
        self.family = frame.resolve.family;
        self.ao_index = usize::from(frame.ao_div == 3);
        if frame.use_ao {
            self.resolves[2].image(
                Family::FinalWinter,
                "ambientOcclusion",
                self.ao_targets[self.ao_index].desc(),
            );
        }
        self.hud_count = if frame.draw_hud {
            frame.vertices.len().try_into().map_err(err)?
        } else {
            0
        };
        if self.hud_count > 300000 {
            return Err("HUD vertex budget exceeded".into());
        }
        if self.hud_count > 0 {
            let size = std::mem::size_of_val(frame.vertices.as_slice());
            if size as u64 > self.vertices.size {
                self.vertices = Buffer::new(
                    ctx,
                    size.next_power_of_two() as u64,
                    vk::BufferUsageFlags::VERTEX_BUFFER,
                )?;
            }
            let bytes =
                unsafe { std::slice::from_raw_parts(frame.vertices.as_ptr().cast::<u8>(), size) };
            self.vertices.write_bytes(bytes)?;
        }
        self.prepared = true;
        Ok(())
    }
    pub(super) unsafe fn record(&self, cmd: vk::CommandBuffer) -> LabResult<()> {
        if !self.prepared {
            return Err("missing final frame parameters".into());
        }
        let d = self.output.d;
        if self.use_ao {
            self.ao_targets[self.ao_index].begin(cmd);
            self.ao_pipelines[self.ao_index].bind(cmd);
            d.cmd_draw(cmd, 3, 1, 0, 0);
            d.cmd_end_render_pass(cmd);
        }
        self.output.begin(cmd);
        let i = match self.family {
            Family::FinalCopy => 0,
            Family::FinalSummer => 1,
            Family::FinalWinter => 2,
            _ => return Err("invalid final resolve".into()),
        };
        self.resolves[i].bind(cmd);
        d.cmd_draw(cmd, 3, 1, 0, 0);
        if self.hud_count > 0 {
            self.hud_pipeline.bind(cmd);
            d.cmd_bind_vertex_buffers(cmd, 0, &[self.vertices.handle], &[0]);
            d.cmd_draw(cmd, self.hud_count, 1, 0, 0);
        }
        d.cmd_end_render_pass(cmd);
        Ok(())
    }
}

// Display handoff resources are created once per swapchain generation and
// retained while any frame might reference them. The image is sampled by
// the same GPU/command buffer; no intermediate copy or CPU framebuffer.
pub(in crate::engine2::vulkan::material) struct DisplayGpu<'a> {
    pipeline: Option<Pipeline<'a>>,
    uniform: Buffer<'a>,
    generation: u64,
    source_view:vk::ImageView,
}
impl<'a> DisplayGpu<'a> {
    pub(super) fn new(ctx: &'a Context) -> LabResult<Self> {
        Ok(Self {
            pipeline: None,
            uniform: Buffer::new(
                ctx,
                layout::DISPLAY_BYTES as u64,
                vk::BufferUsageFlags::UNIFORM_BUFFER,
            )?,
            generation: 0,
            source_view:vk::ImageView::null(),
        })
    }
    pub(super) unsafe fn record(
        &mut self,
        ctx: &'a Context,
        bank: &Bank<'a>,
        source: &ColorTarget<'a>,
        frame: super::super::super::wsi::FrameTarget,
    ) -> LabResult<()> {
        let d = &ctx.device;
        let cmd = frame.command;
        let rebuild=self.generation!=frame.generation||self.pipeline.is_none();
        let changed_source=self.source_view!=source.color.view;
        if rebuild||changed_source{
            let mut params = Params::new(Family::Display);
            let srgb = matches!(
                frame.format.format,
                vk::Format::R8G8B8A8_SRGB | vk::Format::B8G8R8A8_SRGB
            );
            params.vec(
                "displayInfo",
                Vec4::new(
                    source.w as f32 / source.h as f32,
                    frame.display_extent.width as f32 / frame.display_extent.height as f32,
                    srgb as u8 as f32,
                    frame.rotation as f32,
                ),
            );
            self.uniform.write_bytes(&params.bytes)?;
            if rebuild{
                self.pipeline=Some(Pipeline::new(ctx,Family::Display,frame.render_pass,frame.extent.width,frame.extent.height,bank,&self.uniform)?);
                self.generation=frame.generation;
            }
            // Rebind only when the actual output image changes, even if WSI
            // generation has not changed yet. Quality-only taps keep output.
            self.pipeline.as_ref().unwrap().image(Family::Display,"scene",source.desc());
            self.source_view=source.color.view;
        }
        let clear = [vk::ClearValue {
            color: vk::ClearColorValue {
                float32: [0., 0., 0., 1.],
            },
        }];
        d.cmd_begin_render_pass(
            cmd,
            &vk::RenderPassBeginInfo::default()
                .render_pass(frame.render_pass)
                .framebuffer(frame.framebuffer)
                .render_area(vk::Rect2D {
                    offset: vk::Offset2D { x: 0, y: 0 },
                    extent: frame.extent,
                })
                .clear_values(&clear),
            vk::SubpassContents::INLINE,
        );
        pass_extent(d,cmd,frame.extent.width,frame.extent.height);
        self.pipeline.as_ref().unwrap().bind(cmd);
        d.cmd_draw(cmd, 3, 1, 0, 0);
        d.cmd_end_render_pass(cmd);
        Ok(())
    }
}

/// Exercise the production display SPIR-V using an asymmetric, non-square
/// image. This catches a swapped rotation direction, incorrect aspect ratio
/// and letterboxing even when the desktop WSI only advertises IDENTITY.
#[cfg(all(test, target_os = "linux"))]
#[test]
fn display_shader_prerotates_all_four_orientations() {
    let ctx = Context::new().unwrap();
    let mut upload = Immediate::new(&ctx).unwrap();
    let (w, h) = (12u32, 6u32);
    let logical = |x: u32, y: u32| [17 + x as u8 * 15, 11 + y as u8 * 31, 73, 255];
    let mut bytes = Vec::new();
    for y in (0..h).rev() {
        for x in 0..w {
            bytes.extend_from_slice(&logical(x, y));
        }
    }
    let source = Image::texture(&ctx, &mut upload, &LabTexture {
        width: w, height: h, layers: 1, channels: 4, array: false,
        repeat_x: false, repeat_y: false, bytes,
    }).unwrap();
    let bank = Bank { botanical: false, images: BTreeMap::from([("grain",source)]), decoded_bytes: 0, resident_bytes: 0, #[cfg(feature="astc-textures")] astc_images:0 };
    let buffer = Buffer::new(&ctx, u64::from(w*h*4), vk::BufferUsageFlags::TRANSFER_DST).unwrap();
    for turn in 0..4 {
        let (bw,bh) = if turn % 2 == 1 {(h,w)} else {(w,h)};
        let target = ColorTarget::new(&ctx,bw,bh,false).unwrap();
        let uniform = Buffer::new(&ctx,layout::DISPLAY_BYTES as u64,vk::BufferUsageFlags::UNIFORM_BUFFER).unwrap();
        let mut params = Params::new(Family::Display);
        params.vec("displayInfo", Vec4::new(w as f32/h as f32,w as f32/h as f32,0.,turn as f32));
        uniform.write_bytes(&params.bytes).unwrap();
        let p = Pipeline::new(&ctx,Family::Display,target.pass,bw,bh,&bank,&uniform).unwrap();
        let d=&ctx.device;
        upload.run(|cmd| unsafe {
            target.begin(cmd);
            p.bind(cmd);
            d.cmd_draw(cmd,3,1,0,0);
            d.cmd_end_render_pass(cmd);
            d.cmd_copy_image_to_buffer(cmd,target.color.image,vk::ImageLayout::TRANSFER_SRC_OPTIMAL,buffer.handle,&[
                vk::BufferImageCopy::default().image_subresource(target.color.levels(0))
                    .image_extent(vk::Extent3D{width:bw,height:bh,depth:1})
            ]);
            d.cmd_pipeline_barrier(cmd,vk::PipelineStageFlags::TRANSFER,vk::PipelineStageFlags::HOST,
                vk::DependencyFlags::empty(),&[vk::MemoryBarrier::default().src_access_mask(vk::AccessFlags::TRANSFER_WRITE).dst_access_mask(vk::AccessFlags::HOST_READ)],&[],&[]);
            Ok(())
        }).unwrap();
        unsafe {
            let ptr=d.map_memory(buffer.memory,0,buffer.size,vk::MemoryMapFlags::empty()).unwrap();
            let pixels=std::slice::from_raw_parts(ptr.cast::<u8>(),(w*h*4) as usize);
            for by in 0..bh {
                for bx in 0..bw {
                    let (x,y)=match turn {0=>(bx,by),1=>(by,h-1-bx),2=>(w-1-bx,h-1-by),_=>(w-1-by,bx)};
                    let i=((by*bw+bx)*4) as usize;
                    assert_eq!(&pixels[i..i+4], &logical(x,y), "turn={turn}, pixel={bx},{by}");
                }
            }
            d.unmap_memory(buffer.memory);
        }
    }
}
