//! Engine 2 Android-compatible presentation laboratory. Real swapchain,
//! acquire/submit/present, per-frame fences and per-image present semaphores.
//! The production Android gameplay renderer remains GLES until all passes
//! are ported and physical-device quality/performance gates pass.
use super::{err, Access, Buffer, ComputeCuller, Context, LabResult, PlaneSet, ProbeVertex};
use super::display_timing::DisplayHistory;
pub use super::display_timing::{DisplaySample,DisplayRoute};
use crate::engine2::culling::{Candidate, ClipDepth, DrawCommand};
#[cfg(target_os = "linux")]
use ash::ext;
use ash::{khr, vk, Device};
use glam::{Mat4, Vec3};
use std::{io::Cursor, mem::size_of};

const FRAME_SLOTS: usize = 2;
const ACQUIRE_NS: u64 = 16_000_000;
const FENCE_NS: u64 = 16_000_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SurfacePlan {
    pub extent: vk::Extent2D,
    // Apparent screen extent; distinct from natural-orientation swapchain pixels.
    pub display_extent: vk::Extent2D,
    pub rotation: u32,
    pub format: vk::SurfaceFormatKHR,
    pub image_count: u32,
    pub transform: vk::SurfaceTransformFlagsKHR,
    pub composite: vk::CompositeAlphaFlagsKHR,
}
/// Return None for a temporarily non-drawable native window. FIFO is used
/// rather than making assumptions about display rate / tearing support.
pub fn plan_surface(
    caps: vk::SurfaceCapabilitiesKHR,
    formats: &[vk::SurfaceFormatKHR],
    modes: &[vk::PresentModeKHR],
    requested: vk::Extent2D,
) -> LabResult<Option<SurfacePlan>> {
    if requested.width == 0
        || requested.height == 0
        || caps.current_extent.width == 0
        || caps.current_extent.height == 0
    {
        return Ok(None);
    }
    if !caps
        .supported_usage_flags
        .contains(vk::ImageUsageFlags::COLOR_ATTACHMENT)
    {
        return Err("swapchain cannot be used as color attachment".into());
    }
    if !modes.contains(&vk::PresentModeKHR::FIFO) {
        return Err("FIFO present mode unavailable".into());
    }
    if caps.min_image_extent.width > caps.max_image_extent.width
        || caps.min_image_extent.height > caps.max_image_extent.height
    {
        return Err("invalid surface extent limits".into());
    }
    let extent = if caps.current_extent.width == u32::MAX && caps.current_extent.height == u32::MAX
    {
        vk::Extent2D {
            width: requested
                .width
                .clamp(caps.min_image_extent.width, caps.max_image_extent.width),
            height: requested
                .height
                .clamp(caps.min_image_extent.height, caps.max_image_extent.height),
        }
    } else if caps.current_extent.width != u32::MAX && caps.current_extent.height != u32::MAX {
        caps.current_extent
    } else {
        return Err("invalid current surface extent".into());
    };
    if extent.width == 0 || extent.height == 0 {
        return Ok(None);
    }
    let format = if formats.len() == 1
        && formats[0].format == vk::Format::UNDEFINED
        && formats[0].color_space == vk::ColorSpaceKHR::SRGB_NONLINEAR
    {
        vk::SurfaceFormatKHR {
            format: vk::Format::R8G8B8A8_SRGB,
            color_space: formats[0].color_space,
        }
    } else {
        [
            vk::Format::R8G8B8A8_SRGB,
            vk::Format::B8G8R8A8_SRGB,
            vk::Format::R8G8B8A8_UNORM,
            vk::Format::B8G8R8A8_UNORM,
        ]
        .into_iter()
        .find_map(|want| {
            formats
                .iter()
                .copied()
                .find(|f| f.format == want && f.color_space == vk::ColorSpaceKHR::SRGB_NONLINEAR)
        })
        .ok_or("compatible SDR 8-bit surface format unavailable")?
    };
    if caps.min_image_count == 0
        || caps.max_image_count != 0 && caps.max_image_count < caps.min_image_count
    {
        return Err("invalid image count limits".into());
    }
    let count = caps.min_image_count.saturating_add(1);
    let image_count = if caps.max_image_count == 0 {
        count
    } else {
        count.min(caps.max_image_count)
    };
    if !caps.supported_transforms.contains(caps.current_transform)
        || caps.current_transform.as_raw().count_ones() != 1
    {
        return Err("invalid surface orientation".into());
    }
    let composite = [
        vk::CompositeAlphaFlagsKHR::OPAQUE,
        vk::CompositeAlphaFlagsKHR::PRE_MULTIPLIED,
        vk::CompositeAlphaFlagsKHR::POST_MULTIPLIED,
        vk::CompositeAlphaFlagsKHR::INHERIT,
    ]
    .into_iter()
    .find(|x| caps.supported_composite_alpha.contains(*x))
    .ok_or("no supported composite mode")?;
    Ok(Some(SurfacePlan {
        extent,
        display_extent: extent,
        rotation: 0,
        format,
        image_count,
        transform: caps.current_transform,
        composite,
    }))
}
/// Android reports currentExtent in display coordinates. Images that claim
/// currentTransform as preTransform must instead be in natural orientation.
/// Only the final display sample is rotated; scene, HUD and touch stay logical.
#[cfg(any(target_os = "android", test))]
fn android_display_plan(mut plan: SurfacePlan) -> LabResult<SurfacePlan> {
    plan.rotation = match plan.transform {
        vk::SurfaceTransformFlagsKHR::IDENTITY => 0,
        vk::SurfaceTransformFlagsKHR::ROTATE_90 => 1,
        vk::SurfaceTransformFlagsKHR::ROTATE_180 => 2,
        vk::SurfaceTransformFlagsKHR::ROTATE_270 => 3,
        _ => return Err("unsupported Android display transform".into()),
    };
    if plan.rotation % 2 == 1 {
        plan.extent = vk::Extent2D { width: plan.display_extent.height, height: plan.display_extent.width };
    }
    Ok(plan)
}
impl Context {
    /// Actual Vulkan WSI, using the software/driver's headless surface
    /// extension. No window system or network required; tests use real
    /// vkAcquireNextImageKHR/vkQueuePresentKHR.
    #[cfg(target_os = "linux")]
    pub fn headless_present() -> LabResult<Self> {
        let mut owner = Self::make_instance(&[khr::surface::NAME, ext::headless_surface::NAME])?;
        unsafe {
            let loader = khr::surface::Instance::new(&owner._entry, &owner.instance);
            let headless = ext::headless_surface::Instance::new(&owner._entry, &owner.instance);
            let surface = headless
                .create_headless_surface(&vk::HeadlessSurfaceCreateInfoEXT::default(), None)
                .map_err(err)?;
            owner.surface = Some((loader, surface));
        }
        Self::from_owner(owner)
    }
    /// Caller retains a live ANativeWindow until context and all presenters
    /// are dropped. Must be called on the NativeActivity presenter thread.
    ///
    /// # Safety
    /// window points to the active native window; destruction callback waits
    /// on this thread. No EGL surface may simultaneously own the window.
    #[cfg(target_os = "android")]
    pub unsafe fn android_present(window: *mut std::ffi::c_void) -> LabResult<Self> {
        if window.is_null() {
            return Err("null Android native window".into());
        }
        let mut owner = Self::make_instance(&[khr::surface::NAME, khr::android_surface::NAME])?;
        let loader = khr::surface::Instance::new(&owner._entry, &owner.instance);
        let android = khr::android_surface::Instance::new(&owner._entry, &owner.instance);
        let surface = android
            .create_android_surface(
                &vk::AndroidSurfaceCreateInfoKHR::default().window(window.cast()),
                None,
            )
            .map_err(err)?;
        owner.surface = Some((loader, surface));
        Self::from_owner(owner)
    }
}

