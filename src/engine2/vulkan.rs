//! Native Vulkan 1.0 baseline, deliberately opt-in. The lab performs a real
//! compute dispatch and creates correctly ordered indirect-draw records.
//! WSI calibration remains opt-in; no gameplay GLES replacement is enabled.
pub mod wsi;
mod display_timing;
pub mod material;
use super::{
    culling::{Candidate, DrawCommand, PlaneSet},
    graph::{Access, Graph, Pass},
};
use ash::{khr, vk, Device, Entry, Instance};
use std::{ffi::CStr, io::Cursor, mem::size_of, ptr};

type LabResult<T> = Result<T, String>;
fn err(e: impl std::fmt::Debug) -> String {
    format!("{e:?}")
}

#[derive(Debug, Clone)]
pub struct Capabilities {
    pub name: String,
    pub api_version: u32,
    pub device_type: vk::PhysicalDeviceType,
    pub queue_family: u32,
    pub timestamp_valid_bits: u32,
    pub timestamp_period_ns: f32,
    pub multi_draw_indirect: bool,
    pub indirect_first_instance: bool,
    #[cfg(feature="astc-textures")]
    pub astc_ldr: bool,
    pub max_indirect_count: u32,
    pub max_storage_bytes: u32,
    pub max_workgroups: u32,
}
struct InstanceOwner {
    // Entry owns the library; keep it alive longer than the instance.
    _entry: Entry,
    instance: Instance,
    surface: Option<(khr::surface::Instance, vk::SurfaceKHR)>,
}
impl Drop for InstanceOwner {
    fn drop(&mut self) {
        unsafe {
            if let Some((loader, surface)) = &self.surface {
                loader.destroy_surface(*surface, None);
            }
            self.instance.destroy_instance(None)
        }
    }
}
#[cfg(any(test,target_os="android"))]
fn cache_header_matches(bytes:&[u8],vendor:u32,device:u32,uuid:[u8;16])->bool{
    if bytes.len()<32||bytes.len()>16*1024*1024{return false}
    let read=|i:usize|u32::from_ne_bytes(bytes[i..i+4].try_into().unwrap());
    let size=read(0) as usize;
    size>=32&&size<=bytes.len()&&read(4)==1&&read(8)==vendor&&read(12)==device&&bytes[16..32]==uuid
}
#[test]
fn rejects_foreign_or_truncated_pipeline_cache(){
    let mut data=vec![];for n in [32u32,1,0x1234,42]{data.extend_from_slice(&n.to_ne_bytes());}data.extend_from_slice(&[7u8;16]);
    assert!(cache_header_matches(&data,0x1234,42,[7;16]));
    assert!(!cache_header_matches(&data,0x1234,43,[7;16]));
    assert!(!cache_header_matches(&data[..31],0x1234,42,[7;16]));
    assert!(!cache_header_matches(&data,0x1234,42,[8;16]));
}
pub struct Context {
    owner: InstanceOwner,
    device: Device,
    queue: vk::Queue,
    memory: vk::PhysicalDeviceMemoryProperties,
    rgba8_color: bool,
    display_timing:bool,
    pipeline_cache:vk::PipelineCache,
    #[cfg(target_os="android")]
    pipeline_cache_path:Option<std::path::PathBuf>,
    physical: vk::PhysicalDevice,
    pub caps: Capabilities,
    _not_sync: std::marker::PhantomData<std::cell::Cell<()>>,
}
impl Drop for Context {
    fn drop(&mut self) {
        unsafe {
            let _ = self.device.device_wait_idle();
            #[cfg(target_os="android")]
            self.flush_pipeline_cache();
            self.device.destroy_pipeline_cache(self.pipeline_cache,None);
            self.device.destroy_device(None);
        }
    }
}
impl Context {
    pub fn new() -> LabResult<Self> {
        Self::from_owner(Self::make_instance(&[])?)
    }
    fn make_instance(extensions: &[&CStr]) -> LabResult<InstanceOwner> {
        unsafe {
            let entry = Entry::load().map_err(err)?;
            let supported = entry
                .enumerate_instance_extension_properties(None)
                .map_err(err)?;
            for &wanted in extensions {
                if !supported
                    .iter()
                    .any(|x| CStr::from_ptr(x.extension_name.as_ptr()) == wanted)
                {
                    return Err(format!("missing Vulkan instance extension {wanted:?}"));
                }
            }
            let names: Vec<_> = extensions.iter().map(|x| x.as_ptr()).collect();
            let app = vk::ApplicationInfo::default()
                .application_name(c"VEYRA Engine 2 lab")
                .engine_name(c"VEYRA Engine 2")
                .api_version(vk::API_VERSION_1_0);
            let instance = entry
                .create_instance(
                    &vk::InstanceCreateInfo::default()
                        .application_info(&app)
                        .enabled_extension_names(&names),
                    None,
                )
                .map_err(err)?;
            Ok(InstanceOwner {
                _entry: entry,
                instance,
                surface: None,
            })
        }
    }
    fn from_owner(owner: InstanceOwner) -> LabResult<Self> {
        unsafe {
            let i = &owner.instance;
            let mut devices = Vec::new();
            for physical in i.enumerate_physical_devices().map_err(err)? {
                if owner.surface.is_some()
                    && !i
                        .enumerate_device_extension_properties(physical)
                        .map_err(err)?
                        .iter()
                        .any(|x| CStr::from_ptr(x.extension_name.as_ptr()) == khr::swapchain::NAME)
                {
                    continue;
                }
                let props = i.get_physical_device_properties(physical);
                let features = i.get_physical_device_features(physical);
                let memory = i.get_physical_device_memory_properties(physical);
                let l = props.limits;
                // Keep baseline compatible with Android 1.0; no extension
                // assumption, no mandatory multi-draw feature.
                if l.max_compute_work_group_invocations < 64
                    || l.max_compute_work_group_size[0] < 64
                    || l.max_push_constants_size < 100
                    || l.max_per_stage_descriptor_storage_buffers < 2
                    || l.max_storage_buffer_range < 48
                    || !memory.memory_types[..memory.memory_type_count as usize]
                        .iter()
                        .any(|m| {
                            m.property_flags.contains(
                                vk::MemoryPropertyFlags::HOST_VISIBLE
                                    | vk::MemoryPropertyFlags::HOST_COHERENT,
                            )
                        })
                {
                    continue;
                }
                for (j, q) in i
                    .get_physical_device_queue_family_properties(physical)
                    .iter()
                    .enumerate()
                {
                    if q.queue_count == 0
                        || !q
                            .queue_flags
                            .contains(vk::QueueFlags::GRAPHICS | vk::QueueFlags::COMPUTE)
                    {
                        continue;
                    }
                    if let Some((loader, surface)) = &owner.surface {
                        if !loader
                            .get_physical_device_surface_support(physical, j as u32, *surface)
                            .map_err(err)?
                        {
                            continue;
                        }
                        let caps = loader
                            .get_physical_device_surface_capabilities(physical, *surface)
                            .map_err(err)?;
                        if !caps
                            .supported_usage_flags
                            .contains(vk::ImageUsageFlags::COLOR_ATTACHMENT)
                        {
                            continue;
                        }
                        if loader
                            .get_physical_device_surface_formats(physical, *surface)
                            .map_err(err)?
                            .is_empty()
                        {
                            continue;
                        }
                        if !loader
                            .get_physical_device_surface_present_modes(physical, *surface)
                            .map_err(err)?
                            .contains(&vk::PresentModeKHR::FIFO)
                        {
                            continue;
                        }
                    }
                    let score = match props.device_type {
                        vk::PhysicalDeviceType::DISCRETE_GPU => 40,
                        vk::PhysicalDeviceType::INTEGRATED_GPU => 30,
                        vk::PhysicalDeviceType::VIRTUAL_GPU => 20,
                        vk::PhysicalDeviceType::CPU => 10,
                        _ => 0,
                    };
                    devices.push((score, physical, j as u32, props, features, memory));
                    break;
                }
            }
            devices.sort_by_key(|d| std::cmp::Reverse(d.0));
            let (_, physical, family, props, features, memory) = devices
                .into_iter()
                .next()
                .ok_or("no compatible Vulkan graphics+compute device")?;
            let priorities = [1.0];
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&priorities)];
            let enabled = vk::PhysicalDeviceFeatures::default()
                .multi_draw_indirect(features.multi_draw_indirect != 0)
                .draw_indirect_first_instance(features.draw_indirect_first_instance != 0);
            #[cfg(feature="astc-textures")]
            let enabled=enabled.texture_compression_astc_ldr(features.texture_compression_astc_ldr != 0);
            // Optional Android compositor timestamps; do not advertise an
            // emulated/headless display as physical hardware. No requirement
            // on old drivers and no change to the fallback graphics path.
            let display_timing=cfg!(target_os="android") && owner.surface.is_some() &&
                i.enumerate_device_extension_properties(physical).map_err(err)?.iter().any(|x|CStr::from_ptr(x.extension_name.as_ptr())==ash::google::display_timing::NAME);
            let mut names=Vec::new();
            if owner.surface.is_some(){names.push(khr::swapchain::NAME.as_ptr());}
            if display_timing{names.push(ash::google::display_timing::NAME.as_ptr());}
            let device = i
                .create_device(
                    physical,
                    &vk::DeviceCreateInfo::default()
                        .queue_create_infos(&queues)
                        .enabled_features(&enabled)
                        .enabled_extension_names(&names),
                    None,
                )
                .map_err(err)?;
            let queue = device.get_device_queue(family, 0);
            // Shared render-thread pipeline cache, optional on low-end drivers.
            let pipeline_cache=device.create_pipeline_cache(&vk::PipelineCacheCreateInfo::default(),None).unwrap_or(vk::PipelineCache::null());
            let rgba8_color = i
                .get_physical_device_format_properties(physical, vk::Format::R8G8B8A8_UNORM)
                .optimal_tiling_features
                .contains(
                    vk::FormatFeatureFlags::COLOR_ATTACHMENT | vk::FormatFeatureFlags::TRANSFER_SRC,
                );
            let caps = Capabilities {
                name: CStr::from_ptr(props.device_name.as_ptr())
                    .to_string_lossy()
                    .into_owned(),
                api_version: props.api_version,
                device_type: props.device_type,
                queue_family: family,
                timestamp_valid_bits: i.get_physical_device_queue_family_properties(physical)
                    [family as usize]
                    .timestamp_valid_bits,
                timestamp_period_ns: props.limits.timestamp_period,
                multi_draw_indirect: features.multi_draw_indirect != 0,
                indirect_first_instance: features.draw_indirect_first_instance != 0,
                #[cfg(feature="astc-textures")]
                astc_ldr: features.texture_compression_astc_ldr != 0,
                max_indirect_count: props.limits.max_draw_indirect_count,
                max_storage_bytes: props.limits.max_storage_buffer_range,
                max_workgroups: props.limits.max_compute_work_group_count[0],
            };
            Ok(Self {
                owner,
                device,
                queue,
                memory,
                rgba8_color,
                display_timing,
                pipeline_cache,
                #[cfg(target_os="android")]
                pipeline_cache_path:None,
                physical,
                caps,
                _not_sync: std::marker::PhantomData,
            })
        }
    }
    #[cfg(target_os="android")]
    pub(crate) fn load_pipeline_cache(&mut self,path:std::path::PathBuf){
        self.pipeline_cache_path=Some(path.clone());
        let Ok(meta)=std::fs::metadata(&path)else{return};
        if meta.len()>16*1024*1024{return}
        let Ok(bytes)=std::fs::read(&path)else{return};
        let props=unsafe{self.owner.instance.get_physical_device_properties(self.physical)};
        if !cache_header_matches(&bytes,props.vendor_id,props.device_id,props.pipeline_cache_uuid){return}
        if let Ok(cache)=unsafe{self.device.create_pipeline_cache(&vk::PipelineCacheCreateInfo::default().initial_data(&bytes),None)}{
            unsafe{self.device.destroy_pipeline_cache(self.pipeline_cache,None);}
            self.pipeline_cache=cache;
        }
    }
    #[cfg(target_os="android")]
    pub(crate) fn flush_pipeline_cache(&self){
        let Some(path)=self.pipeline_cache_path.as_ref()else{return};
        if self.pipeline_cache==vk::PipelineCache::null(){return}
        let Ok(bytes)=(unsafe{self.device.get_pipeline_cache_data(self.pipeline_cache)})else{return};
        if bytes.len()>16*1024*1024{return}
        let temp=path.with_extension("tmp");
        if std::fs::write(&temp,bytes).is_ok(){let _=std::fs::rename(&temp,path);}
    }
    // The instance is intentionally kept alive via owner, even though the
    // lab currently uses only the device after capability enumeration.
    pub fn instance_api(&self) -> u32 {
        let _ = &self.owner;
        vk::API_VERSION_1_0
    }
}
struct Buffer<'a> {
    device: &'a Device,
    handle: vk::Buffer,
    memory: vk::DeviceMemory,
    size: u64,
}
impl Drop for Buffer<'_> {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_buffer(self.handle, None);
            if self.memory != vk::DeviceMemory::null() {
                self.device.free_memory(self.memory, None)
            }
        }
    }
}
impl<'a> Buffer<'a> {
    fn new(ctx: &'a Context, size: u64, usage: vk::BufferUsageFlags) -> LabResult<Self> {
        unsafe {
            let d = &ctx.device;
            let handle = d
                .create_buffer(
                    &vk::BufferCreateInfo::default()
                        .size(size)
                        .usage(usage)
                        .sharing_mode(vk::SharingMode::EXCLUSIVE),
                    None,
                )
                .map_err(err)?;
            let mut b = Self {
                device: d,
                handle,
                memory: vk::DeviceMemory::null(),
                size,
            };
            let req = d.get_buffer_memory_requirements(handle);
            let flags =
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
            let index = (0..ctx.memory.memory_type_count)
                .find(|&j| {
                    req.memory_type_bits & (1 << j) != 0
                        && ctx.memory.memory_types[j as usize]
                            .property_flags
                            .contains(flags)
                })
                .ok_or("no host-coherent storage-compatible memory")?;
            b.memory = d
                .allocate_memory(
                    &vk::MemoryAllocateInfo::default()
                        .allocation_size(req.size)
                        .memory_type_index(index),
                    None,
                )
                .map_err(err)?;
            d.bind_buffer_memory(handle, b.memory, 0).map_err(err)?;
            Ok(b)
        }
    }
    fn write_candidates(&self, values: &[Candidate]) -> LabResult<()> {
        let bytes = std::mem::size_of_val(values);
        if bytes as u64 > self.size {
            return Err("candidate buffer overflow".into());
        }
        unsafe {
            let p = self
                .device
                .map_memory(self.memory, 0, bytes as u64, vk::MemoryMapFlags::empty())
                .map_err(err)?;
            ptr::copy_nonoverlapping(values.as_ptr().cast::<u8>(), p.cast::<u8>(), bytes);
            self.device.unmap_memory(self.memory);
        }
        Ok(())
    }
    fn read_commands(&self, count: usize) -> LabResult<Vec<DrawCommand>> {
        let mut out = vec![DrawCommand::default(); count];
        let bytes = std::mem::size_of_val(out.as_slice());
        if bytes as u64 > self.size {
            return Err("command buffer overflow".into());
        }
        unsafe {
            let p = self
                .device
                .map_memory(self.memory, 0, bytes as u64, vk::MemoryMapFlags::empty())
                .map_err(err)?;
            ptr::copy_nonoverlapping(p.cast::<u8>(), out.as_mut_ptr().cast::<u8>(), bytes);
            self.device.unmap_memory(self.memory);
        }
        Ok(out)
    }
}
struct PipelineObjects<'a> {
    device: &'a Device,
    layout: vk::DescriptorSetLayout,
    pool: vk::DescriptorPool,
    pipeline_layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
    module: vk::ShaderModule,
    command_pool: vk::CommandPool,
    fence: vk::Fence,
    queries: vk::QueryPool,
}
impl<'a> PipelineObjects<'a> {
    fn new(device: &'a Device) -> Self {
        Self {
            device,
            layout: vk::DescriptorSetLayout::null(),
            pool: vk::DescriptorPool::null(),
            pipeline_layout: vk::PipelineLayout::null(),
            pipeline: vk::Pipeline::null(),
            module: vk::ShaderModule::null(),
            command_pool: vk::CommandPool::null(),
            fence: vk::Fence::null(),
            queries: vk::QueryPool::null(),
        }
    }
}
impl Drop for PipelineObjects<'_> {
    fn drop(&mut self) {
        unsafe {
            let d = self.device;
            // Dispatch is always fenced before returning, including errors.
            d.destroy_query_pool(self.queries, None);
            d.destroy_fence(self.fence, None);
            d.destroy_command_pool(self.command_pool, None);
            d.destroy_pipeline(self.pipeline, None);
            d.destroy_shader_module(self.module, None);
            d.destroy_pipeline_layout(self.pipeline_layout, None);
            d.destroy_descriptor_pool(self.pool, None);
            d.destroy_descriptor_set_layout(self.layout, None);
        }
    }
}
pub struct ComputeCuller<'a> {
    ctx: &'a Context,
    objects: PipelineObjects<'a>,
    input: Buffer<'a>,
    output: Buffer<'a>,
    set: vk::DescriptorSet,
    command: vk::CommandBuffer,
    capacity: usize,
    last_compute_ns: Option<f64>,
}
impl<'a> ComputeCuller<'a> {
    pub fn new(ctx: &'a Context, capacity: usize) -> LabResult<Self> {
        let max_candidates = (ctx.caps.max_storage_bytes as usize / size_of::<Candidate>())
            .min((ctx.caps.max_workgroups as usize).saturating_mul(64))
            .min(u32::MAX as usize);
        if capacity == 0 || capacity > max_candidates {
            return Err(format!(
                "invalid culling capacity {capacity}, limit {max_candidates}"
            ));
        }
        let input = Buffer::new(
            ctx,
            (capacity * size_of::<Candidate>()) as u64,
            vk::BufferUsageFlags::STORAGE_BUFFER,
        )?;
        let output = Buffer::new(
            ctx,
            (capacity * size_of::<DrawCommand>()) as u64,
            vk::BufferUsageFlags::STORAGE_BUFFER | vk::BufferUsageFlags::INDIRECT_BUFFER,
        )?;
        let d = &ctx.device;
        let mut objects = PipelineObjects::new(d);
        unsafe {
            let bindings = [0, 1].map(|binding| {
                vk::DescriptorSetLayoutBinding::default()
                    .binding(binding)
                    .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                    .descriptor_count(1)
                    .stage_flags(vk::ShaderStageFlags::COMPUTE)
            });
            objects.layout = d
                .create_descriptor_set_layout(
                    &vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings),
                    None,
                )
                .map_err(err)?;
            let layouts = [objects.layout];
            let range = [vk::PushConstantRange::default()
                .stage_flags(vk::ShaderStageFlags::COMPUTE)
                .size(100)];
            objects.pipeline_layout = d
                .create_pipeline_layout(
                    &vk::PipelineLayoutCreateInfo::default()
                        .set_layouts(&layouts)
                        .push_constant_ranges(&range),
                    None,
                )
                .map_err(err)?;
            let code =
                ash::util::read_spv(&mut Cursor::new(include_bytes!("cull.spv"))).map_err(err)?;
            objects.module = d
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&code), None)
                .map_err(err)?;
            let stage = vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::COMPUTE)
                .module(objects.module)
                .name(c"main");
            match d.create_compute_pipelines(
                ctx.pipeline_cache,
                &[vk::ComputePipelineCreateInfo::default()
                    .stage(stage)
                    .layout(objects.pipeline_layout)],
                None,
            ) {
                Ok(p) => objects.pipeline = p[0],
                Err((partial, e)) => {
                    for p in partial {
                        d.destroy_pipeline(p, None)
                    }
                    return Err(err(e));
                }
            }
            let sizes = [vk::DescriptorPoolSize::default()
                .ty(vk::DescriptorType::STORAGE_BUFFER)
                .descriptor_count(2)];
            objects.pool = d
                .create_descriptor_pool(
                    &vk::DescriptorPoolCreateInfo::default()
                        .max_sets(1)
                        .pool_sizes(&sizes),
                    None,
                )
                .map_err(err)?;
            let set = d
                .allocate_descriptor_sets(
                    &vk::DescriptorSetAllocateInfo::default()
                        .descriptor_pool(objects.pool)
                        .set_layouts(&layouts),
                )
                .map_err(err)?[0];
            let a = [vk::DescriptorBufferInfo::default()
                .buffer(input.handle)
                .range(input.size)];
            let b = [vk::DescriptorBufferInfo::default()
                .buffer(output.handle)
                .range(output.size)];
            let writes = [
                vk::WriteDescriptorSet::default()
                    .dst_set(set)
                    .dst_binding(0)
                    .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                    .buffer_info(&a),
                vk::WriteDescriptorSet::default()
                    .dst_set(set)
                    .dst_binding(1)
                    .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                    .buffer_info(&b),
            ];
            d.update_descriptor_sets(&writes, &[]);
            objects.command_pool = d
                .create_command_pool(
                    &vk::CommandPoolCreateInfo::default()
                        .queue_family_index(ctx.caps.queue_family)
                        .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER),
                    None,
                )
                .map_err(err)?;
            let command = d
                .allocate_command_buffers(
                    &vk::CommandBufferAllocateInfo::default()
                        .command_pool(objects.command_pool)
                        .level(vk::CommandBufferLevel::PRIMARY)
                        .command_buffer_count(1),
                )
                .map_err(err)?[0];
            objects.fence = d
                .create_fence(&vk::FenceCreateInfo::default(), None)
                .map_err(err)?;
            if ctx.caps.timestamp_valid_bits > 0
                && ctx.caps.timestamp_period_ns.is_finite()
                && ctx.caps.timestamp_period_ns > 0.
            {
                objects.queries = d
                    .create_query_pool(
                        &vk::QueryPoolCreateInfo::default()
                            .query_type(vk::QueryType::TIMESTAMP)
                            .query_count(2),
                        None,
                    )
                    .map_err(err)?;
            }
            Ok(Self {
                ctx,
                objects,
                input,
                output,
                set,
                command,
                capacity,
                last_compute_ns: None,
            })
        }
    }
    /// Synchronous readback is for correctness measurements only. Production
    /// graphics will consume the same record buffer via DRAW_INDIRECT without
    /// mapping, using frame fences and device-local allocations.
    pub fn dispatch(
        &mut self,
        planes: &PlaneSet,
        candidates: &[Candidate],
    ) -> LabResult<Vec<DrawCommand>> {
        if candidates.is_empty() {
            self.last_compute_ns = None;
            return Ok(vec![]);
        }
        if candidates.len() > self.capacity {
            return Err("culling dispatch exceeds capacity".into());
        }
        self.input.write_candidates(candidates)?;
        self.begin()?;
        self.record_compute(planes, candidates.len() as u32, Access::HostRead)?;
        self.submit()?;
        self.last_compute_ns = self.compute_duration()?;
        self.output.read_commands(candidates.len())
    }
    /// Queue timestamp delta for the last diagnostic dispatch, if supported.
    /// Never includes application rendering, presentation or CPU upload.
    pub fn last_compute_ns(&self) -> Option<f64> {
        self.last_compute_ns
    }
    fn compute_duration(&self) -> LabResult<Option<f64>> {
        if self.objects.queries == vk::QueryPool::null() {
            return Ok(None);
        }
        let mut ticks = [0u64; 2];
        unsafe {
            self.ctx
                .device
                .get_query_pool_results(
                    self.objects.queries,
                    0,
                    &mut ticks,
                    vk::QueryResultFlags::TYPE_64 | vk::QueryResultFlags::WAIT,
                )
                .map_err(err)?;
        }
        let bits = self.ctx.caps.timestamp_valid_bits.min(64);
        let mask = if bits == 64 {
            u64::MAX
        } else {
            (1u64 << bits) - 1
        };
        Ok(Some(
            (ticks[1].wrapping_sub(ticks[0]) & mask) as f64
                * self.ctx.caps.timestamp_period_ns as f64,
        ))
    }
    fn begin(&mut self) -> LabResult<()> {
        let d = &self.ctx.device;
        unsafe {
            d.reset_fences(&[self.objects.fence]).map_err(err)?;
            d.reset_command_buffer(self.command, vk::CommandBufferResetFlags::empty())
                .map_err(err)?;
            d.begin_command_buffer(
                self.command,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )
            .map_err(err)
        }
    }
    fn record_compute(&self, planes: &PlaneSet, count: u32, consumer: Access) -> LabResult<()> {
        self.record_compute_on(self.command, planes, count, consumer)
    }
    fn record_compute_on(
        &self,
        cmd: vk::CommandBuffer,
        planes: &PlaneSet,
        count: u32,
        consumer: Access,
    ) -> LabResult<()> {
        if count == 0 || count as usize > self.capacity {
            return Err("invalid indirect record count".into());
        }
        let mut constants = [0u8; 100];
        for (i, v) in planes.planes.iter().flatten().enumerate() {
            constants[i * 4..i * 4 + 4].copy_from_slice(&v.to_ne_bytes())
        }
        constants[96..].copy_from_slice(&count.to_ne_bytes());
        let mut graph = Graph::default();
        let input = graph.resource("candidate buffer", false);
        let output = graph.resource("indirect commands", false);
        graph.pass("host upload", &[(input, Access::HostWrite)]);
        let compute = graph.pass(
            "cull",
            &[(input, Access::ComputeRead), (output, Access::ComputeWrite)],
        );
        let read = graph.pass("consume", &[(output, consumer)]);
        let plan = graph.compile().map_err(err)?;
        let d = &self.ctx.device;
        unsafe {
            let barrier = |after: Pass| {
                for edge in plan.barriers.iter().filter(|x| x.after == after) {
                    let (src, src_access) = scope(edge.from);
                    let (dst, dst_access) = scope(edge.to);
                    let buffer = if edge.resource == input {
                        &self.input
                    } else {
                        &self.output
                    };
                    let b = [vk::BufferMemoryBarrier::default()
                        .src_access_mask(src_access)
                        .dst_access_mask(dst_access)
                        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                        .buffer(buffer.handle)
                        .size(buffer.size)];
                    d.cmd_pipeline_barrier(
                        cmd,
                        src,
                        dst,
                        vk::DependencyFlags::empty(),
                        &[],
                        &b,
                        &[],
                    );
                }
            };
            if self.objects.queries != vk::QueryPool::null() {
                d.cmd_reset_query_pool(cmd, self.objects.queries, 0, 2);
                d.cmd_write_timestamp(
                    cmd,
                    vk::PipelineStageFlags::TOP_OF_PIPE,
                    self.objects.queries,
                    0,
                );
            }
            barrier(compute);
            d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::COMPUTE, self.objects.pipeline);
            d.cmd_bind_descriptor_sets(
                cmd,
                vk::PipelineBindPoint::COMPUTE,
                self.objects.pipeline_layout,
                0,
                &[self.set],
                &[],
            );
            d.cmd_push_constants(
                cmd,
                self.objects.pipeline_layout,
                vk::ShaderStageFlags::COMPUTE,
                0,
                &constants,
            );
            d.cmd_dispatch(cmd, count.div_ceil(64), 1, 1);
            barrier(read);
            if self.objects.queries != vk::QueryPool::null() {
                d.cmd_write_timestamp(
                    cmd,
                    vk::PipelineStageFlags::BOTTOM_OF_PIPE,
                    self.objects.queries,
                    1,
                );
            }
        }
        Ok(())
    }
    fn submit(&mut self) -> LabResult<()> {
        let d = &self.ctx.device;
        unsafe {
            d.end_command_buffer(self.command).map_err(err)?;
            let cmds = [self.command];
            d.queue_submit(
                self.ctx.queue,
                &[vk::SubmitInfo::default().command_buffers(&cmds)],
                self.objects.fence,
            )
            .map_err(err)?;
            if let Err(e) = d.wait_for_fences(&[self.objects.fence], true, u64::MAX) {
                let _ = d.device_wait_idle();
                return Err(err(e));
            }
        }
        Ok(())
    }
}

fn scope(access: Access) -> (vk::PipelineStageFlags, vk::AccessFlags) {
    use Access::*;
    match access {
        HostWrite => (vk::PipelineStageFlags::HOST, vk::AccessFlags::HOST_WRITE),
        HostRead => (vk::PipelineStageFlags::HOST, vk::AccessFlags::HOST_READ),
        ComputeRead => (
            vk::PipelineStageFlags::COMPUTE_SHADER,
            vk::AccessFlags::SHADER_READ,
        ),
        ComputeWrite => (
            vk::PipelineStageFlags::COMPUTE_SHADER,
            vk::AccessFlags::SHADER_WRITE,
        ),
        IndirectRead => (
            vk::PipelineStageFlags::DRAW_INDIRECT,
            vk::AccessFlags::INDIRECT_COMMAND_READ,
        ),
        _ => unreachable!("only buffer compute graph uses this barrier mapper"),
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct ProbeVertex {
    pos: [f32; 3],
    color: [f32; 3],
}
const W: u32 = 256;
const H: u32 = 128;
const PIXELS: usize = (W * H * 4) as usize;
struct RasterObjects<'a> {
    d: &'a Device,
    image: vk::Image,
    memory: vk::DeviceMemory,
    view: vk::ImageView,
    render_pass: vk::RenderPass,
    framebuffer: vk::Framebuffer,
    pipeline_layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
    vertex: vk::ShaderModule,
    fragment: vk::ShaderModule,
    cache: vk::PipelineCache,
}
impl Drop for RasterObjects<'_> {
    fn drop(&mut self) {
        unsafe {
            self.d.destroy_pipeline(self.pipeline, None);
            self.d.destroy_pipeline_cache(self.cache, None);
            self.d.destroy_shader_module(self.vertex, None);
            self.d.destroy_shader_module(self.fragment, None);
            self.d.destroy_pipeline_layout(self.pipeline_layout, None);
            self.d.destroy_framebuffer(self.framebuffer, None);
            self.d.destroy_render_pass(self.render_pass, None);
            self.d.destroy_image_view(self.view, None);
            self.d.destroy_image(self.image, None);
            self.d.free_memory(self.memory, None);
        }
    }
}
impl<'a> RasterObjects<'a> {
    fn new(ctx: &'a Context) -> LabResult<Self> {
        if !ctx.rgba8_color {
            return Err("RGBA8 color/transfer format unavailable".into());
        }
        let d = &ctx.device;
        let mut a = Self {
            d,
            image: vk::Image::null(),
            memory: vk::DeviceMemory::null(),
            view: vk::ImageView::null(),
            render_pass: vk::RenderPass::null(),
            framebuffer: vk::Framebuffer::null(),
            pipeline_layout: vk::PipelineLayout::null(),
            pipeline: vk::Pipeline::null(),
            vertex: vk::ShaderModule::null(),
            fragment: vk::ShaderModule::null(),
            cache: vk::PipelineCache::null(),
        };
        let format = vk::Format::R8G8B8A8_UNORM;
        let extent = vk::Extent3D {
            width: W,
            height: H,
            depth: 1,
        };
        let subrange = vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(1)
            .layer_count(1);
        unsafe {
            a.image = d
                .create_image(
                    &vk::ImageCreateInfo::default()
                        .image_type(vk::ImageType::TYPE_2D)
                        .format(format)
                        .extent(extent)
                        .mip_levels(1)
                        .array_layers(1)
                        .samples(vk::SampleCountFlags::TYPE_1)
                        .tiling(vk::ImageTiling::OPTIMAL)
                        .usage(
                            vk::ImageUsageFlags::COLOR_ATTACHMENT
                                | vk::ImageUsageFlags::TRANSFER_SRC,
                        )
                        .sharing_mode(vk::SharingMode::EXCLUSIVE)
                        .initial_layout(vk::ImageLayout::UNDEFINED),
                    None,
                )
                .map_err(err)?;
            let req = d.get_image_memory_requirements(a.image);
            let valid = |j: u32| req.memory_type_bits & (1 << j) != 0;
            let index = (0..ctx.memory.memory_type_count)
                .find(|&j| {
                    valid(j)
                        && ctx.memory.memory_types[j as usize]
                            .property_flags
                            .contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
                })
                .or_else(|| (0..ctx.memory.memory_type_count).find(|&j| valid(j)))
                .ok_or("no image memory")?;
            a.memory = d
                .allocate_memory(
                    &vk::MemoryAllocateInfo::default()
                        .allocation_size(req.size)
                        .memory_type_index(index),
                    None,
                )
                .map_err(err)?;
            d.bind_image_memory(a.image, a.memory, 0).map_err(err)?;
            a.view = d
                .create_image_view(
                    &vk::ImageViewCreateInfo::default()
                        .image(a.image)
                        .view_type(vk::ImageViewType::TYPE_2D)
                        .format(format)
                        .subresource_range(subrange),
                    None,
                )
                .map_err(err)?;
            let attachments = [vk::AttachmentDescription::default()
                .format(format)
                .samples(vk::SampleCountFlags::TYPE_1)
                .load_op(vk::AttachmentLoadOp::CLEAR)
                .store_op(vk::AttachmentStoreOp::STORE)
                .initial_layout(vk::ImageLayout::UNDEFINED)
                .final_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL)];
            let color = [vk::AttachmentReference {
                attachment: 0,
                layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
            }];
            let subpasses = [vk::SubpassDescription::default()
                .pipeline_bind_point(vk::PipelineBindPoint::GRAPHICS)
                .color_attachments(&color)];
            let deps = [
                vk::SubpassDependency::default()
                    .src_subpass(vk::SUBPASS_EXTERNAL)
                    .dst_subpass(0)
                    .src_stage_mask(vk::PipelineStageFlags::TOP_OF_PIPE)
                    .dst_stage_mask(vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT)
                    .dst_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE),
                vk::SubpassDependency::default()
                    .src_subpass(0)
                    .dst_subpass(vk::SUBPASS_EXTERNAL)
                    .src_stage_mask(vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT)
                    .dst_stage_mask(vk::PipelineStageFlags::TRANSFER)
                    .src_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE)
                    .dst_access_mask(vk::AccessFlags::TRANSFER_READ),
            ];
            a.render_pass = d
                .create_render_pass(
                    &vk::RenderPassCreateInfo::default()
                        .attachments(&attachments)
                        .subpasses(&subpasses)
                        .dependencies(&deps),
                    None,
                )
                .map_err(err)?;
            a.framebuffer = d
                .create_framebuffer(
                    &vk::FramebufferCreateInfo::default()
                        .render_pass(a.render_pass)
                        .attachments(&[a.view])
                        .width(W)
                        .height(H)
                        .layers(1),
                    None,
                )
                .map_err(err)?;
            let code = ash::util::read_spv(&mut Cursor::new(include_bytes!("vulkan_lab.vert.spv")))
                .map_err(err)?;
            a.vertex = d
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&code), None)
                .map_err(err)?;
            let code = ash::util::read_spv(&mut Cursor::new(include_bytes!("vulkan_lab.frag.spv")))
                .map_err(err)?;
            a.fragment = d
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&code), None)
                .map_err(err)?;
            a.pipeline_layout = d
                .create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default(), None)
                .map_err(err)?;
            a.cache = d
                .create_pipeline_cache(&vk::PipelineCacheCreateInfo::default(), None)
                .map_err(err)?;
            let stages = [
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::VERTEX)
                    .module(a.vertex)
                    .name(c"main"),
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::FRAGMENT)
                    .module(a.fragment)
                    .name(c"main"),
            ];
            let binding = [vk::VertexInputBindingDescription {
                binding: 0,
                stride: size_of::<ProbeVertex>() as u32,
                input_rate: vk::VertexInputRate::VERTEX,
            }];
            let attr = [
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
            let input = vk::PipelineVertexInputStateCreateInfo::default()
                .vertex_binding_descriptions(&binding)
                .vertex_attribute_descriptions(&attr);
            let assembly = vk::PipelineInputAssemblyStateCreateInfo::default()
                .topology(vk::PrimitiveTopology::TRIANGLE_LIST);
            let viewport = [vk::Viewport {
                x: 0.,
                y: 0.,
                width: W as f32,
                height: H as f32,
                min_depth: 0.,
                max_depth: 1.,
            }];
            let rect = [vk::Rect2D {
                offset: vk::Offset2D { x: 0, y: 0 },
                extent: vk::Extent2D {
                    width: W,
                    height: H,
                },
            }];
            let vp = vk::PipelineViewportStateCreateInfo::default()
                .viewports(&viewport)
                .scissors(&rect);
            let raster = vk::PipelineRasterizationStateCreateInfo::default()
                .polygon_mode(vk::PolygonMode::FILL)
                .cull_mode(vk::CullModeFlags::NONE)
                .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
                .line_width(1.);
            let ms = vk::PipelineMultisampleStateCreateInfo::default()
                .rasterization_samples(vk::SampleCountFlags::TYPE_1);
            let blend = [vk::PipelineColorBlendAttachmentState::default()
                .color_write_mask(vk::ColorComponentFlags::RGBA)];
            let blend_state = vk::PipelineColorBlendStateCreateInfo::default().attachments(&blend);
            match d.create_graphics_pipelines(
                a.cache,
                &[vk::GraphicsPipelineCreateInfo::default()
                    .stages(&stages)
                    .vertex_input_state(&input)
                    .input_assembly_state(&assembly)
                    .viewport_state(&vp)
                    .rasterization_state(&raster)
                    .multisample_state(&ms)
                    .color_blend_state(&blend_state)
                    .layout(a.pipeline_layout)
                    .render_pass(a.render_pass)
                    .subpass(0)],
                None,
            ) {
                Ok(p) => a.pipeline = p[0],
                Err((partial, e)) => {
                    for p in partial {
                        d.destroy_pipeline(p, None)
                    }
                    return Err(err(e));
                }
            }
        }
        Ok(a)
    }
}
impl Buffer<'_> {
    fn write_bytes(&self, bytes: &[u8]) -> LabResult<()> {
        assert!(!bytes.is_empty());
        if bytes.len() as u64 > self.size {
            return Err("buffer write overflow".into());
        }
        unsafe {
            let p = self
                .device
                .map_memory(
                    self.memory,
                    0,
                    bytes.len() as u64,
                    vk::MemoryMapFlags::empty(),
                )
                .map_err(err)?;
            ptr::copy_nonoverlapping(bytes.as_ptr(), p.cast::<u8>(), bytes.len());
            self.device.unmap_memory(self.memory);
        }
        Ok(())
    }
    fn read_rgba(&self) -> LabResult<Vec<u8>> {
        assert_eq!(self.size, PIXELS as u64);
        let mut bytes = vec![0u8; PIXELS];
        unsafe {
            let p = self
                .device
                .map_memory(self.memory, 0, self.size, vk::MemoryMapFlags::empty())
                .map_err(err)?;
            ptr::copy_nonoverlapping(p.cast::<u8>(), bytes.as_mut_ptr(), PIXELS);
            self.device.unmap_memory(self.memory);
        }
        Ok(bytes)
    }
}
#[derive(Debug)]
pub struct RasterEvidence {
    pub draws: usize,
    pub rejected: usize,
    pub colored_pixels: usize,
    pub rgba_hash: u64,
    pub pipeline_cache_bytes: usize,
}
/// Proof of zero-copy GPU command consumption: compute writes an indirect
/// buffer, a graphics pipeline consumes it in the *same command buffer*;
/// compare all RGBA bytes with an uncullled, direct draw reference.
pub fn verify_indirect_raster(ctx: &Context) -> LabResult<RasterEvidence> {
    use super::culling::ClipDepth;
    use glam::{Mat4, Vec3};
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let mut candidates = Vec::new();
    // Include edge-crossing triangles and overlapping geometry in a stable
    // order, so incorrect culling or reordered draw IDs become visible.
    for y in -6..=6 {
        for x in -14..=14 {
            let center = Vec3::new(x as f32 * 0.16, y as f32 * 0.19, 0.5);
            let ps = [
                center + Vec3::new(-0.09, -0.10, 0.),
                center + Vec3::new(0.13, -0.10, 0.),
                center + Vec3::new(0., 0.13, 0.),
            ];
            let lo = ps[0].min(ps[1]).min(ps[2]);
            let hi = ps[0].max(ps[1]).max(ps[2]);
            let i = vertices.len() as u32;
            let c = [(x + 14) as f32 / 28., (y + 6) as f32 / 12., 0.75];
            vertices.extend(ps.map(|p| ProbeVertex {
                pos: p.to_array(),
                color: c,
            }));
            candidates.push(Candidate::new(lo, hi, 3, indices.len() as u32));
            indices.extend([i, i + 1, i + 2]);
        }
    }
    let vertex = Buffer::new(
        ctx,
        std::mem::size_of_val(vertices.as_slice()) as u64,
        vk::BufferUsageFlags::VERTEX_BUFFER,
    )?;
    let vertex_bytes: Vec<u8> = vertices
        .iter()
        .flat_map(|v| v.pos.into_iter().chain(v.color).flat_map(f32::to_ne_bytes))
        .collect();
    vertex.write_bytes(&vertex_bytes)?;
    let index = Buffer::new(
        ctx,
        std::mem::size_of_val(indices.as_slice()) as u64,
        vk::BufferUsageFlags::INDEX_BUFFER,
    )?;
    let index_bytes: Vec<u8> = indices.iter().flat_map(|i| i.to_ne_bytes()).collect();
    index.write_bytes(&index_bytes)?;
    let readback = Buffer::new(ctx, PIXELS as u64, vk::BufferUsageFlags::TRANSFER_DST)?;
    let target = RasterObjects::new(ctx)?;
    let mut culler = ComputeCuller::new(ctx, candidates.len())?;
    culler.input.write_candidates(&candidates)?;
    let planes = PlaneSet::from_matrix(Mat4::IDENTITY, ClipDepth::VulkanZeroToOne);
    let d = &ctx.device;
    let mut capture = |indirect: bool, force_single: bool| -> LabResult<Vec<u8>> {
        culler.begin()?;
        if indirect {
            culler.record_compute(&planes, candidates.len() as u32, Access::IndirectRead)?;
        }
        let cmd = culler.command;
        unsafe {
            let host = [vk::MemoryBarrier::default()
                .src_access_mask(vk::AccessFlags::HOST_WRITE)
                .dst_access_mask(
                    vk::AccessFlags::VERTEX_ATTRIBUTE_READ | vk::AccessFlags::INDEX_READ,
                )];
            d.cmd_pipeline_barrier(
                cmd,
                vk::PipelineStageFlags::HOST,
                vk::PipelineStageFlags::VERTEX_INPUT,
                vk::DependencyFlags::empty(),
                &host,
                &[],
                &[],
            );
            let clear = [vk::ClearValue {
                color: vk::ClearColorValue {
                    float32: [0., 0., 0., 1.],
                },
            }];
            d.cmd_begin_render_pass(
                cmd,
                &vk::RenderPassBeginInfo::default()
                    .render_pass(target.render_pass)
                    .framebuffer(target.framebuffer)
                    .render_area(vk::Rect2D {
                        offset: vk::Offset2D { x: 0, y: 0 },
                        extent: vk::Extent2D {
                            width: W,
                            height: H,
                        },
                    })
                    .clear_values(&clear),
                vk::SubpassContents::INLINE,
            );
            d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, target.pipeline);
            d.cmd_bind_vertex_buffers(cmd, 0, &[vertex.handle], &[0]);
            d.cmd_bind_index_buffer(cmd, index.handle, 0, vk::IndexType::UINT32);
            if indirect {
                let mut offset = 0usize;
                let max = if ctx.caps.multi_draw_indirect && !force_single {
                    ctx.caps.max_indirect_count.max(1) as usize
                } else {
                    1
                };
                while offset < candidates.len() {
                    let n = (candidates.len() - offset).min(max);
                    d.cmd_draw_indexed_indirect(
                        cmd,
                        culler.output.handle,
                        (offset * size_of::<DrawCommand>()) as u64,
                        n as u32,
                        size_of::<DrawCommand>() as u32,
                    );
                    offset += n;
                }
            } else {
                for c in &candidates {
                    d.cmd_draw_indexed(cmd, c.index_count, 1, c.first_index, c.vertex_offset, 0);
                }
            }
            d.cmd_end_render_pass(cmd);
            let regions = [vk::BufferImageCopy::default()
                .image_subresource(
                    vk::ImageSubresourceLayers::default()
                        .aspect_mask(vk::ImageAspectFlags::COLOR)
                        .layer_count(1),
                )
                .image_extent(vk::Extent3D {
                    width: W,
                    height: H,
                    depth: 1,
                })];
            d.cmd_copy_image_to_buffer(
                cmd,
                target.image,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                readback.handle,
                &regions,
            );
            let transfer = [vk::MemoryBarrier::default()
                .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                .dst_access_mask(vk::AccessFlags::HOST_READ)];
            d.cmd_pipeline_barrier(
                cmd,
                vk::PipelineStageFlags::TRANSFER,
                vk::PipelineStageFlags::HOST,
                vk::DependencyFlags::empty(),
                &transfer,
                &[],
                &[],
            );
        }
        culler.submit()?;
        readback.read_rgba()
    };
    let reference = capture(false, false)?;
    let computed = capture(true, false)?;
    // Repeat to catch command buffer/pool and attachment reuse issues.
    let repeated = capture(true, false)?;
    let fallback = capture(true, true)?;
    if reference != computed || computed != repeated || computed != fallback {
        return Err("GPU indirect raster differs from reference".into());
    }
    let colored_pixels = reference
        .chunks_exact(4)
        .filter(|p| p[..3] != [0, 0, 0])
        .count();
    if colored_pixels < 1000 {
        return Err("unexpected empty GPU raster".into());
    }
    let rejected = planes
        .commands(&candidates)
        .iter()
        .filter(|a| a.index_count == 0)
        .count();
    if rejected == 0 {
        return Err("fixture does not exercise culling".into());
    }
    let rgba_hash = reference.iter().fold(14695981039346656037u64, |h, &b| {
        (h ^ b as u64).wrapping_mul(1099511628211)
    });
    let pipeline_cache_bytes =
        unsafe { d.get_pipeline_cache_data(target.cache).map_err(err)? }.len();
    Ok(RasterEvidence {
        draws: candidates.len(),
        rejected,
        colored_pixels,
        rgba_hash,
        pipeline_cache_bytes,
    })
}