/// Frame-level outcomes are deliberately distinguishable from a successful
/// presentation. Fatal failures poison the presenter; no same-window retry
/// loop after device loss or a partially submitted/acquired frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameOutcome {
    Presented { rebuild_next: bool },
    Deferred,
    Rebuild,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AcquireDecision {
    Draw(u32, bool),
    Deferred,
    Rebuild,
}
fn decide_acquire(result: Result<(u32, bool), vk::Result>) -> LabResult<AcquireDecision> {
    match result {
        Ok((i, sub)) => Ok(AcquireDecision::Draw(i, sub)),
        Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => Ok(AcquireDecision::Rebuild),
        Err(vk::Result::TIMEOUT | vk::Result::NOT_READY) => Ok(AcquireDecision::Deferred),
        Err(e) => Err(format!("acquire: {e:?}")),
    }
}
fn decide_present(
    result: Result<bool, vk::Result>,
    acquire_suboptimal: bool,
) -> LabResult<FrameOutcome> {
    match result {
        Ok(suboptimal) => Ok(FrameOutcome::Presented {
            rebuild_next: suboptimal || acquire_suboptimal,
        }),
        Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => Ok(FrameOutcome::Rebuild),
        Err(e) => Err(format!("present: {e:?}")),
    }
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PresentStats {
    pub presented: u64,
    pub rebuilds: u64,
    pub deferred: u64,
    pub out_of_date: u64,
}

/// A successful acquire may have a pending semaphore signal even if the
/// caller's command recorder fails. Consume that signal with an empty queue
/// submit before destroying the swapchain/semaphore. Once the real submit
/// accepts the wait this guard disarms. Device loss needs no retry.
struct AcquireGuard<'a> {
    ctx: &'a Context,
    available: vk::Semaphore,
    armed: bool,
}
impl Drop for AcquireGuard<'_> {
    fn drop(&mut self) {
        if self.armed {
            unsafe {
                let wait = [self.available];
                let stage = [vk::PipelineStageFlags::ALL_COMMANDS];
                let _ = self.ctx.device.queue_submit(
                    self.ctx.queue,
                    &[vk::SubmitInfo::default()
                        .wait_semaphores(&wait)
                        .wait_dst_stage_mask(&stage)],
                    vk::Fence::null(),
                );
                let _ = self.ctx.device.queue_wait_idle(self.ctx.queue);
            }
        }
    }
}
struct Frame<'a> {
    d: &'a Device,
    pool: vk::CommandPool,
    command: vk::CommandBuffer,
    available: vk::Semaphore,
    fence: vk::Fence,
}
impl Drop for Frame<'_> {
    fn drop(&mut self) {
        unsafe {
            self.d.destroy_fence(self.fence, None);
            self.d.destroy_semaphore(self.available, None);
            self.d.destroy_command_pool(self.pool, None);
        }
    }
}
impl<'a> Frame<'a> {
    fn new(ctx: &'a Context) -> LabResult<Self> {
        let d = &ctx.device;
        let mut f = Self {
            d,
            pool: vk::CommandPool::null(),
            command: vk::CommandBuffer::null(),
            available: vk::Semaphore::null(),
            fence: vk::Fence::null(),
        };
        unsafe {
            f.pool = d
                .create_command_pool(
                    &vk::CommandPoolCreateInfo::default()
                        .queue_family_index(ctx.caps.queue_family)
                        .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER),
                    None,
                )
                .map_err(err)?;
            f.command = d
                .allocate_command_buffers(
                    &vk::CommandBufferAllocateInfo::default()
                        .command_pool(f.pool)
                        .level(vk::CommandBufferLevel::PRIMARY)
                        .command_buffer_count(1),
                )
                .map_err(err)?[0];
            f.available = d
                .create_semaphore(&vk::SemaphoreCreateInfo::default(), None)
                .map_err(err)?;
            f.fence = d
                .create_fence(
                    &vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED),
                    None,
                )
                .map_err(err)?;
        }
        Ok(f)
    }
}
struct Swap<'a> {
    d: &'a Device,
    loader: khr::swapchain::Device,
    chain: vk::SwapchainKHR,
    plan: SurfacePlan,
    images: Vec<vk::Image>,
    views: Vec<vk::ImageView>,
    framebuffers: Vec<vk::Framebuffer>,
    // Render-finished semaphores belong to SWAPCHAIN IMAGES, not frame
    // slots. Their previous present wait is consumed before image reacquire.
    present_ready: Vec<vk::Semaphore>,
    pass: vk::RenderPass,
    layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
    vertex: vk::ShaderModule,
    fragment: vk::ShaderModule,
}
impl Drop for Swap<'_> {
    fn drop(&mut self) {
        unsafe {
            self.d.destroy_pipeline(self.pipeline, None);
            self.d.destroy_pipeline_layout(self.layout, None);
            self.d.destroy_shader_module(self.vertex, None);
            self.d.destroy_shader_module(self.fragment, None);
            for f in self.framebuffers.drain(..) {
                self.d.destroy_framebuffer(f, None);
            }
            self.d.destroy_render_pass(self.pass, None);
            for s in self.present_ready.drain(..) {
                self.d.destroy_semaphore(s, None);
            }
            for v in self.views.drain(..) {
                self.d.destroy_image_view(v, None);
            }
            if self.chain != vk::SwapchainKHR::null() {
                self.loader.destroy_swapchain(self.chain, None);
            }
        }
    }
}
impl<'a> Swap<'a> {
    fn new(ctx: &'a Context, plan: SurfacePlan, calibration: bool) -> LabResult<Self> {
        let d = &ctx.device;
        let (_, surface) = ctx
            .owner
            .surface
            .as_ref()
            .ok_or("context has no presentation surface")?;
        let loader = khr::swapchain::Device::new(&ctx.owner.instance, d);
        let mut s = Self {
            d,
            loader,
            chain: vk::SwapchainKHR::null(),
            plan,
            images: vec![],
            views: vec![],
            framebuffers: vec![],
            present_ready: vec![],
            pass: vk::RenderPass::null(),
            layout: vk::PipelineLayout::null(),
            pipeline: vk::Pipeline::null(),
            vertex: vk::ShaderModule::null(),
            fragment: vk::ShaderModule::null(),
        };
        unsafe {
            s.chain = s
                .loader
                .create_swapchain(
                    &vk::SwapchainCreateInfoKHR::default()
                        .surface(*surface)
                        .min_image_count(plan.image_count)
                        .image_format(plan.format.format)
                        .image_color_space(plan.format.color_space)
                        .image_extent(plan.extent)
                        .image_array_layers(1)
                        .image_usage(vk::ImageUsageFlags::COLOR_ATTACHMENT)
                        .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
                        .pre_transform(plan.transform)
                        .composite_alpha(plan.composite)
                        .present_mode(vk::PresentModeKHR::FIFO)
                        .clipped(true),
                    None,
                )
                .map_err(err)?;
            s.images = s.loader.get_swapchain_images(s.chain).map_err(err)?;
            if s.images.is_empty() {
                return Err("no swapchain images".into());
            }
            for &image in &s.images {
                let range = vk::ImageSubresourceRange::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                    .level_count(1)
                    .layer_count(1);
                s.views.push(
                    d.create_image_view(
                        &vk::ImageViewCreateInfo::default()
                            .image(image)
                            .view_type(vk::ImageViewType::TYPE_2D)
                            .format(plan.format.format)
                            .subresource_range(range),
                        None,
                    )
                    .map_err(err)?,
                );
                s.present_ready.push(
                    d.create_semaphore(&vk::SemaphoreCreateInfo::default(), None)
                        .map_err(err)?,
                );
            }
            let attachment = [vk::AttachmentDescription::default()
                .format(plan.format.format)
                .samples(vk::SampleCountFlags::TYPE_1)
                .load_op(vk::AttachmentLoadOp::CLEAR)
                .store_op(vk::AttachmentStoreOp::STORE)
                .initial_layout(vk::ImageLayout::UNDEFINED)
                .final_layout(vk::ImageLayout::PRESENT_SRC_KHR)];
            let color = [vk::AttachmentReference {
                attachment: 0,
                layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
            }];
            let sub = [vk::SubpassDescription::default()
                .pipeline_bind_point(vk::PipelineBindPoint::GRAPHICS)
                .color_attachments(&color)];
            // Acquire semaphore waits at color-output. The matching external
            // dependency also orders the attachment transition at that stage.
            let deps = [vk::SubpassDependency::default()
                .src_subpass(vk::SUBPASS_EXTERNAL)
                .dst_subpass(0)
                .src_stage_mask(vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT)
                .dst_stage_mask(vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT)
                .dst_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE)];
            s.pass = d
                .create_render_pass(
                    &vk::RenderPassCreateInfo::default()
                        .attachments(&attachment)
                        .subpasses(&sub)
                        .dependencies(&deps),
                    None,
                )
                .map_err(err)?;
            for &view in &s.views {
                s.framebuffers.push(
                    d.create_framebuffer(
                        &vk::FramebufferCreateInfo::default()
                            .render_pass(s.pass)
                            .attachments(&[view])
                            .width(plan.extent.width)
                            .height(plan.extent.height)
                            .layers(1),
                        None,
                    )
                    .map_err(err)?,
                );
            }
            if !calibration {
                return Ok(s);
            }
            let code =
                ash::util::read_spv(&mut Cursor::new(include_bytes!("../vulkan_lab.vert.spv")))
                    .map_err(err)?;
            s.vertex = d
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&code), None)
                .map_err(err)?;
            let code =
                ash::util::read_spv(&mut Cursor::new(include_bytes!("../vulkan_lab.frag.spv")))
                    .map_err(err)?;
            s.fragment = d
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&code), None)
                .map_err(err)?;
            s.layout = d
                .create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default(), None)
                .map_err(err)?;
            let stages = [
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::VERTEX)
                    .module(s.vertex)
                    .name(c"main"),
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::FRAGMENT)
                    .module(s.fragment)
                    .name(c"main"),
            ];
            let binding = [vk::VertexInputBindingDescription {
                binding: 0,
                stride: size_of::<ProbeVertex>() as u32,
                input_rate: vk::VertexInputRate::VERTEX,
            }];
            let attrs = [
                vk::VertexInputAttributeDescription {
                    location: 0,
                    binding: 0,
                    format: vk::Format::R32G32B32_SFLOAT,
                    offset: 0,
                },
                vk::VertexInputAttributeDescription {
                    location: 1,
                    binding: 0,
                    format: vk::Format::R32G32B32_SFLOAT,
                    offset: 12,
                },
            ];
            let vi = vk::PipelineVertexInputStateCreateInfo::default()
                .vertex_binding_descriptions(&binding)
                .vertex_attribute_descriptions(&attrs);
            let ia = vk::PipelineInputAssemblyStateCreateInfo::default()
                .topology(vk::PrimitiveTopology::TRIANGLE_LIST);
            let vp = vk::PipelineViewportStateCreateInfo::default()
                .viewport_count(1)
                .scissor_count(1);
            let dyns = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
            let dy = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dyns);
            let rs = vk::PipelineRasterizationStateCreateInfo::default()
                .polygon_mode(vk::PolygonMode::FILL)
                .cull_mode(vk::CullModeFlags::NONE)
                .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
                .line_width(1.);
            let ms = vk::PipelineMultisampleStateCreateInfo::default()
                .rasterization_samples(vk::SampleCountFlags::TYPE_1);
            let blend = [vk::PipelineColorBlendAttachmentState::default()
                .color_write_mask(vk::ColorComponentFlags::RGBA)];
            let cb = vk::PipelineColorBlendStateCreateInfo::default().attachments(&blend);
            match d.create_graphics_pipelines(
                ctx.pipeline_cache,
                &[vk::GraphicsPipelineCreateInfo::default()
                    .stages(&stages)
                    .vertex_input_state(&vi)
                    .input_assembly_state(&ia)
                    .viewport_state(&vp)
                    .dynamic_state(&dy)
                    .rasterization_state(&rs)
                    .multisample_state(&ms)
                    .color_blend_state(&cb)
                    .layout(s.layout)
                    .render_pass(s.pass)
                    .subpass(0)],
                None,
            ) {
                Ok(p) => s.pipeline = p[0],
                Err((p, e)) => {
                    for p in p {
                        d.destroy_pipeline(p, None)
                    }
                    return Err(err(e));
                }
            }
        }
        Ok(s)
    }
}
struct Fixture<'a> {
    vertices: Buffer<'a>,
    indices: Buffer<'a>,
    cullers: Vec<ComputeCuller<'a>>,
    planes: PlaneSet,
}
impl<'a> Fixture<'a> {
    fn new(ctx: &'a Context) -> LabResult<Self> {
        let triangles = [
            [
                Vec3::new(-0.75, -0.6, 0.4),
                Vec3::new(0.75, -0.6, 0.4),
                Vec3::new(0., 0.7, 0.4),
            ],
            [
                Vec3::new(2., -0.5, 0.4),
                Vec3::new(3., -0.5, 0.4),
                Vec3::new(2.5, 0.5, 0.4),
            ],
        ];
        let mut vertices = Vec::<ProbeVertex>::new();
        let mut candidates = Vec::new();
        for (i, ps) in triangles.into_iter().enumerate() {
            let colors = [[0.95, 0.12, 0.05], [0.15, 0.8, 0.9], [0.9, 0.8, 0.2]];
            vertices.extend(ps.into_iter().zip(colors).map(|(p, color)| ProbeVertex {
                pos: p.to_array(),
                color,
            }));
            candidates.push(Candidate::new(
                ps[0].min(ps[1]).min(ps[2]),
                ps[0].max(ps[1]).max(ps[2]),
                3,
                (i * 3) as u32,
            ));
        }
        let vb: Vec<u8> = vertices
            .iter()
            .flat_map(|v| v.pos.into_iter().chain(v.color).flat_map(f32::to_ne_bytes))
            .collect();
        let ib: Vec<u8> = (0..6u32).flat_map(u32::to_ne_bytes).collect();
        let vertex = Buffer::new(ctx, vb.len() as u64, vk::BufferUsageFlags::VERTEX_BUFFER)?;
        let index = Buffer::new(ctx, ib.len() as u64, vk::BufferUsageFlags::INDEX_BUFFER)?;
        vertex.write_bytes(&vb)?;
        index.write_bytes(&ib)?;
        let mut cullers = Vec::new();
        // Each frame slot has separate candidate/indirect buffers and query
        // storage. The slot fence must be signaled before rewriting/reusing.
        for _ in 0..FRAME_SLOTS {
            let c = ComputeCuller::new(ctx, candidates.len())?;
            c.input.write_candidates(&candidates)?;
            cullers.push(c);
        }
        Ok(Self {
            vertices: vertex,
            indices: index,
            cullers,
            planes: PlaneSet::from_matrix(Mat4::IDENTITY, ClipDepth::VulkanZeroToOne),
        })
    }
}

/// Holds a borrow of the sole device owner. All operations run on one
/// presenter thread. On failure drop this before dropping the context;
/// the Android native window remains retained until both are gone.
/// Frame-local handles passed to an explicit renderer's unsafe recorder.
/// Generation increments on every successful recreation. Frame slot and
/// image index are deliberately distinct; never use them interchangeably.
#[derive(Clone, Copy, Debug)]
pub struct FrameTarget {
    pub command: vk::CommandBuffer,
    pub framebuffer: vk::Framebuffer,
    pub render_pass: vk::RenderPass,
    pub extent: vk::Extent2D,
    pub display_extent: vk::Extent2D,
    pub rotation: u32,
    pub format: vk::SurfaceFormatKHR,
    pub frame_slot: usize,
    pub image_index: u32,
    pub generation: u64,
}
pub struct Presenter<'a> {
    ctx: &'a Context,
    swap: Option<Swap<'a>>,
    frames: Vec<Frame<'a>>,
    fixture: Option<Fixture<'a>>,
    slot: usize,
    requested: Option<vk::Extent2D>,
    dirty: bool,
    poisoned: bool,
    paused: bool,
    pub stats: PresentStats,
    timing:Option<ash::google::display_timing::Device>,
    display_history:DisplayHistory,
    next_present_id:u32,
}
impl Drop for Presenter<'_> {
    fn drop(&mut self) {
        // Vulkan objects must not be destroyed in flight, even on the error
        // path. Device-loss returns an error and Vulkan permits destruction.
        unsafe {
            let _ = self.ctx.device.device_wait_idle();
        }
    }
}
impl<'a> Presenter<'a> {
    pub fn new(ctx: &'a Context) -> LabResult<Self> {
        Self::new_inner(ctx, true)
    }
    /// Create only WSI management. A future gameplay renderer supplies the
    /// actual frame recording; no calibration pipelines/buffers are created.
    pub fn for_renderer(ctx: &'a Context) -> LabResult<Self> {
        Self::new_inner(ctx, false)
    }
    fn new_inner(ctx: &'a Context, calibration: bool) -> LabResult<Self> {
        if ctx.owner.surface.is_none() {
            return Err("headless compute context has no WSI surface".into());
        }
        let frames = (0..FRAME_SLOTS)
            .map(|_| Frame::new(ctx))
            .collect::<LabResult<Vec<_>>>()?;
        let fixture = if calibration {
            Some(Fixture::new(ctx)?)
        } else {
            None
        };
        Ok(Self {
            ctx,
            swap: None,
            frames,
            fixture,
            slot: 0,
            requested: None,
            dirty: true,
            poisoned: false,
            paused: false,
            stats: PresentStats::default(),
            timing:ctx.display_timing.then(||ash::google::display_timing::Device::new(&ctx.owner.instance,&ctx.device)),
            display_history:DisplayHistory::default(),
            next_present_id:1,
        })
    }
    /// Serial material laboratory reuses the uniform/geometry arenas and
    /// final image. Wait only the renderer submission fences before reuse;
    /// never wait for presentation itself or call device_wait_idle per frame.
    pub fn wait_renderer_ready(&mut self)->LabResult<bool>{
        if self.poisoned{return Err("Vulkan presenter is poisoned".into());}
        let fences=self.frames.iter().map(|f|f.fence).collect::<Vec<_>>();
        match unsafe{self.ctx.device.wait_for_fences(&fences,true,FENCE_NS)}{
            Ok(())=>Ok(true),
            Err(vk::Result::TIMEOUT)=>{self.stats.deferred+=1;Ok(false)}
            Err(e)=>{self.poisoned=true;Err(err(e))}
        }
    }
    pub fn actual_display_sample(&self)->Option<DisplaySample>{
        self.timing.as_ref()?;
        self.display_history.sample()
    }
    pub fn display_route(&self)->Option<DisplayRoute>{
        self.timing.as_ref()?;
        self.display_history.route()
    }
    pub fn display_route_seconds(&self)->Option<f32>{
        self.timing.as_ref()?;
        Some(self.display_history.seconds())
    }
    pub fn reset_display_window(&mut self){
        self.display_history.reset(self.next_present_id);
    }
    pub fn extent(&self) -> Option<vk::Extent2D> {
        self.swap.as_ref().map(|s| s.plan.extent)
    }
    pub fn image_count(&self) -> usize {
        self.swap.as_ref().map_or(0, |s| s.images.len())
    }
    pub fn format(&self) -> Option<vk::SurfaceFormatKHR> {
        self.swap.as_ref().map(|s| s.plan.format)
    }
    /// Suspend destroys swapchain resources after completing the submitted
    /// work. Does not destroy the borrowed surface, device or native window.
    pub fn suspend(&mut self) -> LabResult<()> {
        if self.poisoned {
            return Err("Vulkan presenter is poisoned".into());
        }
        self.paused = true;
        if let Err(e) = self.retire_swap() {
            self.poisoned = true;
            return Err(e);
        }
        self.dirty = true;
        Ok(())
    }
    pub fn resume(&mut self) {
        if !self.poisoned {
            self.paused = false;
            self.dirty = true
        }
    }
    /// WSI notifications may invalidate the swapchain without a size change
    /// (rotation/format changes). Next paced frame refreshes capabilities.
    pub fn invalidate_surface(&mut self) {
        if !self.poisoned {
            self.dirty = true
        }
    }
    fn retire_swap(&mut self) -> LabResult<()> {
        if self.swap.is_some() {
            unsafe {
                self.ctx.device.device_wait_idle().map_err(err)?;
            }
            self.swap = None;
            self.reset_display_window();
        }
        Ok(())
    }
    fn rebuild(&mut self, requested: vk::Extent2D) -> LabResult<bool> {
        let (loader, surface) = self.ctx.owner.surface.as_ref().unwrap();
        let (caps, formats, modes) = unsafe {
            (
                loader
                    .get_physical_device_surface_capabilities(self.ctx.physical, *surface)
                    .map_err(err)?,
                loader
                    .get_physical_device_surface_formats(self.ctx.physical, *surface)
                    .map_err(err)?,
                loader
                    .get_physical_device_surface_present_modes(self.ctx.physical, *surface)
                    .map_err(err)?,
            )
        };
        let plan = plan_surface(caps, &formats, &modes, requested)?;
        // Retire before recreation. This avoids using an old swapchain that
        // Vulkan retired after a partially failed replacement.
        self.retire_swap()?;
        let Some(plan) = plan else { return Ok(false) };
        #[cfg(target_os = "android")]
        let plan = android_display_plan(plan)?;
        self.swap = Some(Swap::new(self.ctx, plan, self.fixture.is_some())?);
        self.dirty = false;
        self.stats.rebuilds += 1;
        Ok(true)
    }
    /// Submit one calibration frame. No geometry readback: compute writes
    /// GPU commands, graphics consumes them in the same submission, then
    /// signals presentation. Normal frame path never calls device_wait_idle.
    pub fn frame(&mut self, requested: vk::Extent2D) -> LabResult<FrameOutcome> {
        if self.fixture.is_none() {
            return Err("calibration fixture not selected".into());
        }
        self.run_frame(requested, None::<fn(&Device, FrameTarget) -> LabResult<()>>)
    }
    /// Use the reusable WSI path for a renderer-supplied frame. The callback
    /// runs only after acquire and the frame-slot fence, on this exact device.
    /// It records the final render pass (initial undefined, final present).
    ///
    /// # Safety
    /// Do not retain swapchain handles after generation change, submit the
    /// command buffer, reset/end it, destroy referenced resources in flight,
    /// or touch the acquired image before the supplied color-attachment pass.
    /// Record only valid Vulkan commands. A recorder error poisons this
    /// presenter; the caller must tear it down before EGL/native reuse.
    pub unsafe fn record_frame<F>(
        &mut self,
        requested: vk::Extent2D,
        record: F,
    ) -> LabResult<FrameOutcome>
    where
        F: FnOnce(&Device, FrameTarget) -> LabResult<()>,
    {
        self.run_frame(requested, Some(record))
    }
    fn run_frame<F>(
        &mut self,
        requested: vk::Extent2D,
        record: Option<F>,
    ) -> LabResult<FrameOutcome>
    where
        F: FnOnce(&Device, FrameTarget) -> LabResult<()>,
    {
        if self.poisoned {
            return Err("Vulkan presenter is poisoned".into());
        }
        let result = self.frame_inner(requested, record);
        if result.is_err() {
            self.poisoned = true;
        }
        result
    }
    fn frame_inner<F>(
        &mut self,
        requested: vk::Extent2D,
        record: Option<F>,
    ) -> LabResult<FrameOutcome>
    where
        F: FnOnce(&Device, FrameTarget) -> LabResult<()>,
    {
        if self.requested != Some(requested) {
            self.requested = Some(requested);
            self.dirty = true
        }
        if self.paused || requested.width == 0 || requested.height == 0 {
            if !self.paused {
                self.retire_swap()?;
                self.dirty = true;
            }
            self.stats.deferred += 1;
            return Ok(FrameOutcome::Deferred);
        }
        if self.dirty || self.swap.is_none() {
            if !self.rebuild(requested)? {
                self.stats.deferred += 1;
                return Ok(FrameOutcome::Deferred);
            }
        }
        let swap = self.swap.as_ref().unwrap();
        let f = &self.frames[self.slot];
        let d = &self.ctx.device;
        unsafe {
            match d.wait_for_fences(&[f.fence], true, FENCE_NS) {
                Err(vk::Result::TIMEOUT) => {
                    self.stats.deferred += 1;
                    return Ok(FrameOutcome::Deferred);
                }
                Err(e) => return Err(format!("wait frame: {e:?}")),
                Ok(()) => {}
            }
            let (i, suboptimal) = match decide_acquire(swap.loader.acquire_next_image(
                swap.chain,
                ACQUIRE_NS,
                f.available,
                vk::Fence::null(),
            ))? {
                AcquireDecision::Draw(i, sub) => (i, sub),
                AcquireDecision::Rebuild => {
                    self.stats.out_of_date += 1;
                    self.dirty = true;
                    return Ok(FrameOutcome::Rebuild);
                }
                AcquireDecision::Deferred => {
                    self.stats.deferred += 1;
                    return Ok(FrameOutcome::Deferred);
                }
            };
            let image = i as usize;
            let mut acquire = AcquireGuard {
                ctx: self.ctx,
                available: f.available,
                armed: true,
            };
            if image >= swap.images.len() {
                return Err("driver returned invalid swapchain image index".into());
            }
            // Once acquire succeeds, any recording or submission error is
            // fatal to this presenter. Never reuse the now-signaled acquire
            // semaphore without its matching wait.
            let cmd = f.command;
            d.reset_command_buffer(cmd, vk::CommandBufferResetFlags::empty())
                .map_err(err)?;
            d.begin_command_buffer(
                cmd,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )
            .map_err(err)?;
            if let Some(record) = record {
                record(
                    d,
                    FrameTarget {
                        command: cmd,
                        framebuffer: swap.framebuffers[image],
                        render_pass: swap.pass,
                        extent: swap.plan.extent,
                        display_extent: swap.plan.display_extent,
                        rotation: swap.plan.rotation,
                        format: swap.plan.format,
                        frame_slot: self.slot,
                        image_index: i,
                        generation: self.stats.rebuilds,
                    },
                )?;
            } else {
                let fixture = self
                    .fixture
                    .as_ref()
                    .ok_or("calibration fixture unavailable")?;
                let c = &fixture.cullers[self.slot];
                c.record_compute_on(cmd, &fixture.planes, 2, Access::IndirectRead)?;
                let barrier = [vk::MemoryBarrier::default()
                    .src_access_mask(vk::AccessFlags::HOST_WRITE)
                    .dst_access_mask(
                        vk::AccessFlags::VERTEX_ATTRIBUTE_READ | vk::AccessFlags::INDEX_READ,
                    )];
                d.cmd_pipeline_barrier(
                    cmd,
                    vk::PipelineStageFlags::HOST,
                    vk::PipelineStageFlags::VERTEX_INPUT,
                    vk::DependencyFlags::empty(),
                    &barrier,
                    &[],
                    &[],
                );
                let area = vk::Rect2D {
                    offset: vk::Offset2D { x: 0, y: 0 },
                    extent: swap.plan.extent,
                };
                let clear = [vk::ClearValue {
                    color: vk::ClearColorValue {
                        float32: [0.015, 0.03, 0.055, 1.],
                    },
                }];
                d.cmd_begin_render_pass(
                    cmd,
                    &vk::RenderPassBeginInfo::default()
                        .render_pass(swap.pass)
                        .framebuffer(swap.framebuffers[image])
                        .render_area(area)
                        .clear_values(&clear),
                    vk::SubpassContents::INLINE,
                );
                d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, swap.pipeline);
                d.cmd_set_viewport(
                    cmd,
                    0,
                    &[vk::Viewport {
                        x: 0.,
                        y: 0.,
                        width: area.extent.width as f32,
                        height: area.extent.height as f32,
                        min_depth: 0.,
                        max_depth: 1.,
                    }],
                );
                d.cmd_set_scissor(cmd, 0, &[area]);
                d.cmd_bind_vertex_buffers(cmd, 0, &[fixture.vertices.handle], &[0]);
                d.cmd_bind_index_buffer(cmd, fixture.indices.handle, 0, vk::IndexType::UINT32);
                let stride = size_of::<DrawCommand>() as u32;
                if self.ctx.caps.multi_draw_indirect && self.ctx.caps.max_indirect_count >= 2 {
                    d.cmd_draw_indexed_indirect(cmd, c.output.handle, 0, 2, stride);
                } else {
                    d.cmd_draw_indexed_indirect(cmd, c.output.handle, 0, 1, stride);
                    d.cmd_draw_indexed_indirect(cmd, c.output.handle, stride as u64, 1, stride);
                }
                d.cmd_end_render_pass(cmd);
            }
            d.end_command_buffer(cmd).map_err(err)?;
            // Reset ONLY after successful acquire and recorded commands.
            d.reset_fences(&[f.fence]).map_err(err)?;
            let waits = [f.available];
            let stages = [vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT];
            let signals = [swap.present_ready[image]];
            let commands = [cmd];
            let submitted = d.queue_submit(
                self.ctx.queue,
                &[vk::SubmitInfo::default()
                    .wait_semaphores(&waits)
                    .wait_dst_stage_mask(&stages)
                    .command_buffers(&commands)
                    .signal_semaphores(&signals)],
                f.fence,
            );
            if submitted.is_ok() || submitted == Err(vk::Result::ERROR_DEVICE_LOST) {
                acquire.armed = false;
            }
            submitted.map_err(|e| format!("submit: {e:?}"))?;
            self.slot = (self.slot + 1) % FRAME_SLOTS;
            let chains = [swap.chain];
            let indices = [i];
            let mut info=vk::PresentInfoKHR::default().wait_semaphores(&signals).swapchains(&chains).image_indices(&indices);
            let present_times=[vk::PresentTimeGOOGLE{present_id:self.next_present_id,desired_present_time:0}];
            let mut timing_info=vk::PresentTimesInfoGOOGLE::default().times(&present_times);
            if self.timing.is_some(){info=info.push_next(&mut timing_info);}
            let outcome=decide_present(swap.loader.queue_present(self.ctx.queue,&info),suboptimal)?;
            if let Some(timing)=&self.timing{
                self.next_present_id=self.next_present_id.wrapping_add(1).max(1);
                if self.next_present_id==1{self.display_history.reset(1);}
                // Returns past presentation history only. No waits or CPU
                // estimates of physical refresh are substituted for this.
                if let Ok(records)=timing.get_past_presentation_timing(swap.chain){
                    self.display_history.record(records);
                }
            }
            match outcome {
                FrameOutcome::Presented { rebuild_next } => {
                    self.stats.presented += 1;
                    self.dirty = rebuild_next;
                }
                FrameOutcome::Rebuild => {
                    self.stats.out_of_date += 1;
                    self.dirty = true;
                }
                FrameOutcome::Deferred => {
                    unreachable!("presentation cannot defer after successful submission")
                }
            }
            Ok(outcome)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn acquire_decisions_do_not_reset_fence_before_success() {
        assert_eq!(
            decide_acquire(Err(vk::Result::TIMEOUT)).unwrap(),
            AcquireDecision::Deferred
        );
        assert_eq!(
            decide_acquire(Err(vk::Result::NOT_READY)).unwrap(),
            AcquireDecision::Deferred
        );
        assert_eq!(
            decide_acquire(Err(vk::Result::ERROR_OUT_OF_DATE_KHR)).unwrap(),
            AcquireDecision::Rebuild
        );
        assert_eq!(
            decide_acquire(Ok((2, true))).unwrap(),
            AcquireDecision::Draw(2, true)
        );
        assert!(decide_acquire(Err(vk::Result::ERROR_SURFACE_LOST_KHR)).is_err());
        assert!(decide_acquire(Err(vk::Result::ERROR_DEVICE_LOST)).is_err());
    }
    #[test]
    fn present_decisions_rebuild_or_fallback() {
        assert_eq!(
            decide_present(Ok(false), false).unwrap(),
            FrameOutcome::Presented {
                rebuild_next: false
            }
        );
        assert_eq!(
            decide_present(Ok(false), true).unwrap(),
            FrameOutcome::Presented { rebuild_next: true }
        );
        assert_eq!(
            decide_present(Ok(true), false).unwrap(),
            FrameOutcome::Presented { rebuild_next: true }
        );
        assert_eq!(
            decide_present(Err(vk::Result::ERROR_OUT_OF_DATE_KHR), false).unwrap(),
            FrameOutcome::Rebuild
        );
        assert!(decide_present(Err(vk::Result::ERROR_DEVICE_LOST), false).is_err());
        assert!(decide_present(Err(vk::Result::ERROR_SURFACE_LOST_KHR), false).is_err());
    }
    fn caps() -> vk::SurfaceCapabilitiesKHR {
        vk::SurfaceCapabilitiesKHR {
            min_image_count: 2,
            max_image_count: 3,
            current_extent: vk::Extent2D {
                width: u32::MAX,
                height: u32::MAX,
            },
            min_image_extent: vk::Extent2D {
                width: 32,
                height: 32,
            },
            max_image_extent: vk::Extent2D {
                width: 1920,
                height: 1080,
            },
            supported_transforms: vk::SurfaceTransformFlagsKHR::IDENTITY
                | vk::SurfaceTransformFlagsKHR::ROTATE_90,
            current_transform: vk::SurfaceTransformFlagsKHR::IDENTITY,
            supported_composite_alpha: vk::CompositeAlphaFlagsKHR::OPAQUE,
            supported_usage_flags: vk::ImageUsageFlags::COLOR_ATTACHMENT,
            max_image_array_layers: 1,
            ..Default::default()
        }
    }
    const FORMAT: vk::SurfaceFormatKHR = vk::SurfaceFormatKHR {
        format: vk::Format::R8G8B8A8_SRGB,
        color_space: vk::ColorSpaceKHR::SRGB_NONLINEAR,
    };
    const MODES: &[vk::PresentModeKHR] = &[vk::PresentModeKHR::FIFO];
    #[test]
    fn variable_extent_clamps_and_image_limit() {
        let p = plan_surface(
            caps(),
            &[FORMAT],
            MODES,
            vk::Extent2D {
                width: 5000,
                height: 1,
            },
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            p.extent,
            vk::Extent2D {
                width: 1920,
                height: 32
            }
        );
        assert_eq!(p.image_count, 3);
    }
    #[test]
    fn fixed_extent_and_orientation_are_respected() {
        let mut c = caps();
        c.current_extent = vk::Extent2D {
            width: 720,
            height: 1440,
        };
        c.current_transform = vk::SurfaceTransformFlagsKHR::ROTATE_90;
        let p = plan_surface(
            c,
            &[FORMAT],
            MODES,
            vk::Extent2D {
                width: 1440,
                height: 720,
            },
        )
        .unwrap()
        .unwrap();
        assert_eq!(p.extent, c.current_extent);
        assert_eq!(p.transform, c.current_transform);
    }
    #[test]
    fn android_landscape_pre_rotation_keeps_logical_layout() {
        let mut c = caps();
        c.current_extent = vk::Extent2D { width: 1755, height: 810 };
        c.supported_transforms |= vk::SurfaceTransformFlagsKHR::ROTATE_180 | vk::SurfaceTransformFlagsKHR::ROTATE_270;
        let mut game = crate::Game::new();
        for (transform, turn) in [
            (vk::SurfaceTransformFlagsKHR::IDENTITY, 0),
            (vk::SurfaceTransformFlagsKHR::ROTATE_90, 1),
            (vk::SurfaceTransformFlagsKHR::ROTATE_180, 2),
            (vk::SurfaceTransformFlagsKHR::ROTATE_270, 3),
        ] {
            c.current_transform = transform;
            let p = android_display_plan(plan_surface(c, &[FORMAT], MODES, c.current_extent).unwrap().unwrap()).unwrap();
            assert_eq!(p.display_extent, c.current_extent);
            assert_eq!(p.rotation, turn);
            assert_eq!(p.transform, transform);
            assert_eq!((p.extent.width, p.extent.height), if turn % 2 == 1 { (810, 1755) } else { (1755, 810) });
            game.suspend();
            assert!(game.paused);
            assert!(game.prepare_frame(p.display_extent.width, p.display_extent.height, 0., |_| {}));
            let center = crate::ui_layout::PauseLayout::new(game.layout).left[0].center * game.unit;
            game.touch(0, center.x, center.y, true);
            game.touch(0, center.x, center.y, false);
            assert!(!game.paused, "Continue must accept display-coordinate touch after turn {turn}");
        }
    }
    #[test]
    fn zero_native_window_defers() {
        assert!(plan_surface(
            caps(),
            &[FORMAT],
            MODES,
            vk::Extent2D {
                width: 0,
                height: 0
            }
        )
        .unwrap()
        .is_none());
        let mut c = caps();
        c.current_extent = vk::Extent2D {
            width: 0,
            height: 0,
        };
        assert!(plan_surface(
            c,
            &[FORMAT],
            MODES,
            vk::Extent2D {
                width: 720,
                height: 720
            }
        )
        .unwrap()
        .is_none());
    }
    #[test]
    fn invalid_color_and_present_fail_closed() {
        assert!(plan_surface(
            caps(),
            &[],
            MODES,
            vk::Extent2D {
                width: 640,
                height: 480
            }
        )
        .is_err());
        assert!(plan_surface(
            caps(),
            &[FORMAT],
            &[vk::PresentModeKHR::IMMEDIATE],
            vk::Extent2D {
                width: 640,
                height: 480
            }
        )
        .is_err());
    }
    #[test]
    fn cap_image_count_and_alpha() {
        let mut c = caps();
        c.max_image_count = 2;
        c.supported_composite_alpha = vk::CompositeAlphaFlagsKHR::INHERIT;
        let p = plan_surface(
            c,
            &[FORMAT],
            MODES,
            vk::Extent2D {
                width: 640,
                height: 480,
            },
        )
        .unwrap()
        .unwrap();
        assert_eq!(p.image_count, 2);
        assert_eq!(p.composite, vk::CompositeAlphaFlagsKHR::INHERIT);
        c.max_image_count = 0;
        assert_eq!(
            plan_surface(
                c,
                &[FORMAT],
                MODES,
                vk::Extent2D {
                    width: 640,
                    height: 480
                }
            )
            .unwrap()
            .unwrap()
            .image_count,
            3
        );
    }
}

/// Run a brief explicit Android calibration. The caller must hold the native
/// window live on its acknowledged presenter thread. On return, all Vulkan
/// objects (including the surface) are gone; EGL can safely claim the window.
/// Does not update game state, touch settings or alter rendering resolution.
///
/// # Safety
/// Same live ANativeWindow and exclusive ownership requirement as
/// Context::android_present. Only the opt-in experimental NativeActivity calls
/// this function. Physical-device execution is still required for acceptance.
#[cfg(target_os = "android")]
pub unsafe fn android_calibration(
    window: *mut std::ffi::c_void,
    width: u32,
    height: u32,
) -> LabResult<PresentStats> {
    if width == 0 || height == 0 {
        return Err("native window temporarily has no extent".into());
    }
    let ctx = Context::android_present(window)?;
    let mut p = Presenter::new(&ctx)?;
    let started = std::time::Instant::now();
    for _ in 0..24 {
        if started.elapsed() > std::time::Duration::from_millis(750) {
            break;
        }
        let _ = p.frame(vk::Extent2D { width, height })?;
        if p.stats.presented >= 4 {
            break;
        }
    }
    if p.stats.presented < 4 {
        return Err(format!("only {} calibration presents", p.stats.presented));
    }
    let stats = p.stats;
    p.suspend()?;
    drop(p);
    drop(ctx);
    Ok(stats)
}
