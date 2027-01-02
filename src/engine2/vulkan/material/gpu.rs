use super::super::Buffer;
use super::*;
mod actors_gpu;
mod city_arena;
mod city_glass;
mod city_prefetch;
mod garage_doors;
mod mixed_layer;
pub(super) use city_arena::CityArena;
use garage_doors::DoorGpu;
use mixed_layer::LayerGpu;
pub(super) use mixed_layer::MixedInput;
mod final_gpu;
mod surfaces;
mod timing;
#[cfg(feature="software-hiz")] mod hiz_gpu;
use super::super::wsi::{FrameOutcome, Presenter};
use actors_gpu::ActorGpu;
pub(super) use final_gpu::DisplayGpu;
use final_gpu::FinalGpu;
use surfaces::SurfaceGpu;
pub(super) use timing::{Sample as GpuSample, PASS_NAMES};

struct Immediate<'a> {
    ctx: &'a Context,
    pool: vk::CommandPool,
    cmd: vk::CommandBuffer,
    fence: vk::Fence,
}
impl Drop for Immediate<'_> {
    fn drop(&mut self) {
        unsafe {
            self.ctx.device.destroy_fence(self.fence, None);
            self.ctx.device.destroy_command_pool(self.pool, None)
        }
    }
}
impl<'a> Immediate<'a> {
    fn new(ctx: &'a Context) -> LabResult<Self> {
        let d = &ctx.device;
        let mut u = Self {
            ctx,
            pool: vk::CommandPool::null(),
            cmd: vk::CommandBuffer::null(),
            fence: vk::Fence::null(),
        };
        unsafe {
            u.pool = d
                .create_command_pool(
                    &vk::CommandPoolCreateInfo::default()
                        .queue_family_index(ctx.caps.queue_family)
                        .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER),
                    None,
                )
                .map_err(err)?;
            u.cmd = d
                .allocate_command_buffers(
                    &vk::CommandBufferAllocateInfo::default()
                        .command_pool(u.pool)
                        .level(vk::CommandBufferLevel::PRIMARY)
                        .command_buffer_count(1),
                )
                .map_err(err)?[0];
            u.fence = d
                .create_fence(&vk::FenceCreateInfo::default(), None)
                .map_err(err)?;
        }
        Ok(u)
    }
    fn run(&mut self, record: impl FnOnce(vk::CommandBuffer) -> LabResult<()>) -> LabResult<()> {
        let d = &self.ctx.device;
        unsafe {
            d.reset_command_buffer(self.cmd, vk::CommandBufferResetFlags::empty())
                .map_err(err)?;
            d.begin_command_buffer(
                self.cmd,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )
            .map_err(err)?;
            record(self.cmd)?;
            d.end_command_buffer(self.cmd).map_err(err)?;
            d.reset_fences(&[self.fence]).map_err(err)?;
            d.queue_submit(
                self.ctx.queue,
                &[vk::SubmitInfo::default().command_buffers(&[self.cmd])],
                self.fence,
            )
            .map_err(err)?;
            if let Err(e) = d.wait_for_fences(&[self.fence], true, u64::MAX) {
                let _ = d.device_wait_idle();
                return Err(err(e));
            }
        }
        Ok(())
    }
}
fn device_memory(ctx: &Context, req: vk::MemoryRequirements) -> LabResult<vk::DeviceMemory> {
    let index = (0..ctx.memory.memory_type_count)
        .find(|&i| {
            req.memory_type_bits & (1 << i) != 0
                && ctx.memory.memory_types[i as usize]
                    .property_flags
                    .contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
        })
        .ok_or("no device-local compatible memory")?;
    unsafe {
        ctx.device
            .allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(req.size)
                    .memory_type_index(index),
                None,
            )
            .map_err(err)
    }
}
struct LocalBuffer<'a> {
    d: &'a Device,
    handle: vk::Buffer,
    memory: vk::DeviceMemory,
}
impl Drop for LocalBuffer<'_> {
    fn drop(&mut self) {
        unsafe {
            self.d.destroy_buffer(self.handle, None);
            self.d.free_memory(self.memory, None)
        }
    }
}
impl<'a> LocalBuffer<'a> {
    fn upload(
        ctx: &'a Context,
        upload: &mut Immediate<'a>,
        bytes: &[u8],
        usage: vk::BufferUsageFlags,
    ) -> LabResult<Self> {
        if bytes.is_empty() {
            return Err("empty GPU geometry".into());
        }
        let input = Buffer::new(ctx, bytes.len() as u64, vk::BufferUsageFlags::TRANSFER_SRC)?;
        input.write_bytes(bytes)?;
        let d = &ctx.device;
        let handle = unsafe {
            d.create_buffer(
                &vk::BufferCreateInfo::default()
                    .size(bytes.len() as u64)
                    .usage(usage | vk::BufferUsageFlags::TRANSFER_DST)
                    .sharing_mode(vk::SharingMode::EXCLUSIVE),
                None,
            )
            .map_err(err)?
        };
        let mut b = Self {
            d,
            handle,
            memory: vk::DeviceMemory::null(),
        };
        unsafe {
            b.memory = device_memory(ctx, d.get_buffer_memory_requirements(handle))?;
            d.bind_buffer_memory(handle, b.memory, 0).map_err(err)?;
        }
        upload.run(|cmd| {
            unsafe {
                d.cmd_copy_buffer(
                    cmd,
                    input.handle,
                    handle,
                    &[vk::BufferCopy {
                        src_offset: 0,
                        dst_offset: 0,
                        size: bytes.len() as u64,
                    }],
                );
                let barrier = [vk::BufferMemoryBarrier::default()
                    .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                    .dst_access_mask(
                        vk::AccessFlags::VERTEX_ATTRIBUTE_READ | vk::AccessFlags::INDEX_READ,
                    )
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .buffer(handle)
                    .size(vk::WHOLE_SIZE)];
                d.cmd_pipeline_barrier(
                    cmd,
                    vk::PipelineStageFlags::TRANSFER,
                    vk::PipelineStageFlags::VERTEX_INPUT,
                    vk::DependencyFlags::empty(),
                    &[],
                    &barrier,
                    &[],
                );
            }
            Ok(())
        })?;
        Ok(b)
    }
}
pub(super) struct GpuMesh<'a> {
    generation: u64,
    vertex: LocalBuffer<'a>,
    index: LocalBuffer<'a>,
    pages: Option<Vec<indexed::IndexPage>>,
    #[cfg(feature="software-hiz")] occluders: crate::engine2::hiz::FaceTable,
    cutout_runs: Vec<std::ops::Range<u32>>,
    material_runs: Vec<MaterialRun>,
    #[cfg(feature="software-meshlets")] meshlet_index: crate::engine2::meshlets::MeshletIndex,
    pub bytes: usize,
    pub index_bytes: usize,
}
/// Split only at triangle-aligned page boundaries. The original candidate
/// bounds are retained for every split (conservative, no new visibility loss).
fn page_commands(pages: &[indexed::IndexPage], source: &[Candidate]) -> Vec<Candidate> {
    let mut result = Vec::new();
    for c in source {
        let mut first = c.first_index as usize;
        let end = first
            .checked_add(c.index_count as usize)
            .expect("draw range");
        let mut page = pages.partition_point(|p| p.first + p.count <= first);
        while first < end {
            let p = pages[page];
            assert!(first >= p.first);
            let last = end.min(p.first + p.count);
            assert_eq!((last - first) % 3, 0);
            result.push(Candidate {
                first_index: first.try_into().unwrap(),
                index_count: (last - first).try_into().unwrap(),
                vertex_offset: c
                    .vertex_offset
                    .checked_add(i32::try_from(p.base).expect("base vertex"))
                    .unwrap(),
                ..*c
            });
            first = last;
            page += 1;
        }
    }
    result
}
/// The source shader uses the last provoking vertex for material ID. Only
/// the union of materials with a color discard can enter the cutout path.
fn mesh_cutouts(geometry:&Geometry, base:u32)->Vec<std::ops::Range<u32>> {
    let mut runs:Vec<std::ops::Range<u32>>=vec![];
    for (i,t) in geometry.indices.chunks_exact(3).enumerate() {
        let m=geometry.vertices[t[2] as usize].c[3];
        if matches!(m,17|25|32..=35|106|138) {
            let first=base+u32::try_from(i*3).expect("triangle index");
            if let Some(r)=runs.last_mut().filter(|r|r.end==first){r.end+=3;}
            else{runs.push(first..first+3);}
        }
    }
    runs
}
#[derive(Clone)]
struct MaterialRun {range:std::ops::Range<u32>, id:u8}
fn mesh_material_runs(geometry:&Geometry,base:u32,world:bool)->Vec<MaterialRun>{
    let mut runs:Vec<MaterialRun>=vec![];
    for(i,t) in geometry.indices.chunks_exact(3).enumerate(){
        let mut id=geometry.vertices[t[2]as usize].c[3];
        // The original world main shaders have precisely the same branches
        // for materials 2,90,91. Share their pre-existing optimized variant.
        if world && matches!(id,2|91){id=90;}
        if !matches!(id,1|40|90){continue;}
        let first=base+u32::try_from(i*3).expect("material index");
        if let Some(r)=runs.last_mut().filter(|r|r.range.end==first&&r.id==id){r.range.end+=3;}
        else{runs.push(MaterialRun{range:first..first+3,id});}
    }
    runs
}
fn exact_material(runs:&[MaterialRun],first:u32,count:u32)->Option<u8>{
    let i=runs.partition_point(|r|r.range.end<=first);
    runs.get(i).filter(|r|r.range.start<=first&&r.range.end>=first.saturating_add(count)).map(|r|r.id)
}
fn solid_interval(runs:&[std::ops::Range<u32>],first:u32,count:u32)->bool {
    let i=runs.partition_point(|r|r.end<=first);
    runs.get(i).is_none_or(|r|r.start>=first.saturating_add(count))
}
impl<'a> GpuMesh<'a> {
    #[cfg(target_os="linux")]
    pub(super) fn resident_handles(&self)->(u64,u64){use ash::vk::Handle;(self.vertex.handle.as_raw(),self.index.handle.as_raw())}

    pub(super) fn upload(
        ctx: &'a Context,
        upload: &mut Upload<'a>,
        geometry: &Geometry,
    ) -> LabResult<Self> {
        let indices = rotated_indices(&geometry.indices);
        let vertex = LocalBuffer::upload(
            ctx,
            &mut upload.0,
            vertex_bytes(&geometry.vertices),
            vk::BufferUsageFlags::VERTEX_BUFFER,
        )?;
        let pages = indexed::index_pages(&indices);
        let (index, index_bytes) = if let Some(pages) = &pages {
            let mut compact = Vec::with_capacity(indices.len());
            for p in pages {
                for &i in &indices[p.first..p.first + p.count] {
                    let relative = u16::try_from(i - p.base).expect("exact 16-bit page index");
                    assert_eq!(p.base + relative as u32, i);
                    compact.push(relative);
                }
            }
            assert_eq!(compact.len(), indices.len());
            let mut bytes = compact
                .into_iter()
                .flat_map(u16::to_ne_bytes)
                .collect::<Vec<_>>();
            // Transfer staging alignment padding is never included in draws.
            while bytes.len() % 4 != 0 {
                bytes.push(0)
            }
            (
                LocalBuffer::upload(
                    ctx,
                    &mut upload.0,
                    &bytes,
                    vk::BufferUsageFlags::INDEX_BUFFER,
                )?,
                bytes.len(),
            )
        } else {
            (
                LocalBuffer::upload(
                    ctx,
                    &mut upload.0,
                    u32_bytes(&indices),
                    vk::BufferUsageFlags::INDEX_BUFFER,
                )?,
                indices.len() * 4,
            )
        };
        Ok(Self {
            generation: 0,
            vertex,
            index,
            pages,
            #[cfg(feature="software-hiz")] occluders:Default::default(),
            cutout_runs: mesh_cutouts(geometry,0),
            material_runs: mesh_material_runs(geometry,0,true),
            #[cfg(feature="software-meshlets")] meshlet_index:Default::default(),
            bytes: geometry.vertices.len() * 20 + index_bytes,
            index_bytes,
        })
    }
    pub(super) fn commands(&self, source: &[Candidate]) -> Vec<Candidate> {
        if let Some(pages) = &self.pages {
            page_commands(pages, source)
        } else {
            source.to_vec()
        }
    }
    fn index_type(&self) -> vk::IndexType {
        if self.pages.is_some() {
            vk::IndexType::UINT16
        } else {
            vk::IndexType::UINT32
        }
    }
}
/// CPU bounds are already resident. Keep draw order and concatenate only
/// compatible contiguous visible intervals; no GPU readback or compute wait.
fn compact_mesh_commands(mesh: &GpuMesh<'_>, ranges: &[Candidate], vp: Mat4) -> Vec<DrawCommand> {
    let p = PlaneSet::from_matrix(vp, ClipDepth::GlMinusOneToOne);
    crate::engine2::culling::compact_commands(&p, &mesh.commands(ranges))
}
#[cfg(feature="software-meshlets")]
fn compact_meshlet_commands(mesh:&GpuMesh<'_>,ranges:&[Candidate],vp:Mat4)->Vec<DrawCommand>{
    use crate::engine2::meshlets;
    let p=PlaneSet::from_matrix(vp,ClipDepth::GlMinusOneToOne);
    let mut draws=crate::engine2::culling::compact_commands(&p,&mesh.commands(ranges));
    if meshlets::active()&&!mesh.meshlet_index.is_empty(){
        let mut stats=meshlets::Stats::default();
        draws.retain_mut(|d|match meshlets::trim_draw(&mesh.meshlet_index,&p,*d,&mut stats){
            Some(trimmed)=>{*d=trimmed;true},None=>false
        });
    }
    draws
}
#[cfg(not(feature="software-meshlets"))]
fn compact_meshlet_commands(mesh:&GpuMesh<'_>,ranges:&[Candidate],vp:Mat4)->Vec<DrawCommand>{
    compact_mesh_commands(mesh,ranges,vp)
}
unsafe fn draw_compact(d: &Device, cmd: vk::CommandBuffer, mesh: &GpuMesh<'_>, draws: &[DrawCommand]) {
    if draws.is_empty() { return; }
    d.cmd_bind_vertex_buffers(cmd, 0, &[mesh.vertex.handle], &[0]);
    d.cmd_bind_index_buffer(cmd, mesh.index.handle, 0, mesh.index_type());
    for r in draws {
        d.cmd_draw_indexed(cmd,r.index_count,r.instance_count,r.first_index,r.vertex_offset,r.first_instance);
    }
}
/// A stable ordered draw stream. Solid main-view ranges retain exactly the
/// same source material program except impossible discard operations, so
/// tile GPUs can reject hidden opaque fragments before material evaluation.
fn material_draws(mesh:&GpuMesh<'_>,ranges:&[Candidate],vp:Mat4,specials:&BTreeMap<u8,Pipeline<'_>>,
    #[cfg(feature="software-meshlets")] stats:&mut crate::engine2::meshlets::Stats
)->Vec<(u8,DrawCommand)>{
    let planes=PlaneSet::from_matrix(vp,ClipDepth::GlMinusOneToOne);
    let mut out:Vec<(u8,DrawCommand)>=vec![];
    let mut append=|solid:u8,c:Candidate|{
        if let Some((last_solid,d))=out.last_mut(){
            if *last_solid==solid && d.vertex_offset==c.vertex_offset && d.first_instance==c.first_instance
                && d.first_index.checked_add(d.index_count)==Some(c.first_index) {
                if let Some(n)=d.index_count.checked_add(c.index_count){d.index_count=n;return;}
            }
        }
        out.push((solid,DrawCommand{index_count:c.index_count,instance_count:1,first_index:c.first_index,vertex_offset:c.vertex_offset,first_instance:c.first_instance}));
    };
    for c in mesh.commands(ranges) {
        if c.index_count==0 || !planes.visible(&c){continue;}
        let solid=if !solid_interval(&mesh.cutout_runs,c.first_index,c.index_count){0}
        else{exact_material(&mesh.material_runs,c.first_index,c.index_count).filter(|id|specials.contains_key(id)).unwrap_or(255)};
        append(solid,c);
    }
    #[cfg(feature="software-meshlets")]
    if crate::engine2::meshlets::active()&&!mesh.meshlet_index.is_empty(){
        out.retain_mut(|(_,d)|match crate::engine2::meshlets::trim_draw(&mesh.meshlet_index,&planes,*d,stats){
            Some(trimmed)=>{*d=trimmed;true},None=>false
        });
    }
    out
}
// All nonzero main pipeline IDs are proved opaque by material_draws.
// Never add a range containing a discard, and never reorder triangles.
fn opaque_depth_draws(candidates:&[(u8,DrawCommand)])->Vec<DrawCommand>{
    let mut draws:Vec<DrawCommand>=vec![];
    for &(id,d) in candidates {
        if id==0{continue;}
        if let Some(last)=draws.last_mut(){
            if last.vertex_offset==d.vertex_offset&&last.first_instance==d.first_instance&&
                last.first_index.checked_add(last.index_count)==Some(d.first_index) {
                if let Some(n)=last.index_count.checked_add(d.index_count){last.index_count=n;continue;}
            }
        }
        draws.push(d);
    }
    draws
}
#[test]
fn taiga_depth_fill_never_draws_cutout_or_reorders(){
    let draw=|first_index, index_count, vertex_offset|DrawCommand{index_count,instance_count:1,first_index,vertex_offset,first_instance:0};
    let main=vec![(90,draw(0,9,0)),(255,draw(9,3,0)),(0,draw(12,9,0)),
                    (40,draw(21,9,0)),(255,draw(30,3,9)),(0,draw(33,3,9))];
    let depth=opaque_depth_draws(&main);
    assert_eq!(depth.iter().map(|d|(d.first_index,d.index_count,d.vertex_offset)).collect::<Vec<_>>(),
               vec![(0,12,0),(21,9,0),(30,3,9)]);
    assert_eq!(main.len(),6);
}
unsafe fn draw_material(d:&Device,cmd:vk::CommandBuffer,mesh:&GpuMesh<'_>,draws:&[(u8,DrawCommand)],normal:&Pipeline<'_>,solid:&Pipeline<'_>,specials:&BTreeMap<u8,Pipeline<'_>>){
    if draws.is_empty(){return;}
    d.cmd_bind_vertex_buffers(cmd,0,&[mesh.vertex.handle],&[0]);
    d.cmd_bind_index_buffer(cmd,mesh.index.handle,0,mesh.index_type());
    let mut last=None;
    for &(s,r) in draws{
        if last!=Some(s){match s{0=>normal.bind(cmd),255=>solid.bind(cmd),id=>specials[&id].bind(cmd)};last=Some(s);}
        d.cmd_draw_indexed(cmd,r.index_count,r.instance_count,r.first_index,r.vertex_offset,r.first_instance);
    }
}
#[test]
fn solid_intervals_never_admit_cutout_triangles(){
    let m=vec![MaterialRun{range:0..9,id:40},MaterialRun{range:9..18,id:90}];
    assert_eq!(exact_material(&m,3,6),Some(40));
    assert_eq!(exact_material(&m,6,6),None);
    assert_eq!(exact_material(&m,18,3),None);
    let runs=vec![3..9,30..33,90..96];
    for start in (0..120).step_by(3){for count in (3..=120-start).step_by(3){
        assert_eq!(solid_interval(&runs,start,count),!runs.iter().any(|r|r.start<start+count&&start<r.end));
    }}
}
#[test]
fn terrain_family_alias_never_changes_city_material(){
    let tri=|material:u8|{let mut v=Vertex{p:[0.;3],n:[0;4],c:[0;4]};v.c[3]=material;v};
    let geom=Geometry{vertices:vec![tri(2),tri(90),tri(91)],indices:vec![0,0,0,1,1,1,2,2,2]};
    let world=mesh_material_runs(&geom,0,true);
    assert_eq!(world.len(),1);assert_eq!(exact_material(&world,0,9),Some(90));
    let city=mesh_material_runs(&geom,0,false);
    assert_eq!(exact_material(&city,0,9),None);
    assert_eq!(exact_material(&city,3,3),Some(90));
}
#[cfg(test)]
#[test]
fn indirect_ranges_split_preserve_original_base_vertex_and_winding() {
    let pages = [
        indexed::IndexPage {
            first: 0,
            count: 6,
            base: 10,
        },
        indexed::IndexPage {
            first: 6,
            count: 9,
            base: 70000,
        },
    ];
    let c = Candidate::new(Vec3::ZERO, Vec3::ONE, 9, 3);
    let r = page_commands(&pages, &[c]);
    assert_eq!(r.len(), 2);
    assert_eq!(
        (r[0].first_index, r[0].index_count, r[0].vertex_offset),
        (3, 3, 10)
    );
    assert_eq!(
        (r[1].first_index, r[1].index_count, r[1].vertex_offset),
        (6, 6, 70000)
    );
    assert_eq!(r.iter().map(|x| x.index_count).sum::<u32>(), 9);
}
pub(super) struct Upload<'a>(Immediate<'a>);
impl<'a> Upload<'a> {
    pub(super) fn new(ctx: &'a Context) -> LabResult<Self> {
        Ok(Self(Immediate::new(ctx)?))
    }
}
struct Image<'a> {
    d: &'a Device,
    image: vk::Image,
    memory: vk::DeviceMemory,
    view: vk::ImageView,
    sampler: vk::Sampler,
    format: vk::Format,
    aspect: vk::ImageAspectFlags,
    layers: u32,
    w: u32,
    h: u32,
    allocation_bytes: u64,
}
impl Drop for Image<'_> {
    fn drop(&mut self) {
        unsafe {
            self.d.destroy_sampler(self.sampler, None);
            self.d.destroy_image_view(self.view, None);
            self.d.destroy_image(self.image, None);
            self.d.free_memory(self.memory, None)
        }
    }
}
impl<'a> Image<'a> {
    fn new(
        ctx: &'a Context,
        w: u32,
        h: u32,
        mips: u32,
        layers: u32,
        array: bool,
        format: vk::Format,
        aspect: vk::ImageAspectFlags,
        usage: vk::ImageUsageFlags,
    ) -> LabResult<Self> {
        let d = &ctx.device;
        let mut t = Self {
            d,
            image: vk::Image::null(),
            memory: vk::DeviceMemory::null(),
            view: vk::ImageView::null(),
            sampler: vk::Sampler::null(),
            format,
            aspect,
            layers,
            w,
            h,
            allocation_bytes: 0,
        };
        unsafe {
            t.image = d
                .create_image(
                    &vk::ImageCreateInfo::default()
                        .image_type(vk::ImageType::TYPE_2D)
                        .format(format)
                        .extent(vk::Extent3D {
                            width: w,
                            height: h,
                            depth: 1,
                        })
                        .mip_levels(mips)
                        .array_layers(layers)
                        .samples(vk::SampleCountFlags::TYPE_1)
                        .tiling(vk::ImageTiling::OPTIMAL)
                        .usage(usage)
                        .sharing_mode(vk::SharingMode::EXCLUSIVE)
                        .initial_layout(vk::ImageLayout::UNDEFINED),
                    None,
                )
                .map_err(err)?;
            let req = d.get_image_memory_requirements(t.image);
            t.allocation_bytes = req.size;
            t.memory = device_memory(ctx, req)?;
            d.bind_image_memory(t.image, t.memory, 0).map_err(err)?;
            t.view = d
                .create_image_view(
                    &vk::ImageViewCreateInfo::default()
                        .image(t.image)
                        .view_type(if array {
                            vk::ImageViewType::TYPE_2D_ARRAY
                        } else {
                            vk::ImageViewType::TYPE_2D
                        })
                        .format(format)
                        .subresource_range(t.range(0, mips)),
                    None,
                )
                .map_err(err)?;
        }
        Ok(t)
    }
    fn range(&self, base: u32, count: u32) -> vk::ImageSubresourceRange {
        vk::ImageSubresourceRange::default()
            .aspect_mask(self.aspect)
            .base_mip_level(base)
            .level_count(count)
            .base_array_layer(0)
            .layer_count(self.layers)
    }
    fn levels(&self, i: u32) -> vk::ImageSubresourceLayers {
        vk::ImageSubresourceLayers::default()
            .aspect_mask(self.aspect)
            .mip_level(i)
            .layer_count(self.layers)
    }
    unsafe fn barrier(
        &self,
        cmd: vk::CommandBuffer,
        base: u32,
        count: u32,
        old: vk::ImageLayout,
        new: vk::ImageLayout,
        src: vk::PipelineStageFlags,
        dst: vk::PipelineStageFlags,
        src_access: vk::AccessFlags,
        dst_access: vk::AccessFlags,
    ) {
        let b = [vk::ImageMemoryBarrier::default()
            .image(self.image)
            .subresource_range(self.range(base, count))
            .old_layout(old)
            .new_layout(new)
            .src_access_mask(src_access)
            .dst_access_mask(dst_access)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)];
        self.d
            .cmd_pipeline_barrier(cmd, src, dst, vk::DependencyFlags::empty(), &[], &[], &b);
    }
    #[cfg(feature="astc-textures")]
    fn compressed(ctx:&'a Context,upload:&mut Immediate<'a>,src:super::astc::Entry<'_>)->LabResult<Option<Self>>{
        if !ctx.caps.astc_ldr{return Ok(None);}
        #[cfg(not(target_os="android"))]
        if std::env::var_os("VEYRA_ASTC_FORCE_FALLBACK").is_some(){return Ok(None);}
        use vk::{AccessFlags as A,ImageLayout as L,PipelineStageFlags as S,FormatFeatureFlags as F};
        let format=vk::Format::ASTC_4X4_UNORM_BLOCK;
        let usage=vk::ImageUsageFlags::SAMPLED|vk::ImageUsageFlags::TRANSFER_DST;
        let mips=src.mips();
        let compatible=unsafe{
            let instance=&ctx.owner.instance;
            let flags=instance.get_physical_device_format_properties(ctx.physical,format).optimal_tiling_features;
            flags.contains(F::SAMPLED_IMAGE|F::SAMPLED_IMAGE_FILTER_LINEAR|F::TRANSFER_DST)
            && instance.get_physical_device_image_format_properties(ctx.physical,format,vk::ImageType::TYPE_2D,vk::ImageTiling::OPTIMAL,usage,vk::ImageCreateFlags::empty())
                .map_or(false,|p|p.max_extent.width>=src.w&&p.max_extent.height>=src.h&&p.max_mip_levels>=mips&&p.max_array_layers>=src.layers)
        };
        if !compatible{return Ok(None);}
        let staging=Buffer::new(ctx,src.payload.len() as u64,vk::BufferUsageFlags::TRANSFER_SRC)?;
        staging.write_bytes(src.payload)?;
        let mut t=Self::new(ctx,src.w,src.h,mips,src.layers,src.array(),format,vk::ImageAspectFlags::COLOR,usage)?;
        // Every mip was baked independently from the uncompressed source.
        // No vkCmdBlitImage on ASTC: this path requires only sampled+transfer.
        let mut offset=0u64;
        let mut regions=Vec::with_capacity(mips as usize);
        for i in 0..mips{
            regions.push(vk::BufferImageCopy::default().buffer_offset(offset).image_subresource(t.levels(i))
                .image_extent(vk::Extent3D{width:(src.w>>i).max(1),height:(src.h>>i).max(1),depth:1}));
            offset+=src.level_size(i) as u64;
        }
        debug_assert_eq!(offset,src.payload.len() as u64);
        upload.run(|cmd|unsafe{
            t.barrier(cmd,0,mips,L::UNDEFINED,L::TRANSFER_DST_OPTIMAL,S::TOP_OF_PIPE,S::TRANSFER,A::empty(),A::TRANSFER_WRITE);
            t.d.cmd_copy_buffer_to_image(cmd,staging.handle,t.image,L::TRANSFER_DST_OPTIMAL,&regions);
            t.barrier(cmd,0,mips,L::TRANSFER_DST_OPTIMAL,L::SHADER_READ_ONLY_OPTIMAL,S::TRANSFER,S::FRAGMENT_SHADER,A::TRANSFER_WRITE,A::SHADER_READ);
            Ok(())
        })?;
        let address=|repeat|if repeat{vk::SamplerAddressMode::REPEAT}else{vk::SamplerAddressMode::CLAMP_TO_EDGE};
        t.sampler=unsafe{t.d.create_sampler(&vk::SamplerCreateInfo::default()
            .mag_filter(vk::Filter::LINEAR).min_filter(vk::Filter::LINEAR).mipmap_mode(vk::SamplerMipmapMode::LINEAR)
            .address_mode_u(address(src.repeat_x())).address_mode_v(address(src.repeat_y()))
            .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE).min_lod(0.).max_lod((mips-1)as f32),None).map_err(err)?};
        Ok(Some(t))
    }
    #[cfg(feature="astc-dedup")]
    fn decoded_astc(ctx:&'a Context,upload:&mut Immediate<'a>,src:super::astc::Entry<'_>)->LabResult<Self>{
        use vk::{AccessFlags as A,ImageLayout as L,PipelineStageFlags as S};
        let format=vk::Format::R8G8B8A8_UNORM;
        let usage=vk::ImageUsageFlags::SAMPLED|vk::ImageUsageFlags::TRANSFER_DST;
        let mips=src.mips();
        let mut t=Self::new(ctx,src.w,src.h,mips,src.layers,src.array(),format,vk::ImageAspectFlags::COLOR,usage)?;
        // Per-mip staging bounds peak memory. No GPU blit or mip regeneration.
        for mip in 0..mips{
            let w=(src.w>>mip).max(1);let h=(src.h>>mip).max(1);
            let bytes=w as usize*h as usize*4*src.layers as usize;
            let staging=Buffer::new(ctx,bytes as u64,vk::BufferUsageFlags::TRANSFER_SRC)?;
            let mut rgba=Vec::with_capacity(bytes);
            for layer in 0..src.layers {rgba.extend(src.decode_layer(mip,layer,4)?);}
            staging.write_bytes(&rgba)?;
            drop(rgba);
            let region=[vk::BufferImageCopy::default().image_subresource(t.levels(mip))
                .image_extent(vk::Extent3D{width:w,height:h,depth:1})];
            upload.run(|cmd|unsafe{
                t.barrier(cmd,mip,1,L::UNDEFINED,L::TRANSFER_DST_OPTIMAL,S::TOP_OF_PIPE,S::TRANSFER,A::empty(),A::TRANSFER_WRITE);
                t.d.cmd_copy_buffer_to_image(cmd,staging.handle,t.image,L::TRANSFER_DST_OPTIMAL,&region);
                t.barrier(cmd,mip,1,L::TRANSFER_DST_OPTIMAL,L::SHADER_READ_ONLY_OPTIMAL,S::TRANSFER,S::FRAGMENT_SHADER,A::TRANSFER_WRITE,A::SHADER_READ);
                Ok(())
            })?;
        }
        let address=|repeat|if repeat{vk::SamplerAddressMode::REPEAT}else{vk::SamplerAddressMode::CLAMP_TO_EDGE};
        t.sampler=unsafe{t.d.create_sampler(&vk::SamplerCreateInfo::default()
            .mag_filter(vk::Filter::LINEAR).min_filter(vk::Filter::LINEAR).mipmap_mode(vk::SamplerMipmapMode::LINEAR)
            .address_mode_u(address(src.repeat_x())).address_mode_v(address(src.repeat_y()))
            .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE).min_lod(0.).max_lod((mips-1)as f32),None).map_err(err)?};
        Ok(t)
    }
    fn texture(ctx: &'a Context, upload: &mut Immediate<'a>, src: &LabTexture) -> LabResult<Self> {
        let expected =
            src.width as usize * src.height as usize * src.layers as usize * src.channels as usize;
        if src.bytes.len() != expected {
            return Err("decoded texture size mismatch".into());
        }
        let needed = vk::FormatFeatureFlags::SAMPLED_IMAGE
            | vk::FormatFeatureFlags::BLIT_SRC
            | vk::FormatFeatureFlags::BLIT_DST
            | vk::FormatFeatureFlags::SAMPLED_IMAGE_FILTER_LINEAR;
        let supports = |format| unsafe {
            ctx.owner
                .instance
                .get_physical_device_format_properties(ctx.physical, format)
                .optimal_tiling_features
                .contains(needed)
        };
        // Keep native RGB8 if all required filtering features are available.
        // Otherwise expand to RGBA8 without altering any original channel.
        let format = if src.channels == 1 {
            vk::Format::R8_UNORM
        } else if src.channels == 3 && supports(vk::Format::R8G8B8_UNORM) {
            vk::Format::R8G8B8_UNORM
        } else {
            vk::Format::R8G8B8A8_UNORM
        };
        if !supports(format) {
            return Err(format!(
                "cannot preserve required texture mip/filter format {format:?}"
            ));
        }
        // Vulkan RGB8 is not guaranteed on mobile. Losslessly expand RGB
        // to RGBA8; added alpha is the GL implicit 1.0. No gamma conversion,
        // no resampling, no source dimension change.
        let expanded;
        let bytes = if src.channels == 3 && format != vk::Format::R8G8B8_UNORM {
            expanded = src
                .bytes
                .chunks_exact(3)
                .flat_map(|p| [p[0], p[1], p[2], 255])
                .collect::<Vec<_>>();
            expanded.as_slice()
        } else {
            src.bytes.as_slice()
        };
        let staging = Buffer::new(ctx, bytes.len() as u64, vk::BufferUsageFlags::TRANSFER_SRC)?;
        staging.write_bytes(bytes)?;
        let mips = 32 - src.width.max(src.height).leading_zeros();
        let mut t = Self::new(
            ctx,
            src.width,
            src.height,
            mips,
            src.layers,
            src.array,
            format,
            vk::ImageAspectFlags::COLOR,
            vk::ImageUsageFlags::SAMPLED
                | vk::ImageUsageFlags::TRANSFER_DST
                | vk::ImageUsageFlags::TRANSFER_SRC,
        )?;
        use vk::{AccessFlags as A, ImageLayout as L, PipelineStageFlags as S};
        upload.run(|cmd| {
            unsafe {
                t.barrier(
                    cmd,
                    0,
                    mips,
                    L::UNDEFINED,
                    L::TRANSFER_DST_OPTIMAL,
                    S::TOP_OF_PIPE,
                    S::TRANSFER,
                    A::empty(),
                    A::TRANSFER_WRITE,
                );
                let region = [vk::BufferImageCopy::default()
                    .image_subresource(t.levels(0))
                    .image_extent(vk::Extent3D {
                        width: t.w,
                        height: t.h,
                        depth: 1,
                    })];
                t.d.cmd_copy_buffer_to_image(
                    cmd,
                    staging.handle,
                    t.image,
                    L::TRANSFER_DST_OPTIMAL,
                    &region,
                );
                for i in 1..mips {
                    t.barrier(
                        cmd,
                        i - 1,
                        1,
                        L::TRANSFER_DST_OPTIMAL,
                        L::TRANSFER_SRC_OPTIMAL,
                        S::TRANSFER,
                        S::TRANSFER,
                        A::TRANSFER_WRITE,
                        A::TRANSFER_READ,
                    );
                    let w = (t.w >> (i - 1)).max(1) as i32;
                    let h = (t.h >> (i - 1)).max(1) as i32;
                    let next_w = (t.w >> i).max(1) as i32;
                    let next_h = (t.h >> i).max(1) as i32;
                    let blit = [vk::ImageBlit::default()
                        .src_subresource(t.levels(i - 1))
                        .src_offsets([vk::Offset3D::default(), vk::Offset3D { x: w, y: h, z: 1 }])
                        .dst_subresource(t.levels(i))
                        .dst_offsets([
                            vk::Offset3D::default(),
                            vk::Offset3D {
                                x: next_w,
                                y: next_h,
                                z: 1,
                            },
                        ])];
                    t.d.cmd_blit_image(
                        cmd,
                        t.image,
                        L::TRANSFER_SRC_OPTIMAL,
                        t.image,
                        L::TRANSFER_DST_OPTIMAL,
                        &blit,
                        vk::Filter::LINEAR,
                    );
                }
                if mips > 1 {
                    t.barrier(
                        cmd,
                        0,
                        mips - 1,
                        L::TRANSFER_SRC_OPTIMAL,
                        L::SHADER_READ_ONLY_OPTIMAL,
                        S::TRANSFER,
                        S::FRAGMENT_SHADER,
                        A::TRANSFER_READ | A::TRANSFER_WRITE,
                        A::SHADER_READ,
                    );
                }
                t.barrier(
                    cmd,
                    mips - 1,
                    1,
                    L::TRANSFER_DST_OPTIMAL,
                    L::SHADER_READ_ONLY_OPTIMAL,
                    S::TRANSFER,
                    S::FRAGMENT_SHADER,
                    A::TRANSFER_WRITE,
                    A::SHADER_READ,
                );
            }
            Ok(())
        })?;
        let address = |repeat| {
            if repeat {
                vk::SamplerAddressMode::REPEAT
            } else {
                vk::SamplerAddressMode::CLAMP_TO_EDGE
            }
        };
        t.sampler = unsafe {
            t.d.create_sampler(
                &vk::SamplerCreateInfo::default()
                    .mag_filter(vk::Filter::LINEAR)
                    .min_filter(vk::Filter::LINEAR)
                    .mipmap_mode(vk::SamplerMipmapMode::LINEAR)
                    .address_mode_u(address(src.repeat_x))
                    .address_mode_v(address(src.repeat_y))
                    .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                    .min_lod(0.)
                    .max_lod((mips - 1) as f32),
                None,
            )
            .map_err(err)?
        };
        Ok(t)
    }
    fn shadow(ctx: &'a Context, size: u32) -> LabResult<Self> {
        use vk::FormatFeatureFlags as F;
        let format = [vk::Format::X8_D24_UNORM_PACK32, vk::Format::D32_SFLOAT]
            .into_iter()
            .find(|&f| unsafe {
                ctx.owner
                    .instance
                    .get_physical_device_format_properties(ctx.physical, f)
                    .optimal_tiling_features
                    .contains(F::DEPTH_STENCIL_ATTACHMENT | F::SAMPLED_IMAGE)
                    && ctx
                        .owner
                        .instance
                        .get_physical_device_image_format_properties(
                            ctx.physical,
                            f,
                            vk::ImageType::TYPE_2D,
                            vk::ImageTiling::OPTIMAL,
                            vk::ImageUsageFlags::SAMPLED
                                | vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT
                                | vk::ImageUsageFlags::TRANSFER_SRC
                                | vk::ImageUsageFlags::TRANSFER_DST,
                            vk::ImageCreateFlags::empty(),
                        )
                        .is_ok()
            })
            .ok_or("no sampled depth attachment")?;
        let mut t = Self::new(
            ctx,
            size,
            size,
            1,
            1,
            false,
            format,
            vk::ImageAspectFlags::DEPTH,
            vk::ImageUsageFlags::SAMPLED
                | vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT
                | vk::ImageUsageFlags::TRANSFER_SRC
                | vk::ImageUsageFlags::TRANSFER_DST,
        )?;
        t.sampler = unsafe {
            t.d.create_sampler(
                &vk::SamplerCreateInfo::default()
                    .mag_filter(vk::Filter::LINEAR)
                    .min_filter(vk::Filter::LINEAR)
                    .compare_enable(true)
                    .compare_op(vk::CompareOp::LESS_OR_EQUAL)
                    .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                    .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                    .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE),
                None,
            )
            .map_err(err)?
        };
        Ok(t)
    }
}
pub(super) struct Bank<'a> {
    botanical: bool,
    images: BTreeMap<&'static str, Image<'a>>,
    pub decoded_bytes: usize,
    pub resident_bytes: u64,
    #[cfg(feature="astc-textures")]
    astc_images:usize,
}
fn alias(name: &str) -> &str {
    match name {
        "mirror" | "windowMirror" => "grain",
        "skyMap" => "panorama",
        "atlas" => "trafficAtlas",
        "surfaceView" => "waves",
        "groundMap" => "ground",
        "scans" => "ruralColor",
        "normalMap" => "ruralNrm",
        _ => name,
    }
}
impl<'a> Bank<'a> {
    pub(super) fn new(
        ctx: &'a Context,
        upload: &mut Upload<'a>,
        botanical: bool,
        shadow_size: u32,
    ) -> LabResult<Self> {
        let mut bank = Self {
            botanical,
            images: BTreeMap::new(),
            decoded_bytes: 0,
            resident_bytes: 0,
            #[cfg(feature="astc-textures")]
            astc_images:0,
        };
        for &entry in Family::Summer
            .samplers()
            .iter()
            .chain(Family::City.samplers())
            .chain(Family::WinterSky.samplers())
        {
            let name = alias(entry);
            if bank.images.contains_key(name) {
                continue;
            }
            if name == "shade" {
                let image = Image::shadow(ctx, shadow_size)?;
                bank.resident_bytes += image.allocation_bytes;
                bank.images.insert(name, image);
                continue;
            }
            #[cfg(feature="astc-textures")]
            if let Some(entry)=super::astc::get(name){
                match Image::compressed(ctx,&mut upload.0,entry){
                    Ok(Some(t))=>{
                        bank.decoded_bytes+=entry.decoded_bytes();
                        bank.resident_bytes+=t.allocation_bytes;
                        bank.astc_images+=1;
                        bank.images.insert(name,t);
                        continue;
                    }
                    Ok(None)=>{},
                    Err(e)=>eprintln!("ASTC fallback for {name}: {e}"),
                }
                #[cfg(feature="astc-dedup")]
                {
                    let t=Image::decoded_astc(ctx,&mut upload.0,entry)?;
                    bank.decoded_bytes+=entry.decoded_bytes();
                    bank.resident_bytes+=t.allocation_bytes;
                    bank.images.insert(name,t);
                    continue;
                }
            }
            let src = if botanical && name == "foliage" {
                vegetation::texture()
            } else {
                crate::materials::lab_texture(name)
                    .ok_or_else(|| format!("missing material {name}"))?
            };
            bank.decoded_bytes += src.bytes.len();
            let t = Image::texture(ctx, &mut upload.0, &src)?;
            bank.resident_bytes += t.allocation_bytes;
            bank.images.insert(name, t);
        }
        Ok(bank)
    }
    fn add_surface_sources(
        &mut self,
        ctx: &'a Context,
        upload: &mut Upload<'a>,
        world: &World,
    ) -> LabResult<()> {
        for (name, src) in crate::sea::engine2_textures(world) {
            let t = Image::texture(ctx, &mut upload.0, &src)?;
            self.decoded_bytes += src.bytes.len();
            self.resident_bytes += t.allocation_bytes;
            self.images.insert(name, t);
        }
        Ok(())
    }
    fn add_final_sources(&mut self, ctx: &'a Context, upload: &mut Upload<'a>) -> LabResult<()> {
        let source = LabTexture {
            width: 1024,
            height: 384,
            layers: 1,
            channels: 1,
            array: false,
            repeat_x: false,
            repeat_y: false,
            bytes: include_bytes!("../../../../assets/inter.r8").to_vec(),
        };
        let t = Image::texture(ctx, &mut upload.0, &source)?;
        self.decoded_bytes += source.bytes.len();
        self.resident_bytes += t.allocation_bytes;
        self.images.insert("uiAtlas", t);
        Ok(())
    }
    fn add_actor_sources(&mut self, ctx: &'a Context, upload: &mut Upload<'a>) -> LabResult<()> {
        let src = crate::materials::lab_texture("pbrMap").ok_or("missing authored X6 maps")?;
        let t = Image::texture(ctx, &mut upload.0, &src)?;
        self.decoded_bytes += src.bytes.len();
        self.resident_bytes += t.allocation_bytes;
        self.images.insert("pbrMap", t);
        Ok(())
    }
    fn desc(&self, name: &str) -> vk::DescriptorImageInfo {
        let t = &self.images[alias(name)];
        vk::DescriptorImageInfo::default()
            .sampler(t.sampler)
            .image_view(t.view)
            .image_layout(if name == "shade" {
                vk::ImageLayout::DEPTH_STENCIL_READ_ONLY_OPTIMAL
            } else {
                vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
            })
    }
}
// Dynamic dimensions are set per attachment pass, never baked into a
// graphics pipeline. Compatible render passes may replace images while
// retaining the expensive compiled pipeline and all resident geometry.
unsafe fn pass_extent(d:&Device,cmd:vk::CommandBuffer,w:u32,h:u32){
    d.cmd_set_viewport(cmd,0,&[vk::Viewport{x:0.,y:0.,width:w as f32,height:h as f32,min_depth:0.,max_depth:1.}]);
    d.cmd_set_scissor(cmd,0,&[vk::Rect2D{offset:vk::Offset2D{x:0,y:0},extent:vk::Extent2D{width:w,height:h}}]);
}
struct Target<'a> {
    d: &'a Device,
    color: Image<'a>,
    depth: Image<'a>,
    pass: vk::RenderPass,
    fb: vk::Framebuffer,
    w: u32,
    h: u32,
}
impl Drop for Target<'_> {
    fn drop(&mut self) {
        unsafe {
            self.d.destroy_framebuffer(self.fb, None);
            self.d.destroy_render_pass(self.pass, None)
        }
    }
}
impl<'a> Target<'a> {
    fn desc(&self) -> vk::DescriptorImageInfo {
        vk::DescriptorImageInfo::default()
            .sampler(self.color.sampler)
            .image_view(self.color.view)
            .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
    }
    unsafe fn begin(&self, cmd: vk::CommandBuffer) {
        let clears = [
            vk::ClearValue {
                color: vk::ClearColorValue {
                    float32: [0.12, 0.18, 0.24, 1.],
                },
            },
            vk::ClearValue {
                depth_stencil: vk::ClearDepthStencilValue {
                    depth: 1.,
                    stencil: 0,
                },
            },
        ];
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
                })
                .clear_values(&clears),
            vk::SubpassContents::INLINE,
        );
        pass_extent(self.d,cmd,self.w,self.h);
    }
    fn new(ctx: &'a Context, w: u32, h: u32) -> LabResult<Self> {
        Self::with_sampling(ctx, w, h, false)
    }
    fn with_sampling(ctx: &'a Context, w: u32, h: u32, sampled: bool) -> LabResult<Self> {
        Self::with_flags(ctx, w, h, sampled, false)
    }
    fn with_flags(
        ctx: &'a Context,
        w: u32,
        h: u32,
        sampled: bool,
        depth_sampled: bool,
    ) -> LabResult<Self> {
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
                | if sampled {
                    vk::ImageUsageFlags::SAMPLED
                        | if cfg!(target_os = "linux") && depth_sampled {
                            vk::ImageUsageFlags::TRANSFER_SRC
                        } else {
                            vk::ImageUsageFlags::empty()
                        }
                } else {
                    vk::ImageUsageFlags::TRANSFER_SRC
                },
        )?;
        if sampled {
            color.sampler = unsafe {
                ctx.device
                    .create_sampler(
                        &vk::SamplerCreateInfo::default()
                            .mag_filter(vk::Filter::LINEAR)
                            .min_filter(vk::Filter::LINEAR)
                            .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                            .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                            .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE),
                        None,
                    )
                    .map_err(err)?
            };
        }
        let depth_format = [vk::Format::X8_D24_UNORM_PACK32, vk::Format::D32_SFLOAT]
            .into_iter()
            .find(|&f| unsafe {
                ctx.owner
                    .instance
                    .get_physical_device_format_properties(ctx.physical, f)
                    .optimal_tiling_features
                    .contains(
                        vk::FormatFeatureFlags::DEPTH_STENCIL_ATTACHMENT
                            | if depth_sampled {
                                vk::FormatFeatureFlags::SAMPLED_IMAGE
                            } else {
                                vk::FormatFeatureFlags::empty()
                            },
                    )
            })
            .ok_or("no compatible depth attachment")?;
        let mut depth = Image::new(
            ctx,
            w,
            h,
            1,
            1,
            false,
            depth_format,
            vk::ImageAspectFlags::DEPTH,
            vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT
                | if depth_sampled {
                    vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_SRC
                } else {
                    vk::ImageUsageFlags::empty()
                },
        )?;
        if depth_sampled {
            depth.sampler = unsafe {
                ctx.device
                    .create_sampler(
                        &vk::SamplerCreateInfo::default()
                            .mag_filter(vk::Filter::NEAREST)
                            .min_filter(vk::Filter::NEAREST)
                            .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                            .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE),
                        None,
                    )
                    .map_err(err)?
            };
        }
        let d = &ctx.device;
        let mut t = Self {
            d,
            color,
            depth,
            pass: vk::RenderPass::null(),
            fb: vk::Framebuffer::null(),
            w,
            h,
        };
        unsafe {
            let a = [
                vk::AttachmentDescription::default()
                    .format(t.color.format)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .load_op(vk::AttachmentLoadOp::CLEAR)
                    .store_op(vk::AttachmentStoreOp::STORE)
                    .initial_layout(vk::ImageLayout::UNDEFINED)
                    .final_layout(if sampled {
                        vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
                    } else {
                        vk::ImageLayout::TRANSFER_SRC_OPTIMAL
                    }),
                vk::AttachmentDescription::default()
                    .format(t.depth.format)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .load_op(vk::AttachmentLoadOp::CLEAR)
                    .store_op(if depth_sampled {
                        vk::AttachmentStoreOp::STORE
                    } else {
                        vk::AttachmentStoreOp::DONT_CARE
                    })
                    .initial_layout(vk::ImageLayout::UNDEFINED)
                    .final_layout(if depth_sampled {
                        vk::ImageLayout::DEPTH_STENCIL_READ_ONLY_OPTIMAL
                    } else {
                        vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL
                    }),
            ];
            let color = [vk::AttachmentReference {
                attachment: 0,
                layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
            }];
            let depth = vk::AttachmentReference {
                attachment: 1,
                layout: vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
            };
            let sub = [vk::SubpassDescription::default()
                .pipeline_bind_point(vk::PipelineBindPoint::GRAPHICS)
                .color_attachments(&color)
                .depth_stencil_attachment(&depth)];
            use vk::{AccessFlags as A, PipelineStageFlags as S};
            let mut deps = vec![vk::SubpassDependency::default()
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
                })];
            if depth_sampled {
                deps.push(
                    vk::SubpassDependency::default()
                        .src_subpass(0)
                        .dst_subpass(vk::SUBPASS_EXTERNAL)
                        .src_stage_mask(S::EARLY_FRAGMENT_TESTS | S::LATE_FRAGMENT_TESTS)
                        .dst_stage_mask(S::FRAGMENT_SHADER)
                        .src_access_mask(A::DEPTH_STENCIL_ATTACHMENT_WRITE)
                        .dst_access_mask(A::SHADER_READ),
                );
            }
            if sampled {
                deps.push(
                    vk::SubpassDependency::default()
                        .src_subpass(vk::SUBPASS_EXTERNAL)
                        .dst_subpass(0)
                        .src_stage_mask(
                            S::FRAGMENT_SHADER | S::EARLY_FRAGMENT_TESTS | S::LATE_FRAGMENT_TESTS,
                        )
                        .dst_stage_mask(
                            S::COLOR_ATTACHMENT_OUTPUT
                                | S::EARLY_FRAGMENT_TESTS
                                | S::LATE_FRAGMENT_TESTS,
                        )
                        .src_access_mask(A::SHADER_READ | A::DEPTH_STENCIL_ATTACHMENT_WRITE)
                        .dst_access_mask(
                            A::COLOR_ATTACHMENT_WRITE | A::DEPTH_STENCIL_ATTACHMENT_WRITE,
                        ),
                );
            }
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
                        .attachments(&[t.color.view, t.depth.view])
                        .width(w)
                        .height(h)
                        .layers(1),
                    None,
                )
                .map_err(err)?;
        }
        Ok(t)
    }
}
struct ShadowTarget<'a> {
    d: &'a Device,
    pass: vk::RenderPass,
    fb: vk::Framebuffer,
}
impl Drop for ShadowTarget<'_> {
    fn drop(&mut self) {
        unsafe {
            self.d.destroy_framebuffer(self.fb, None);
            self.d.destroy_render_pass(self.pass, None);
        }
    }
}
impl<'a> ShadowTarget<'a> {
    fn new(ctx: &'a Context, bank: &Bank<'a>) -> LabResult<Self> {
        Self::for_image(ctx, &bank.images["shade"], false)
    }
    fn for_image(ctx: &'a Context, image: &Image<'a>, load: bool) -> LabResult<Self> {
        let d = &ctx.device;
        let mut t = Self {
            d,
            pass: vk::RenderPass::null(),
            fb: vk::Framebuffer::null(),
        };
        use vk::{AccessFlags as A, ImageLayout as L, PipelineStageFlags as S};
        unsafe {
            let attachments = [vk::AttachmentDescription::default()
                .format(image.format)
                .samples(vk::SampleCountFlags::TYPE_1)
                .load_op(if load {
                    vk::AttachmentLoadOp::LOAD
                } else {
                    vk::AttachmentLoadOp::CLEAR
                })
                .store_op(vk::AttachmentStoreOp::STORE)
                .initial_layout(if load {
                    L::DEPTH_STENCIL_ATTACHMENT_OPTIMAL
                } else {
                    L::UNDEFINED
                })
                .final_layout(L::DEPTH_STENCIL_READ_ONLY_OPTIMAL)];
            let depth = vk::AttachmentReference {
                attachment: 0,
                layout: L::DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
            };
            let sub = [vk::SubpassDescription::default()
                .pipeline_bind_point(vk::PipelineBindPoint::GRAPHICS)
                .depth_stencil_attachment(&depth)];
            let deps = [
                vk::SubpassDependency::default()
                    .src_subpass(vk::SUBPASS_EXTERNAL)
                    .dst_subpass(0)
                    .src_stage_mask(if load {
                        S::TRANSFER
                    } else {
                        S::FRAGMENT_SHADER
                    })
                    .dst_stage_mask(S::EARLY_FRAGMENT_TESTS | S::LATE_FRAGMENT_TESTS)
                    .src_access_mask(if load {
                        A::TRANSFER_WRITE
                    } else {
                        A::SHADER_READ
                    })
                    .dst_access_mask(
                        A::DEPTH_STENCIL_ATTACHMENT_READ | A::DEPTH_STENCIL_ATTACHMENT_WRITE,
                    ),
                vk::SubpassDependency::default()
                    .src_subpass(0)
                    .dst_subpass(vk::SUBPASS_EXTERNAL)
                    .src_stage_mask(S::EARLY_FRAGMENT_TESTS | S::LATE_FRAGMENT_TESTS)
                    .dst_stage_mask(S::FRAGMENT_SHADER)
                    .src_access_mask(A::DEPTH_STENCIL_ATTACHMENT_WRITE)
                    .dst_access_mask(A::SHADER_READ),
            ];
            t.pass = d
                .create_render_pass(
                    &vk::RenderPassCreateInfo::default()
                        .attachments(&attachments)
                        .subpasses(&sub)
                        .dependencies(&deps),
                    None,
                )
                .map_err(err)?;
            t.fb = d
                .create_framebuffer(
                    &vk::FramebufferCreateInfo::default()
                        .render_pass(t.pass)
                        .attachments(&[image.view])
                        .width(image.w)
                        .height(image.h)
                        .layers(1),
                    None,
                )
                .map_err(err)?;
        }
        Ok(t)
    }
}

struct Pipeline<'a> {
    d: &'a Device,
    descriptor_layout: vk::DescriptorSetLayout,
    pool: vk::DescriptorPool,
    set: vk::DescriptorSet,
    layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
    vertex: vk::ShaderModule,
    fragment: vk::ShaderModule,
}
impl Drop for Pipeline<'_> {
    fn drop(&mut self) {
        unsafe {
            self.d.destroy_pipeline(self.pipeline, None);
            self.d.destroy_shader_module(self.vertex, None);
            self.d.destroy_shader_module(self.fragment, None);
            self.d.destroy_pipeline_layout(self.layout, None);
            self.d.destroy_descriptor_pool(self.pool, None);
            self.d
                .destroy_descriptor_set_layout(self.descriptor_layout, None)
        }
    }
}
fn spirv(bytes: &[u8]) -> LabResult<Vec<u32>> {
    let data = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(bytes, 2 * 1024 * 1024)
        .map_err(err)?;
    ash::util::read_spv(&mut Cursor::new(data)).map_err(err)
}
impl<'a> Pipeline<'a> {
    fn image(&self, family: Family, name: &str, desc: vk::DescriptorImageInfo) {
        let binding = family
            .samplers()
            .iter()
            .position(|&n| n == name)
            .expect("known sampler")
            + 1;
        unsafe {
            self.d.update_descriptor_sets(
                &[vk::WriteDescriptorSet::default()
                    .dst_set(self.set)
                    .dst_binding(binding as u32)
                    .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                    .image_info(&[desc])],
                &[],
            );
        }
    }
    unsafe fn bind(&self, cmd: vk::CommandBuffer) {
        self.d
            .cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, self.pipeline);
        self.d.cmd_bind_descriptor_sets(
            cmd,
            vk::PipelineBindPoint::GRAPHICS,
            self.layout,
            0,
            &[self.set],
            &[],
        );
    }

    fn new(
        ctx: &'a Context,
        family: Family,
        pass: vk::RenderPass,
        width: u32,
        height: u32,
        bank: &Bank<'a>,
        uniform: &Buffer<'a>,
    ) -> LabResult<Self> {
        Self::with_uniform(ctx, family, pass, width, height, bank, uniform, false, false, None)
    }
    fn dynamic(
        ctx: &'a Context,
        family: Family,
        pass: vk::RenderPass,
        width: u32,
        height: u32,
        bank: &Bank<'a>,
        uniform: &Buffer<'a>,
    ) -> LabResult<Self> {
        Self::with_uniform(ctx, family, pass, width, height, bank, uniform, true, false, None)
    }
    fn solid(ctx:&'a Context,family:Family,pass:vk::RenderPass,width:u32,height:u32,bank:&Bank<'a>,uniform:&Buffer<'a>)->LabResult<Self>{
        Self::with_uniform(ctx,family,pass,width,height,bank,uniform,false,true,None)
    }
    fn special(ctx:&'a Context,family:Family,pass:vk::RenderPass,width:u32,height:u32,bank:&Bank<'a>,uniform:&Buffer<'a>,id:u8)->LabResult<Self>{
        Self::with_uniform(ctx,family,pass,width,height,bank,uniform,false,true,Some(id))
    }
    unsafe fn bind_dynamic(&self, cmd: vk::CommandBuffer, offset: u32) {
        self.d
            .cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, self.pipeline);
        self.d.cmd_bind_descriptor_sets(
            cmd,
            vk::PipelineBindPoint::GRAPHICS,
            self.layout,
            0,
            &[self.set],
            &[offset],
        );
    }
    fn with_uniform(
        ctx: &'a Context,
        family: Family,
        pass: vk::RenderPass,
        width: u32,
        height: u32,
        bank: &Bank<'a>,
        uniform: &Buffer<'a>,
        dynamic: bool,
        solid: bool,
        material: Option<u8>,
    ) -> LabResult<Self> {
        let d = &ctx.device;
        let uniform_type = if dynamic {
            vk::DescriptorType::UNIFORM_BUFFER_DYNAMIC
        } else {
            vk::DescriptorType::UNIFORM_BUFFER
        };
        let mut p = Self {
            d,
            descriptor_layout: vk::DescriptorSetLayout::null(),
            pool: vk::DescriptorPool::null(),
            set: vk::DescriptorSet::null(),
            layout: vk::PipelineLayout::null(),
            pipeline: vk::Pipeline::null(),
            vertex: vk::ShaderModule::null(),
            fragment: vk::ShaderModule::null(),
        };
        unsafe {
            for format in [
                vk::Format::R32G32B32_SFLOAT,
                vk::Format::R8G8B8A8_SNORM,
                vk::Format::R8G8B8A8_UNORM,
            ] {
                if !ctx
                    .owner
                    .instance
                    .get_physical_device_format_properties(ctx.physical, format)
                    .buffer_features
                    .contains(vk::FormatFeatureFlags::VERTEX_BUFFER)
                {
                    return Err(format!("original vertex format unsupported {format:?}"));
                }
            }
            let mut bindings = vec![vk::DescriptorSetLayoutBinding::default()
                .binding(0)
                .descriptor_type(uniform_type)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT)];
            bindings.extend(family.samplers().iter().enumerate().map(|(i, _)| {
                vk::DescriptorSetLayoutBinding::default()
                    .binding(i as u32 + 1)
                    .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                    .descriptor_count(1)
                    .stage_flags(vk::ShaderStageFlags::FRAGMENT)
            }));
            p.descriptor_layout = d
                .create_descriptor_set_layout(
                    &vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings),
                    None,
                )
                .map_err(err)?;
            let layouts = [p.descriptor_layout];
            p.layout = d
                .create_pipeline_layout(
                    &vk::PipelineLayoutCreateInfo::default().set_layouts(&layouts),
                    None,
                )
                .map_err(err)?;
            let mut sizes = vec![
                vk::DescriptorPoolSize::default()
                    .ty(uniform_type)
                    .descriptor_count(1),
                vk::DescriptorPoolSize::default()
                    .ty(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                    .descriptor_count(family.samplers().len() as u32),
            ];
            sizes.retain(|x| x.descriptor_count != 0);
            p.pool = d
                .create_descriptor_pool(
                    &vk::DescriptorPoolCreateInfo::default()
                        .max_sets(1)
                        .pool_sizes(&sizes),
                    None,
                )
                .map_err(err)?;
            p.set = d
                .allocate_descriptor_sets(
                    &vk::DescriptorSetAllocateInfo::default()
                        .descriptor_pool(p.pool)
                        .set_layouts(&layouts),
                )
                .map_err(err)?[0];
            let info = [vk::DescriptorBufferInfo::default()
                .buffer(uniform.handle)
                .range(family.uniform_size() as u64)];
            let imgs = family
                .samplers()
                .iter()
                .map(|n| {
                    if family == Family::Hud && *n == "atlas" {
                        bank.desc("uiAtlas")
                    } else if matches!(
                        *n,
                        "scene" | "ambientOcclusion" | "sceneDepth" | "scenePreview"
                    ) {
                        bank.desc("grain")
                    } else {
                        bank.desc(n)
                    }
                })
                .collect::<Vec<_>>();
            let mut writes = vec![vk::WriteDescriptorSet::default()
                .dst_set(p.set)
                .dst_binding(0)
                .descriptor_type(uniform_type)
                .buffer_info(&info)];
            writes.extend(imgs.iter().enumerate().map(|(i, x)| {
                vk::WriteDescriptorSet::default()
                    .dst_set(p.set)
                    .dst_binding(i as u32 + 1)
                    .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                    .image_info(std::slice::from_ref(x))
            }));
            d.update_descriptor_sets(&writes, &[]);
            let (vs, fs) = family.spirv();
            let (vs, fs) = if bank.botanical && matches!(family, Family::Summer | Family::Winter) {
                if family.fields() != layout::BOTANICAL_WORLD_FIELDS
                    || family.uniform_size() != layout::BOTANICAL_WORLD_BYTES
                    || family.samplers() != layout::BOTANICAL_WORLD_SAMPLERS
                {
                    return Err("botanical world ABI mismatch".into());
                }
                let fs = match family {
                    Family::Summer => &include_bytes!(
                        "../material_shaders/botanical_world_world_summer.frag.spv.zlib"
                    )[..],
                    Family::Winter => {
                        &include_bytes!("../material_shaders/botanical_world_world.frag.spv.zlib")[..]
                    }
                    _ => unreachable!(),
                };
                (
                    &include_bytes!("../material_shaders/botanical_world_world.vert.spv.zlib")[..],
                    fs,
                )
            } else {
                (vs, fs)
            };
            let fs = if solid {
                match (family,bank.botanical) {
                    (Family::Summer,true)=>&include_bytes!("../material_shaders/botanical_world_world_summer_solid.frag.spv.zlib")[..],
                    (Family::Winter,true)=>&include_bytes!("../material_shaders/botanical_world_world_solid.frag.spv.zlib")[..],
                    (Family::Summer,false)=>&include_bytes!("../material_shaders/world_summer_solid.frag.spv.zlib")[..],
                    (Family::Winter,false)=>&include_bytes!("../material_shaders/world_solid.frag.spv.zlib")[..],
                    (Family::City,_)=>&include_bytes!("../material_shaders/meridian_solid.frag.spv.zlib")[..],
                    (Family::Grass,_)=>&include_bytes!("../material_shaders/botanical_grass_blades.frag.spv.zlib")[..],
                    _=>return Err("solid pipeline only for main opaque map".into()),
                }
            } else {fs};
            let fs=match (family,material){
                (_,None)=>fs,
                (Family::Summer,Some(254))=>&include_bytes!("../material_shaders/world_main_depth_only.frag.spv.zlib")[..],
                (Family::Summer,Some(40))=>&include_bytes!("../material_shaders/botanical_world_world_summer_m40.frag.spv.zlib")[..],
                (Family::Summer,Some(90))=>&include_bytes!("../material_shaders/botanical_world_world_summer_m90.frag.spv.zlib")[..],
                (Family::Winter,Some(40))=>&include_bytes!("../material_shaders/botanical_world_world_m40.frag.spv.zlib")[..],
                (Family::Winter,Some(90))=>&include_bytes!("../material_shaders/botanical_world_world_m90.frag.spv.zlib")[..],
                (Family::City,Some(1))=>&include_bytes!("../material_shaders/meridian_m1.frag.spv.zlib")[..],
                _=>return Err("unknown material specialization".into()),
            };
            p.vertex = d
                .create_shader_module(
                    &vk::ShaderModuleCreateInfo::default().code(&spirv(vs)?),
                    None,
                )
                .map_err(err)?;
            p.fragment = d
                .create_shader_module(
                    &vk::ShaderModuleCreateInfo::default().code(&spirv(fs)?),
                    None,
                )
                .map_err(err)?;
            let stages = [
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::VERTEX)
                    .module(p.vertex)
                    .name(c"main"),
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::FRAGMENT)
                    .module(p.fragment)
                    .name(c"main"),
            ];
            let binding = [vk::VertexInputBindingDescription {
                binding: 0,
                stride: if family == Family::Particles { 64 } else { 20 },
                input_rate: if matches!(
                    family,
                    Family::Grass | Family::GrassDepth | Family::Particles
                ) {
                    vk::VertexInputRate::INSTANCE
                } else {
                    vk::VertexInputRate::VERTEX
                },
            }];
            let a = [
                vk::VertexInputAttributeDescription {
                    location: 0,
                    binding: 0,
                    format: vk::Format::R32G32B32_SFLOAT,
                    offset: 0,
                },
                vk::VertexInputAttributeDescription {
                    location: 1,
                    binding: 0,
                    format: vk::Format::R8G8B8A8_SNORM,
                    offset: 12,
                },
                vk::VertexInputAttributeDescription {
                    location: 2,
                    binding: 0,
                    format: vk::Format::R8G8B8A8_UNORM,
                    offset: 16,
                },
            ];
            let particle_attributes = [0, 1, 2, 3].map(|i| vk::VertexInputAttributeDescription {
                location: i,
                binding: 0,
                format: vk::Format::R32G32B32A32_SFLOAT,
                offset: i * 16,
            });
            let hud_attributes = [
                vk::VertexInputAttributeDescription {
                    location: 0,
                    binding: 0,
                    format: vk::Format::R32G32B32A32_SFLOAT,
                    offset: 0,
                },
                vk::VertexInputAttributeDescription {
                    location: 1,
                    binding: 0,
                    format: vk::Format::R8G8B8A8_UNORM,
                    offset: 16,
                },
            ];
            let post = matches!(
                family,
                Family::FinalAo
                    | Family::FinalSummer
                    | Family::FinalWinter
                    | Family::FinalCopy
                    | Family::Display
            );
            let fullscreen = post || matches!(family, Family::Sky | Family::WinterSky);
            let vi = if fullscreen {
                vk::PipelineVertexInputStateCreateInfo::default()
            } else {
                vk::PipelineVertexInputStateCreateInfo::default()
                    .vertex_binding_descriptions(&binding)
                    .vertex_attribute_descriptions(if family == Family::Hud {
                        &hud_attributes[..]
                    } else if family == Family::Particles {
                        &particle_attributes[..]
                    } else if matches!(family, Family::SeaSummer | Family::SeaWinter) {
                        &a[..1]
                    } else {
                        &a
                    })
            };
            let ia = vk::PipelineInputAssemblyStateCreateInfo::default()
                .topology(vk::PrimitiveTopology::TRIANGLE_LIST);
            // Positive viewport preserves raw GL framebuffer row ordering.
            // Projection depth was adapted in the generated vertex shader.
            let vp = [vk::Viewport {
                x: 0.,
                y: 0.,
                width: width as f32,
                height: height as f32,
                min_depth: 0.,
                max_depth: 1.,
            }];
            let rect = [vk::Rect2D {
                offset: vk::Offset2D { x: 0, y: 0 },
                extent: vk::Extent2D { width, height },
            }];
            let view = vk::PipelineViewportStateCreateInfo::default()
                .viewports(&vp)
                .scissors(&rect);
            let dynamic_states=[vk::DynamicState::VIEWPORT,vk::DynamicState::SCISSOR];
            let dynamic_state=vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dynamic_states);
            let raster = vk::PipelineRasterizationStateCreateInfo::default()
                .polygon_mode(vk::PolygonMode::FILL)
                .cull_mode(vk::CullModeFlags::NONE)
                .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
                .line_width(1.);
            let samples = vk::PipelineMultisampleStateCreateInfo::default()
                .rasterization_samples(vk::SampleCountFlags::TYPE_1);
            let depth = vk::PipelineDepthStencilStateCreateInfo::default()
                .depth_test_enable(!post && family != Family::Hud)
                .depth_write_enable(
                    !fullscreen
                        && family != Family::Hud
                        && !matches!(
                            family,
                            Family::Glass
                                | Family::CityContact
                                | Family::Particles
                                | Family::DecalSummer
                                | Family::DecalWinter
                        ),
                )
                .depth_compare_op(vk::CompareOp::LESS_OR_EQUAL);
            let blend = [vk::PipelineColorBlendAttachmentState::default()
                .color_write_mask(if material==Some(254){vk::ColorComponentFlags::empty()}else{vk::ColorComponentFlags::RGBA})
                .blend_enable(matches!(
                    family,
                    Family::Glass
                        | Family::CityContact
                        | Family::Particles
                        | Family::Hud
                        | Family::DecalSummer
                        | Family::DecalWinter
                ))
                .src_color_blend_factor(if family == Family::Particles {
                    vk::BlendFactor::ONE
                } else {
                    vk::BlendFactor::SRC_ALPHA
                })
                .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
                .color_blend_op(vk::BlendOp::ADD)
                .src_alpha_blend_factor(if family == Family::Particles {
                    vk::BlendFactor::ONE
                } else {
                    vk::BlendFactor::SRC_ALPHA
                })
                .dst_alpha_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
                .alpha_blend_op(vk::BlendOp::ADD)];
            let cb = vk::PipelineColorBlendStateCreateInfo::default().attachments(
                if matches!(
                    family,
                    Family::Depth | Family::ActorDepth | Family::TrafficDepth | Family::GrassDepth
                ) {
                    &[]
                } else {
                    &blend
                },
            );
            match d.create_graphics_pipelines(
                ctx.pipeline_cache,
                &[vk::GraphicsPipelineCreateInfo::default()
                    .stages(&stages)
                    .vertex_input_state(&vi)
                    .input_assembly_state(&ia)
                    .viewport_state(&view)
                    .dynamic_state(&dynamic_state)
                    .rasterization_state(&raster)
                    .multisample_state(&samples)
                    .depth_stencil_state(&depth)
                    .color_blend_state(&cb)
                    .layout(p.layout)
                    .render_pass(pass)
                    .subpass(0)],
                None,
            ) {
                Ok(v) => p.pipeline = v[0],
                Err((v, e)) => {
                    for x in v {
                        d.destroy_pipeline(x, None)
                    }
                    return Err(err(e));
                }
            }
        }
        Ok(p)
    }
}
// A deliberately exact cache: immutable arena generation, full original
// candidate list, and exact light matrix. It cannot accidentally reuse stale
// shadows after changing mesh, camera/light, range or cutout geometry.
#[derive(PartialEq)]
struct ShadowKey {
    generation: u64,
    light: [f32; 16],
    candidates: Vec<Candidate>,
    mixed: Option<(u64, Vec<Candidate>)>,
}
struct LivePresent<'b, 'a> {
    presenter: &'b mut Presenter<'a>,
    display: &'b mut DisplayGpu<'a>,
    extent: vk::Extent2D,
    outcome: &'b mut Option<FrameOutcome>,
}
#[derive(Default,Copy,Clone,Debug)]
pub(super) struct DrawSummary {
    #[cfg(feature="software-hiz")] pub hiz:crate::engine2::hiz::Stats,
    pub source_commands:usize,
    pub emitted_commands:usize,
    pub triangles:u64,
    pub solid_triangles:u64,
    pub specialized_triangles:u64,
    #[cfg(feature="software-meshlets")] pub meshlets:crate::engine2::meshlets::Stats,
    #[cfg(feature="software-meshlets")] pub meshlet_bytes:usize,
    #[cfg(feature="software-meshlets")] pub meshlet_count:usize,
    #[cfg(feature="software-meshlets")] pub material_draw_us:u64,
}
pub(super) struct MaterialRenderer<'a> {
    ctx: &'a Context,
    target: Target<'a>,
    shadow: ShadowTarget<'a>,
    depth_uniform: Buffer<'a>,
    sky_uniform: Buffer<'a>,
    shadow_pipeline: Pipeline<'a>,
    sky_pipelines: Vec<Pipeline<'a>>,
    shadow_key: Option<ShadowKey>,
    mesh_generation: u64,
    last_cache_hit: bool,
    uniform: Buffer<'a>,
    surface: Option<SurfaceGpu<'a>>,
    actors: Option<ActorGpu<'a>>,
    grass: Option<GrassGpu<'a>>,
    particles: Option<ParticleGpu<'a>>,
    final_gpu: Option<FinalGpu<'a>>,
    decals: Option<DecalGpu<'a>>,
    bank: Bank<'a>,
    pipelines: Vec<Pipeline<'a>>,
    solid_pipelines: Vec<Pipeline<'a>>,
    material_pipelines: Vec<BTreeMap<u8,Pipeline<'a>>>,
    terrain_depth: Option<Pipeline<'a>>,
    #[cfg(feature="software-hiz")] hiz_gpu:Option<hiz_gpu::Gpu<'a>>,
    pub draw_summary:DrawSummary,
    readback: Buffer<'a>,
    upload: Upload<'a>,
    timer: Option<timing::GpuTimer<'a>>,
    city_glass: Option<city_glass::CityGlassGpu<'a>>,
    city_glass_ranges: Vec<Candidate>,
    doors: Option<DoorGpu<'a>>,
    mixed: Option<LayerGpu<'a>>,
    quarry_detail:crate::scenery::LimestoneCache,
    quarry_detail_buffer:Option<Buffer<'a>>,
}
impl<'a> MaterialRenderer<'a> {
    #[cfg(feature="astc-textures")]
    pub(super) fn astc_stats(&self)->(usize,u64){(self.bank.astc_images,self.bank.resident_bytes)}

    pub(super) fn new(ctx: &'a Context) -> LabResult<Self> {
        Self::with_botanical(ctx, false)
    }
    pub(super) fn with_botanical(ctx: &'a Context, botanical: bool) -> LabResult<Self> {
        Self::with_options(ctx, botanical, false, WIDTH, HEIGHT, None, SHADOW_SIZE)
    }
    pub(super) fn with_final(ctx: &'a Context) -> LabResult<Self> {
        Self::with_final_extent(ctx, WIDTH, HEIGHT)
    }
    pub(super) fn with_final_extent(ctx: &'a Context, w: u32, h: u32) -> LabResult<Self> {
        Self::with_final_split_extent(ctx, (w, h), (w, h))
    }
    pub(super) fn with_final_split_extent(
        ctx: &'a Context,
        scene: (u32, u32),
        display: (u32, u32),
    ) -> LabResult<Self> {
        Self::with_final_split_shadow(ctx, scene, display, SHADOW_SIZE)
    }
    pub(super) fn with_final_split_shadow(
        ctx: &'a Context,
        scene: (u32, u32),
        display: (u32, u32),
        shadow_size: u32,
    ) -> LabResult<Self> {
        Self::with_options(
            ctx,
            true,
            true,
            scene.0,
            scene.1,
            Some(display),
            shadow_size,
        )
    }
    fn with_options(
        ctx: &'a Context,
        botanical: bool,
        final_render: bool,
        w: u32,
        h: u32,
        display: Option<(u32, u32)>,
        shadow_size: u32,
    ) -> LabResult<Self> {
        let display = display.unwrap_or((w, h));
        let limit = unsafe {
            ctx.owner
                .instance
                .get_physical_device_properties(ctx.physical)
                .limits
                .max_image_dimension2_d
        };
        if w == 0
            || h == 0
            || w > limit
            || h > limit
            || display.0 == 0
            || display.1 == 0
            || display.0 > limit
            || display.1 > limit
        {
            return Err("invalid renderer extent".into());
        }
        let mut upload = Upload::new(ctx)?;
        let target = if final_render {
            Target::with_flags(ctx, w, h, true, true)?
        } else {
            Target::new(ctx, w, h)?
        };
        let uniform = Buffer::new(
            ctx,
            layout::CITY_BYTES.max(layout::WORLD_BYTES) as u64,
            vk::BufferUsageFlags::UNIFORM_BUFFER,
        )?;
        let mut bank = Bank::new(ctx, &mut upload, botanical, shadow_size)?;
        let final_gpu = if final_render {
            bank.add_final_sources(ctx, &mut upload)?;
            Some(FinalGpu::new(ctx, &bank, &target, display)?)
        } else {
            None
        };
        println!("Device-local source textures: {} decoded original bytes, {} unique images, {} allocated bytes",bank.decoded_bytes,bank.images.len(),bank.resident_bytes);
        let pipelines = [Family::Summer, Family::Winter, Family::City]
            .into_iter()
            .map(|f| Pipeline::new(ctx, f, target.pass, target.w, target.h, &bank, &uniform))
            .collect::<LabResult<Vec<_>>>()?;
        let solid_pipelines=[Family::Summer,Family::Winter,Family::City].into_iter()
            .map(|f|Pipeline::solid(ctx,f,target.pass,target.w,target.h,&bank,&uniform)).collect::<LabResult<Vec<_>>>()?;
        let material_pipelines=[Family::Summer,Family::Winter,Family::City].into_iter().map(|f|{
            let ids:&[u8]=if f==Family::City{&[1]}else if botanical{&[40,90]}else{&[]};
            ids.iter().map(|&id|Ok((id,Pipeline::special(ctx,f,target.pass,target.w,target.h,&bank,&uniform,id)?))).collect::<LabResult<BTreeMap<_,_>>>()
        }).collect::<LabResult<Vec<_>>>()?;
        let terrain_depth=if botanical && final_render{
            Some(Pipeline::special(ctx,Family::Summer,target.pass,target.w,target.h,&bank,&uniform,254)?)
        }else{None};
        let shadow = ShadowTarget::new(ctx, &bank)?;
        let depth_uniform = Buffer::new(
            ctx,
            layout::DEPTH_BYTES as u64,
            vk::BufferUsageFlags::UNIFORM_BUFFER,
        )?;
        let sky_uniform = Buffer::new(
            ctx,
            layout::SKY_BYTES.max(layout::WINTER_SKY_BYTES) as u64,
            vk::BufferUsageFlags::UNIFORM_BUFFER,
        )?;
        let shadow_pipeline = Pipeline::new(
            ctx,
            Family::Depth,
            shadow.pass,
            shadow_size,
            shadow_size,
            &bank,
            &depth_uniform,
        )?;
        let sky_pipelines = [Family::Sky, Family::WinterSky]
            .into_iter()
            .map(|f| Pipeline::new(ctx, f, target.pass, target.w, target.h, &bank, &sky_uniform))
            .collect::<LabResult<Vec<_>>>()?;
        let readback = Buffer::new(
            ctx,
            (u64::from(w) * u64::from(h)).max(u64::from(display.0) * u64::from(display.1)) * 4,
            vk::BufferUsageFlags::TRANSFER_DST,
        )?;
        Ok(Self {
            ctx,
            target,
            shadow,
            depth_uniform,
            sky_uniform,
            shadow_pipeline,
            sky_pipelines,
            shadow_key: None,
            mesh_generation: 0,
            last_cache_hit: false,
            uniform,
            surface: None,
            actors: None,
            grass: None,
            particles: None,
            final_gpu,
            decals: None,
            bank,
            pipelines,
            solid_pipelines,
            material_pipelines,
            terrain_depth,
            #[cfg(feature="software-hiz")] hiz_gpu:if crate::engine2::hiz::active(){hiz_gpu::Gpu::new(ctx).ok()}else{None},
            draw_summary:DrawSummary::default(),
            readback,
            upload,
            timer: None,
            city_glass: None,
            city_glass_ranges: vec![],
            doors: None,
            mixed: None,
            quarry_detail:crate::scenery::LimestoneCache::default(),
            quarry_detail_buffer:None,
        })
    }
    /// Reconfigure only quality-dependent render attachments, after the
    /// presenter has confirmed ALL renderer submission fences. Render-pass
    /// formats/subpass layouts stay compatible. No uploads, model/texture
    /// decoding, pipeline compilation, device_wait_idle or WSI rebuild here.
    /// Build all replacements first so a failed allocation leaves the old
    /// complete configuration available for safe cleanup.
    pub(super) fn resize_live(&mut self,scene:(u32,u32),display:(u32,u32),shadow_size:u32)->LabResult<()>{
        let ctx=self.ctx;
        if scene.0==0||scene.1==0||display.0==0||display.1==0||shadow_size==0{return Err("invalid live extent".into());}
        let target=if (self.target.w,self.target.h)!=scene {
            Some(Target::with_flags(ctx,scene.0,scene.1,true,true)?)
        }else{None};
        let scene_target=target.as_ref().unwrap_or(&self.target);
        let final_gpu=self.final_gpu.as_ref().ok_or("live final renderer unavailable")?;
        let final_targets=final_gpu.prepare_resize(ctx,scene_target,display)?;
        let shadow=if self.bank.images["shade"].w!=shadow_size{
            let image=Image::shadow(ctx,shadow_size)?;
            if image.format!=self.bank.images["shade"].format{return Err("incompatible live depth format".into());}
            let pass=ShadowTarget::for_image(ctx,&image,false)?;
            let actor=self.actors.as_ref().ok_or("live actor renderer unavailable")?;
            let merged=actor.prepare_shadow_resize(ctx,shadow_size)?;
            Some((pass,image,merged))
        }else{None};
        let bytes=(u64::from(scene.0)*u64::from(scene.1)).max(u64::from(display.0)*u64::from(display.1))*4;
        let readback=if self.readback.size<bytes {Some(Buffer::new(ctx,bytes,vk::BufferUsageFlags::TRANSFER_DST)?)}else{None};
        // No fallible operations past this point. Rebind final descriptors
        // while the old and replacement images are simultaneously valid.
        self.final_gpu.as_mut().unwrap().install_resize(scene_target,final_targets);
        if let Some(t)=target{self.target=t;}
        if let Some((pass,image,merged))=shadow{
            self.actors.as_mut().unwrap().install_shadow_resize(merged);
            self.shadow=pass;
            let old=self.bank.images.insert("shade",image).unwrap();
            self.bank.resident_bytes=self.bank.resident_bytes-old.allocation_bytes+self.bank.images["shade"].allocation_bytes;
            self.shadow_key=None;
        }
        if let Some(b)=readback {self.readback=b;}
        Ok(())
    }
    #[cfg(target_os="linux")]
    pub(super) fn resident_signature(&self)->(Vec<(String,u64)>,Vec<u64>,usize,u64){
        use ash::vk::Handle;
        let source=self.bank.images.iter().filter(|(n,_)|**n!="shade").map(|(n,i)|(n.to_string(),i.image.as_raw())).collect();
        let pipelines=self.pipelines.iter().chain(&self.solid_pipelines).chain(&self.sky_pipelines).map(|p|p.pipeline.as_raw()).collect();
        (source,pipelines,self.bank.decoded_bytes,self.actors.as_ref().unwrap().geometry_signature())
    }
    #[cfg(target_os="linux")]
    pub(super) fn live_attachment_sizes(&self)->((u32,u32),(u32,u32),u32,u64){
        let f=self.final_gpu.as_ref().unwrap();
        ((self.target.w,self.target.h),(f.output.w,f.output.h),self.bank.images["shade"].w,
         self.target.color.allocation_bytes+self.target.depth.allocation_bytes+self.bank.images["shade"].allocation_bytes+self.actors.as_ref().unwrap().shadow_bytes()+f.attachment_bytes())
    }
    pub(super) fn enable_mixed_layers(&mut self) -> LabResult<()> {
        self.mixed = Some(LayerGpu::new(self.ctx, &self.bank, &self.target)?);
        self.surface
            .as_mut()
            .ok_or("mixed reflections need surface renderer")?
            .enable_mixed(self.ctx, &self.bank)?;
        Ok(())
    }
    pub(super) fn enable_garage_doors(&mut self) -> LabResult<()> {
        let pass = self
            .actors
            .as_ref()
            .ok_or("garage door shadow needs actors")?
            .shadow_pass();
        self.doors = Some(DoorGpu::new(
            self.ctx,
            pass,
            &self.bank,
            &self.depth_uniform,
        )?);
        Ok(())
    }
    pub(super) fn set_garage_doors(&mut self, open: f32, eye: Vec3) -> LabResult<()> {
        self.doors
            .as_mut()
            .ok_or("garage doors not enabled")?
            .prepare(self.ctx, open, eye)
    }
    pub(super) fn enable_city_glass(&mut self) -> LabResult<()> {
        self.city_glass = Some(city_glass::CityGlassGpu::new(
            self.ctx,
            &self.target,
            &self.bank,
            &self.uniform,
        )?);
        Ok(())
    }
    pub(super) fn set_city_glass(&mut self, ranges: Vec<Candidate>) {
        self.city_glass_ranges = ranges;
    }
    pub(super) fn enable_timer(&mut self) -> bool {
        self.timer = timing::GpuTimer::new(self.ctx).ok().flatten();
        self.timer.is_some()
    }
    pub(super) fn collect_timing(&mut self) -> Option<GpuSample> {
        self.timer.as_mut()?.collect()
    }
    pub(super) fn enable_surfaces(
        &mut self,
        world: &World,
        geometry: &SurfaceGeometry,
    ) -> LabResult<()> {
        self.bank
            .add_surface_sources(self.ctx, &mut self.upload, world)?;
        self.surface = Some(SurfaceGpu::new(
            self.ctx,
            &mut self.upload,
            &self.bank,
            &self.target,
            geometry,
        )?);
        Ok(())
    }
    pub(super) fn enable_actors(&mut self, geometry: &ActorGeometry) -> LabResult<()> {
        self.bank.add_actor_sources(self.ctx, &mut self.upload)?;
        let surface = self
            .surface
            .as_ref()
            .ok_or("enable surfaces before actors")?;
        self.actors = Some(ActorGpu::new(
            self.ctx,
            &mut self.upload,
            &self.bank,
            &self.target,
            surface,
            geometry,
        )?);
        Ok(())
    }
    /// Diagnostic-only internal source color for an independent split-size
    /// GLES resolve comparison. Live presentation never calls this.
    #[cfg(target_os = "linux")]
    pub(super) fn read_scene_color(&mut self) -> LabResult<Vec<u8>> {
        if self.final_gpu.is_none() {
            return Err("sampled scene not initialized".into());
        }
        let color = &self.target.color;
        let d = &self.ctx.device;
        use vk::{AccessFlags as A, ImageLayout as L, PipelineStageFlags as S};
        let (w, h) = (self.target.w, self.target.h);
        self.upload.0.run(|cmd| unsafe {
            color.barrier(
                cmd,
                0,
                1,
                L::SHADER_READ_ONLY_OPTIMAL,
                L::TRANSFER_SRC_OPTIMAL,
                S::COLOR_ATTACHMENT_OUTPUT | S::FRAGMENT_SHADER,
                S::TRANSFER,
                A::COLOR_ATTACHMENT_WRITE | A::SHADER_READ,
                A::TRANSFER_READ,
            );
            let region = [vk::BufferImageCopy::default()
                .image_subresource(color.levels(0))
                .image_extent(vk::Extent3D {
                    width: w,
                    height: h,
                    depth: 1,
                })];
            d.cmd_copy_image_to_buffer(
                cmd,
                color.image,
                L::TRANSFER_SRC_OPTIMAL,
                self.readback.handle,
                &region,
            );
            color.barrier(
                cmd,
                0,
                1,
                L::TRANSFER_SRC_OPTIMAL,
                L::SHADER_READ_ONLY_OPTIMAL,
                S::TRANSFER,
                S::FRAGMENT_SHADER,
                A::TRANSFER_READ,
                A::SHADER_READ,
            );
            d.cmd_pipeline_barrier(
                cmd,
                S::TRANSFER,
                S::HOST,
                vk::DependencyFlags::empty(),
                &[vk::MemoryBarrier::default()
                    .src_access_mask(A::TRANSFER_WRITE)
                    .dst_access_mask(A::HOST_READ)],
                &[],
                &[],
            );
            Ok(())
        })?;
        let mut bytes = vec![0; w as usize * h as usize * 4];
        unsafe {
            let ptr = d
                .map_memory(
                    self.readback.memory,
                    0,
                    self.readback.size,
                    vk::MemoryMapFlags::empty(),
                )
                .map_err(err)?;
            std::ptr::copy_nonoverlapping(ptr.cast::<u8>(), bytes.as_mut_ptr(), bytes.len());
            d.unmap_memory(self.readback.memory);
        }
        Ok(bytes)
    }
    /// Read the final GPU image that actually fed WSI, after its submission
    /// fence. No alternate renderer or screenshot simulation.
    #[cfg(target_os="linux")]
    pub(super) fn read_presented_output(&mut self)->LabResult<Vec<u8>>{
        let f=self.final_gpu.as_ref().ok_or("final output unavailable")?;
        let result=&f.output.color;
        let d=&self.ctx.device;
        use vk::{AccessFlags as A,ImageLayout as L,PipelineStageFlags as S};
        self.upload.0.run(|cmd|unsafe{
            result.barrier(cmd,0,1,L::SHADER_READ_ONLY_OPTIMAL,L::TRANSFER_SRC_OPTIMAL,S::FRAGMENT_SHADER,S::TRANSFER,A::SHADER_READ,A::TRANSFER_READ);
            let region=[vk::BufferImageCopy::default().image_subresource(result.levels(0)).image_extent(vk::Extent3D{width:f.output.w,height:f.output.h,depth:1})];
            d.cmd_copy_image_to_buffer(cmd,result.image,L::TRANSFER_SRC_OPTIMAL,self.readback.handle,&region);
            result.barrier(cmd,0,1,L::TRANSFER_SRC_OPTIMAL,L::SHADER_READ_ONLY_OPTIMAL,S::TRANSFER,S::FRAGMENT_SHADER,A::TRANSFER_READ,A::SHADER_READ);
            d.cmd_pipeline_barrier(cmd,S::TRANSFER,S::HOST,vk::DependencyFlags::empty(),&[vk::MemoryBarrier::default().src_access_mask(A::TRANSFER_WRITE).dst_access_mask(A::HOST_READ)],&[],&[]);
            Ok(())
        })?;
        let mut bytes=vec![0;f.output.w as usize*f.output.h as usize*4];
        unsafe{let ptr=d.map_memory(self.readback.memory,0,self.readback.size,vk::MemoryMapFlags::empty()).map_err(err)?;std::ptr::copy_nonoverlapping(ptr.cast::<u8>(),bytes.as_mut_ptr(),bytes.len());d.unmap_memory(self.readback.memory);}
        Ok(bytes)
    }
    // Linux reference diagnostic only. Runtime composition samples the real
    // depth image directly and never invokes this readback.
    #[cfg(target_os = "linux")]
    pub(super) fn read_final_depth(&mut self) -> LabResult<Vec<f32>> {
        if self.final_gpu.is_none() {
            return Err("sampled scene depth not initialized".into());
        }
        let depth = &self.target.depth;
        let d = &self.ctx.device;
        use vk::{AccessFlags as A, ImageLayout as L, PipelineStageFlags as S};
        self.upload.0.run(|cmd| unsafe {
            depth.barrier(
                cmd,
                0,
                1,
                L::DEPTH_STENCIL_READ_ONLY_OPTIMAL,
                L::TRANSFER_SRC_OPTIMAL,
                S::FRAGMENT_SHADER | S::EARLY_FRAGMENT_TESTS | S::LATE_FRAGMENT_TESTS,
                S::TRANSFER,
                A::SHADER_READ | A::DEPTH_STENCIL_ATTACHMENT_WRITE,
                A::TRANSFER_READ,
            );
            let r = [vk::BufferImageCopy::default()
                .image_subresource(depth.levels(0))
                .image_extent(vk::Extent3D {
                    width: self.target.w,
                    height: self.target.h,
                    depth: 1,
                })];
            d.cmd_copy_image_to_buffer(
                cmd,
                depth.image,
                L::TRANSFER_SRC_OPTIMAL,
                self.readback.handle,
                &r,
            );
            depth.barrier(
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
            d.cmd_pipeline_barrier(
                cmd,
                S::TRANSFER,
                S::HOST,
                vk::DependencyFlags::empty(),
                &[vk::MemoryBarrier::default()
                    .src_access_mask(A::TRANSFER_WRITE)
                    .dst_access_mask(A::HOST_READ)],
                &[],
                &[],
            );
            Ok(())
        })?;
        unsafe {
            let ptr = d
                .map_memory(
                    self.readback.memory,
                    0,
                    self.readback.size,
                    vk::MemoryMapFlags::empty(),
                )
                .map_err(err)?;
            let words = std::slice::from_raw_parts(
                ptr.cast::<u32>(),
                self.target.w as usize * self.target.h as usize,
            );
            let values = words
                .iter()
                .map(|&x| {
                    if depth.format == vk::Format::D32_SFLOAT {
                        f32::from_bits(x)
                    } else {
                        (x & 0xffffff) as f32 / 16777215.
                    }
                })
                .collect::<Vec<_>>();
            d.unmap_memory(self.readback.memory);
            if !values.iter().all(|x| x.is_finite() && *x >= 0. && *x <= 1.) {
                return Err("invalid scene depth".into());
            }
            Ok(values)
        }
    }
    pub(super) fn enable_decals(&mut self) -> LabResult<()> {
        self.decals = Some(DecalGpu::new(self.ctx, &self.bank, &self.target)?);
        Ok(())
    }
    pub(super) fn set_decals(&mut self, frame: &DecalFrame) -> LabResult<()> {
        self.decals
            .as_mut()
            .ok_or("decals not enabled")?
            .prepare(frame)
    }
    pub(super) fn set_final(&mut self, frame: &FinalFrame) -> LabResult<()> {
        self.final_gpu
            .as_mut()
            .ok_or("final renderer not enabled")?
            .prepare(self.ctx, frame)
    }
    pub(super) fn enable_particles(&mut self) -> LabResult<()> {
        self.particles = Some(ParticleGpu::new(self.ctx, &self.bank, &self.target)?);
        Ok(())
    }
    pub(super) fn set_quarry_detail(&mut self,world:&World,eye:Vec3)->LabResult<()>{
        if self.quarry_detail.update(world,eye.xz())&&!self.quarry_detail.vertices.is_empty(){
            if self.quarry_detail_buffer.is_none(){
                self.quarry_detail_buffer=Some(Buffer::new(self.ctx,(crate::scenery::LIMESTONE_MAX_VERTICES*20)as u64,vk::BufferUsageFlags::VERTEX_BUFFER)?);
            }
            self.quarry_detail_buffer.as_ref().unwrap().write_bytes(vertex_bytes(&self.quarry_detail.vertices))?;
        }
        Ok(())
    }
    pub(super) fn set_particles(&mut self, frame: &particles::ParticleFrame) -> LabResult<()> {
        self.particles
            .as_mut()
            .ok_or("particles not enabled")?
            .prepare(frame)
    }
    pub(super) fn enable_grass(&mut self) -> LabResult<()> {
        let actor = self.actors.as_ref().ok_or("enable actors before grass")?;
        self.grass = Some(GrassGpu::new(
            self.ctx,
            &self.bank,
            &self.target,
            actor.shadow_pass(),
        )?);
        Ok(())
    }
    pub(super) fn set_grass(&mut self, frame: &GrassFrame) -> LabResult<()> {
        self.grass
            .as_mut()
            .ok_or("grass not enabled")?
            .prepare(self.ctx, frame)
    }
    pub(super) fn stream_city(
        &mut self,
        arena: &mut CityArena<'a>,
        eye: Vec3,
    ) -> LabResult<city_arena::CityFrame> {
        let frame = arena.update(self.ctx, &mut self.upload.0, eye)?;
        if frame.changed {
            self.mesh_generation = self
                .mesh_generation
                .checked_add(1)
                .ok_or("mesh generation exhausted")?;
            arena.set_generation(self.mesh_generation);
        }
        Ok(frame)
    }
    pub(super) fn mesh(&mut self, g: &Geometry) -> LabResult<GpuMesh<'a>> {
        let mut mesh = GpuMesh::upload(self.ctx, &mut self.upload, g)?;
        #[cfg(feature="software-meshlets")]
        if crate::engine2::meshlets::active(){
            let start=std::time::Instant::now();
            mesh.meshlet_index=crate::engine2::meshlets::MeshletIndex::from_geometry(g);
            eprintln!("MESHLETS_BUILD count={} bytes={} ms={:.2}",mesh.meshlet_index.count(),mesh.meshlet_index.bytes(),start.elapsed().as_secs_f64()*1000.);
        }
        #[cfg(feature="software-hiz")] if crate::engine2::hiz::active(){
            mesh.occluders=crate::engine2::hiz::FaceTable::new(crate::engine2::hiz::faces(g,g.indices.len(),false));
            eprintln!("HIZ_OCCLUDERS count={}",mesh.occluders.len());
        }
        self.mesh_generation = self
            .mesh_generation
            .checked_add(1)
            .ok_or("mesh generation exhausted")?;
        mesh.generation = self.mesh_generation;
        Ok(mesh)
    }
    pub(super) fn last_shadow_cache_hit(&self) -> bool {
        self.last_cache_hit
    }
    pub(super) fn render(
        &mut self,
        mesh: &GpuMesh<'a>,
        candidates: &[Candidate],
        shadow_candidates: &[Candidate],
        view: View,
    ) -> LabResult<Vec<u8>> {
        self.render_options(mesh, candidates, shadow_candidates, view, true)
    }
    pub(super) fn render_options(
        &mut self,
        mesh: &GpuMesh<'a>,
        candidates: &[Candidate],
        shadow_candidates: &[Candidate],
        view: View,
        include_sky: bool,
    ) -> LabResult<Vec<u8>> {
        self.render_inner(
            mesh,
            candidates,
            shadow_candidates,
            view,
            include_sky,
            None,
            None,
            None,
            None,
        )
    }
    pub(super) fn render_surface_frame(
        &mut self,
        mesh: &GpuMesh<'a>,
        candidates: &[Candidate],
        shadow_candidates: &[Candidate],
        plan: &FramePlan,
        reflection: bool,
        surfaces: bool,
    ) -> LabResult<Vec<u8>> {
        self.render_inner(
            mesh,
            candidates,
            shadow_candidates,
            plan.view,
            true,
            Some((plan, reflection, surfaces)),
            None,
            None,
            None,
        )
    }
    pub(super) fn render_actor_frame(
        &mut self,
        mesh: &GpuMesh<'a>,
        candidates: &[Candidate],
        shadow_candidates: &[Candidate],
        plan: &FramePlan,
        passes: &ActorPasses,
        dynamic: bool,
    ) -> LabResult<Vec<u8>> {
        self.render_inner(
            mesh,
            candidates,
            shadow_candidates,
            plan.view,
            true,
            Some((plan, true, true)),
            Some((passes, dynamic)),
            None,
            None,
        )
    }
    pub(super) fn display(&self) -> LabResult<DisplayGpu<'a>> {
        DisplayGpu::new(self.ctx)
    }
    pub(super) fn present_actor_frame(
        &mut self,
        mesh: &GpuMesh<'a>,
        candidates: &[Candidate],
        shadows: &[Candidate],
        plan: &FramePlan,
        passes: &ActorPasses,
        presenter: &mut Presenter<'a>,
        display: &mut DisplayGpu<'a>,
        extent: vk::Extent2D,
    ) -> LabResult<FrameOutcome> {
        self.present_actor_frame_mixed(
            mesh, candidates, shadows, plan, passes, presenter, display, extent, None,
        )
    }
    pub(super) fn present_actor_frame_mixed(
        &mut self,
        mesh: &GpuMesh<'a>,
        candidates: &[Candidate],
        shadows: &[Candidate],
        plan: &FramePlan,
        passes: &ActorPasses,
        presenter: &mut Presenter<'a>,
        display: &mut DisplayGpu<'a>,
        extent: vk::Extent2D,
        mixed: Option<&MixedInput<'_, 'a>>,
    ) -> LabResult<FrameOutcome> {
        let mut outcome = None;
        self.render_inner(
            mesh,
            candidates,
            shadows,
            plan.view,
            true,
            Some((plan, true, true)),
            Some((passes, true)),
            Some(LivePresent {
                presenter,
                display,
                extent,
                outcome: &mut outcome,
            }),
            mixed,
        )?;
        outcome.ok_or("missing live present outcome".into())
    }
    #[cfg(target_os = "linux")]
    pub(super) fn render_actor_frame_mixed(
        &mut self,
        mesh: &GpuMesh<'a>,
        candidates: &[Candidate],
        shadows: &[Candidate],
        plan: &FramePlan,
        passes: &ActorPasses,
        mixed: Option<&MixedInput<'_, 'a>>,
    ) -> LabResult<Vec<u8>> {
        self.render_inner(
            mesh,
            candidates,
            shadows,
            plan.view,
            true,
            Some((plan, true, true)),
            Some((passes, true)),
            None,
            mixed,
        )
    }
    fn render_inner(
        &mut self,
        mesh: &GpuMesh<'a>,
        candidates: &[Candidate],
        shadow_candidates: &[Candidate],
        view: View,
        include_sky: bool,
        extra: Option<(&FramePlan, bool, bool)>,
        actor_frame: Option<(&ActorPasses, bool)>,
        present: Option<LivePresent<'_, 'a>>,
        mixed: Option<&MixedInput<'_, 'a>>,
    ) -> LabResult<Vec<u8>> {
        let readback = present.is_none();
        let (read_w, read_h) = self
            .final_gpu
            .as_ref()
            .map_or((self.target.w, self.target.h), |f| (f.output.w, f.output.h));
        let _ = &self.bank; // Keep textures alive until pipelines/descriptors are retired.

        let d = &self.ctx.device;
        let target = &self.target;
        let family_index=match view.family {Family::Summer=>0,Family::Winter=>1,Family::City=>2,_=>unreachable!()};
        let pipeline=&self.pipelines[family_index];
        let solid=&self.solid_pipelines[family_index];
        let specials=&self.material_pipelines[family_index];
        let source_commands=candidates.len();
        #[cfg(feature="software-hiz")]
        let (mut hiz,filtered)={
            use crate::engine2::hiz;
            let mut h=if hiz::active()&&!mesh.occluders.is_empty(){hiz::Pyramid::build(&mesh.occluders,candidates,view.vp,view.eye)}else{hiz::Pyramid::empty()};
            let mut filtered=Vec::new();
            if h.stats.cells>=24{
                let start=std::time::Instant::now();
                let planes=PlaneSet::from_matrix(view.vp,ClipDepth::GlMinusOneToOne);
                filtered.extend(candidates.iter().copied().filter(|c|{
                    if c.first_instance!=0||!planes.visible(c){return true;}
                    let broad=crate::visibility::Bounds{lo:Vec3::from_array(c.min[..3].try_into().unwrap()),hi:Vec3::from_array(c.max[..3].try_into().unwrap())};
                    h.stats.tested+=1;
                    if !hiz::query(broad,view.vp).is_some_and(|q|h.occluded(q)){return true;}
                    if let Some(b)=mesh.meshlet_index.static_range_bounds(c.first_index,c.index_count){
                        if let Some(q)=hiz::query(b,view.vp){
                            if h.occluded(q){h.stats.rejected+=1;h.stats.triangles+=u64::from(c.index_count/3);return false;}
                        }
                    }true
                }));
                h.stats.prep_us+=start.elapsed().as_micros() as u64;
            }
            (h,filtered)
        };
        #[cfg(feature="software-hiz")]
        let candidates=if hiz.stats.cells>=24{filtered.as_slice()}else{candidates};
        #[cfg(feature="software-meshlets")]
        let (mut meshlet_stats,draw_start)=(crate::engine2::meshlets::Stats::default(),std::time::Instant::now());
        let candidates=material_draws(mesh,candidates,view.vp,specials,#[cfg(feature="software-meshlets")] &mut meshlet_stats);
        #[cfg(feature="software-hiz")]
        let candidates={
            let mut v=candidates;
            if hiz.stats.cells>=24{
                let start=std::time::Instant::now();
                v.retain_mut(|(_,d)|match crate::engine2::meshlets::trim_hiz(&mesh.meshlet_index,view.vp,*d,&mut hiz){
                    Some(x)=>{*d=x;true},None=>false
                });
                hiz.stats.prep_us+=start.elapsed().as_micros() as u64;
            }
            v
        };
        #[cfg(feature="software-hiz")]
        let indirect=self.hiz_gpu.as_ref().and_then(|gpu|gpu.prepare(mesh,&candidates,view.vp,&mut hiz).ok().flatten());
        self.draw_summary=DrawSummary{source_commands,
            #[cfg(feature="software-hiz")] hiz:hiz.stats,emitted_commands:candidates.len(),
            triangles:candidates.iter().map(|(_,r)|u64::from(r.index_count)/3).sum(),
            solid_triangles:candidates.iter().filter(|(id,_)|*id!=0).map(|(_,r)|u64::from(r.index_count)/3).sum(),
            specialized_triangles:candidates.iter().filter(|(id,_)|*id!=0&&*id!=255).map(|(_,r)|u64::from(r.index_count)/3).sum(),
            #[cfg(feature="software-meshlets")] meshlets:meshlet_stats,
            #[cfg(feature="software-meshlets")] meshlet_bytes:mesh.meshlet_index.bytes(),
            #[cfg(feature="software-meshlets")] meshlet_count:mesh.meshlet_index.count(),
            #[cfg(feature="software-meshlets")] material_draw_us:draw_start.elapsed().as_micros() as u64,
        };

        if view.family==Family::Summer&&!self.quarry_detail.vertices.is_empty(){
            self.draw_summary.triangles+=(self.quarry_detail.vertices.len()/3)as u64;
            self.draw_summary.emitted_commands+=1;
        }
        let shade = if actor_frame.is_some_and(|(_, dynamic)| dynamic) {
            self.actors
                .as_ref()
                .ok_or("actor renderer not initialized")?
                .shadow_desc()
        } else {
            self.bank.desc("shade")
        };
        pipeline.image(view.family, "shade", shade);
        solid.image(view.family,"shade",shade);
        for p in specials.values(){p.image(view.family,"shade",shade);}
        if let Some(p)=&self.terrain_depth {p.image(Family::Summer,"shade",shade);}
        if let Some(decals) = &self.decals {
            decals.pipelines[0].image(Family::DecalSummer, "shade", shade);
            decals.pipelines[1].image(Family::DecalWinter, "shade", shade);
        }
        if let Some(fx) = &self.particles {
            fx.pipeline.image(Family::Particles, "shade", shade);
        }
        if let Some(grass) = &self.grass {
            grass.pipeline.image(Family::Grass, "shade", shade);
            grass.blades.image(Family::Grass,"shade",shade);
        }
        if let Some((passes, dynamic)) = actor_frame {
            let plan = extra.ok_or("actor frame needs surface plan")?.0;
            let surface = self
                .surface
                .as_ref()
                .ok_or("surface renderer not initialized")?;
            self.actors
                .as_mut()
                .ok_or("actor renderer not initialized")?
                .prepare(passes, dynamic, &self.bank, plan, surface)?;
        }
        let lighting = extra.map_or_else(|| view.lighting(), |(p, _, _)| p.light);
        let params = extra.map_or_else(
            || view.params(lighting),
            |(p, r, _)| p.material_params(None, r),
        );
        self.uniform.write_bytes(&params.bytes)?;
        if let Some((plan, reflection, surfaces)) = extra {
            let ext = self
                .surface
                .as_mut()
                .ok_or("surface renderer not initialized")?;
            ext.prepare(
                self.ctx, mesh, plan, reflection, surfaces, &self.bank, mixed,
            )?;
            ext.set_shade(shade);
            let road = if reflection && plan.job(ReflectionKind::Road).is_some() {
                ext.desc(ReflectionKind::Road)
            } else {
                self.bank.desc("mirror")
            };
            pipeline.image(view.family, "mirror", road);
            solid.image(view.family,"mirror",road);
            for p in specials.values(){p.image(view.family,"mirror",road);}
        } else {
            pipeline.image(view.family, "mirror", self.bank.desc("mirror"));
            solid.image(view.family,"mirror",self.bank.desc("mirror"));
            for p in specials.values(){p.image(view.family,"mirror",self.bank.desc("mirror"));}
        }

        if let Some(gpu) = self.mixed.as_mut() {
            if let Some(layer) = mixed {
                let mirror = if let Some((plan, true, _)) = extra {
                    if plan.job(ReflectionKind::Road).is_some() {
                        self.surface.as_ref().unwrap().desc(ReflectionKind::Road)
                    } else {
                        self.bank.desc("mirror")
                    }
                } else {
                    self.bank.desc("mirror")
                };
                gpu.prepare(self.ctx, layer, None, true, shade, mirror)?;
            } else {
                gpu.clear();
            }
        }
        if let Some(glass) = self.city_glass.as_mut() {
            let mirror = if let Some((plan, true, _)) = extra {
                if plan.job(ReflectionKind::Road).is_some() {
                    self.surface.as_ref().unwrap().desc(ReflectionKind::Road)
                } else {
                    self.bank.desc("mirror")
                }
            } else {
                self.bank.desc("mirror")
            };
            let ranges = if view.family == Family::City {
                self.city_glass_ranges.as_slice()
            } else {
                &[]
            };
            glass.prepare(self.ctx, mesh, ranges, view.vp, shade, mirror)?;
        }
        self.depth_uniform
            .write_bytes(&lighting.depth_params().bytes)?;
        self.sky_uniform.write_bytes(
            &extra
                .map_or_else(|| lighting.sky_params(view), |(p, _, _)| p.sky_params(view))
                .bytes,
        )?;
        let key = ShadowKey {
            generation: mesh.generation,
            light: lighting.light.to_cols_array(),
            candidates: shadow_candidates.to_vec(),
            mixed: mixed.map(|l| (l.mesh.generation, l.shadows.to_vec())),
        };
        let cached = self.shadow_key.as_ref() == Some(&key);
        self.last_cache_hit = false;
        if !cached {
            self.shadow_key = None;
        }
        let shadow_commands = if cached { vec![] } else {
            compact_meshlet_commands(mesh, shadow_candidates, lighting.light)
        };
        let timer = if present.is_some() {
            self.timer.as_ref()
        } else {
            None
        };
        let record_main = |cmd: vk::CommandBuffer| -> LabResult<()> {
            unsafe {
                if let Some(t) = timer {
                    t.begin(cmd);
                }
                let uniform_barrier = [vk::MemoryBarrier::default()
                    .src_access_mask(vk::AccessFlags::HOST_WRITE)
                    .dst_access_mask(
                        vk::AccessFlags::UNIFORM_READ | vk::AccessFlags::VERTEX_ATTRIBUTE_READ | vk::AccessFlags::INDEX_READ,
                    )];
                d.cmd_pipeline_barrier(
                    cmd,
                    vk::PipelineStageFlags::HOST,
                    vk::PipelineStageFlags::VERTEX_SHADER
                        | vk::PipelineStageFlags::FRAGMENT_SHADER
                        | vk::PipelineStageFlags::VERTEX_INPUT,
                    vk::DependencyFlags::empty(),
                    &uniform_barrier,
                    &[],
                    &[],
                );
                // Never reuse the camera's visibility list for shadows. Two
                // independent indirect buffers, evaluated against light and camera.
                if !cached {
                    let shadow_clear = [vk::ClearValue {
                        depth_stencil: vk::ClearDepthStencilValue {
                            depth: 1.,
                            stencil: 0,
                        },
                    }];
                    d.cmd_begin_render_pass(
                        cmd,
                        &vk::RenderPassBeginInfo::default()
                            .render_pass(self.shadow.pass)
                            .framebuffer(self.shadow.fb)
                            .render_area(vk::Rect2D {
                                offset: vk::Offset2D { x: 0, y: 0 },
                                extent: vk::Extent2D {
                                    width: self.bank.images["shade"].w,
                                    height: self.bank.images["shade"].h,
                                },
                            })
                            .clear_values(&shadow_clear),
                        vk::SubpassContents::INLINE,
                    );
                    pass_extent(d,cmd,self.bank.images["shade"].w,self.bank.images["shade"].h);
                    if !shadow_commands.is_empty() {
                        self.shadow_pipeline.bind(cmd);
                        draw_compact(d, cmd, mesh, &shadow_commands);
                    }
                    if let (Some(gpu), Some(layer)) = (&self.mixed, mixed) {
                        gpu.draw_shadow(self.ctx, cmd, layer.mesh, &self.shadow_pipeline);
                    }
                    d.cmd_end_render_pass(cmd);
                }
                if let Some(t) = timer {
                    t.mark(cmd, 1);
                }
                if actor_frame.is_some_and(|(_, dynamic)| dynamic) {
                    self.actors.as_ref().unwrap().record_shadow(
                        cmd,
                        &self.bank.images["shade"],
                        self.grass.as_ref(),
                        self.doors.as_ref(),
                    )?;
                }
                if let Some(t) = timer {
                    t.mark(cmd, 2);
                }
                if let Some((plan, reflection, surfaces)) = extra {
                    self.surface.as_ref().unwrap().record_prepasses(
                        self.ctx,
                        cmd,
                        mesh,
                        plan,
                        reflection,
                        surfaces,
                        if actor_frame.is_some() {
                            self.actors.as_ref()
                        } else {
                            None
                        },
                        self.doors.as_ref(),
                        mixed,
                    )?;
                }
                if let Some(t) = timer {
                    t.mark(cmd, 3);
                }
                #[cfg(feature="software-hiz")]
                if let (Some(gpu),Some(_))=(&self.hiz_gpu,&indirect){gpu.record(cmd,candidates.len());}
                let clears = [
                    vk::ClearValue {
                        color: vk::ClearColorValue {
                            float32: [0.12, 0.18, 0.24, 1.],
                        },
                    },
                    vk::ClearValue {
                        depth_stencil: vk::ClearDepthStencilValue {
                            depth: 1.,
                            stencil: 0,
                        },
                    },
                ];
                d.cmd_begin_render_pass(
                    cmd,
                    &vk::RenderPassBeginInfo::default()
                        .render_pass(target.pass)
                        .framebuffer(target.fb)
                        .render_area(vk::Rect2D {
                            offset: vk::Offset2D { x: 0, y: 0 },
                            extent: vk::Extent2D {
                                width: self.target.w,
                                height: self.target.h,
                            },
                        })
                        .clear_values(&clears),
                    vk::SubpassContents::INLINE,
                );
                pass_extent(d,cmd,target.w,target.h);
                if let (Some(gpu), Some(layer)) = (&self.mixed, mixed) {
                    if layer.plan.view.family == Family::Summer {
                        gpu.draw(self.ctx, cmd, layer.mesh);
                    }
                }
                // Depth-only fill from EXACT same world vertices and already
                // proven opaque intervals, before their expensive color shader.
                // Preserve original order and all original main draws. This
                // pass is restricted to Taiga; foliage cutouts are not admitted.
                if view.family==Family::Summer && view.eye.x>1055. && view.eye.x<1850.
                    && crate::taiga::radius(view.eye.xz())<1.04 {
                    if let Some(depth)=&self.terrain_depth {
                        let draws=opaque_depth_draws(&candidates);
                        depth.bind(cmd);
                        draw_compact(d,cmd,mesh,&draws);
                    }
                }
                d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, pipeline.pipeline);
                d.cmd_bind_descriptor_sets(
                    cmd,
                    vk::PipelineBindPoint::GRAPHICS,
                    pipeline.layout,
                    0,
                    &[pipeline.set],
                    &[],
                );
                #[cfg(feature="software-hiz")]
                if let (Some(gpu),Some(runs))=(&self.hiz_gpu,&indirect){
                    gpu.draw(cmd,mesh,runs,pipeline,solid,specials);
                }else{draw_material(d,cmd,mesh,&candidates,pipeline,solid,specials);}
                #[cfg(not(feature="software-hiz"))]
                draw_material(d,cmd,mesh,&candidates,pipeline,solid,specials);
                if view.family==Family::Summer&&!self.quarry_detail.vertices.is_empty(){
                    if let Some(buffer)=&self.quarry_detail_buffer{
                        pipeline.bind(cmd);
                        d.cmd_bind_vertex_buffers(cmd,0,&[buffer.handle],&[0]);
                        d.cmd_draw(cmd,self.quarry_detail.vertices.len() as u32,1,0,0);
                    }
                }
                if let (Some(gpu), Some(layer)) = (&self.mixed, mixed) {
                    if layer.plan.view.family == Family::City {
                        gpu.draw(self.ctx, cmd, layer.mesh);
                    }
                }
                if view.family != Family::City {
                    // Secondary pipeline can change the bound descriptors;
                    // restore the primary material before source gate draws.
                    pipeline.bind(cmd);
                    if let Some(doors) = &self.doors {
                        doors.draw(self.ctx, cmd);
                    }
                }
                if actor_frame.is_some() {
                    self.actors.as_ref().unwrap().record_color(cmd, 0)?;
                }
                if let Some(grass) = &self.grass {
                    grass.record(cmd);
                }
                // Sky uses the original fullscreen triangle at far depth,
                // sharing the exact view and sun with the opaque material pass.
                if include_sky {
                    let sky = &self.sky_pipelines[usize::from(view.family == Family::Winter)];
                    d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, sky.pipeline);
                    d.cmd_bind_descriptor_sets(
                        cmd,
                        vk::PipelineBindPoint::GRAPHICS,
                        sky.layout,
                        0,
                        &[sky.set],
                        &[],
                    );
                    d.cmd_draw(cmd, 3, 1, 0, 0);
                }
                if let Some(glass) = &self.city_glass {
                    glass.draw(self.ctx, cmd, mesh);
                }
                if let (Some(gpu), Some(layer)) = (&self.mixed, mixed) {
                    gpu.draw_glass(self.ctx, cmd, layer.mesh);
                }

                if let Some((plan, reflection, surfaces)) = extra {
                    self.surface
                        .as_ref()
                        .unwrap()
                        .record_surfaces(self.ctx, cmd, plan, reflection, surfaces);
                }
                if let Some(decals) = &self.decals {
                    decals.record(cmd);
                }
                if let Some(fx) = &self.particles {
                    fx.record(cmd);
                }
                d.cmd_end_render_pass(cmd);
                if let Some(t) = timer {
                    t.mark(cmd, 4);
                }
                let result = if let Some(final_gpu) = &self.final_gpu {
                    final_gpu.record(cmd)?;
                    &final_gpu.output.color
                } else {
                    &target.color
                };
                if let Some(t) = timer {
                    t.mark(cmd, 5);
                }
                if !readback {
                    result.barrier(
                        cmd,
                        0,
                        1,
                        vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                        vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                        vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
                        vk::PipelineStageFlags::FRAGMENT_SHADER,
                        vk::AccessFlags::COLOR_ATTACHMENT_WRITE,
                        vk::AccessFlags::SHADER_READ,
                    );
                    return Ok(());
                }
                let regions = [vk::BufferImageCopy::default()
                    .image_subresource(result.levels(0))
                    .image_extent(vk::Extent3D {
                        width: read_w,
                        height: read_h,
                        depth: 1,
                    })];
                d.cmd_copy_image_to_buffer(
                    cmd,
                    result.image,
                    vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                    self.readback.handle,
                    &regions,
                );
                let b = [vk::MemoryBarrier::default()
                    .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                    .dst_access_mask(vk::AccessFlags::HOST_READ)];
                d.cmd_pipeline_barrier(
                    cmd,
                    vk::PipelineStageFlags::TRANSFER,
                    vk::PipelineStageFlags::HOST,
                    vk::DependencyFlags::empty(),
                    &b,
                    &[],
                    &[],
                );
            }
            Ok(())
        };

        if let Some(live) = present {
            let output = &self
                .final_gpu
                .as_ref()
                .ok_or("live presentation requires final composition")?
                .output;
            let mut did_record = false;
            let result = unsafe {
                live.presenter.record_frame(live.extent, |_, frame| {
                    record_main(frame.command)?;
                    live.display.record(self.ctx, &self.bank, output, frame)?;
                    if let Some(t) = timer {
                        t.mark(frame.command, 6);
                    }
                    did_record = true;
                    Ok(())
                })
            }?;
            if did_record {
                if let Some(t) = self.timer.as_mut() {
                    t.submitted(cached);
                }
                self.shadow_key = Some(key);
                self.last_cache_hit = cached;
            }
            *live.outcome = Some(result);
            return Ok(vec![]);
        }
        self.upload.0.run(record_main)?;
        self.shadow_key = Some(key);
        self.last_cache_hit = cached;
        let mut bytes = vec![0u8; read_w as usize * read_h as usize * 4];
        unsafe {
            let ptr = d
                .map_memory(
                    self.readback.memory,
                    0,
                    self.readback.size,
                    vk::MemoryMapFlags::empty(),
                )
                .map_err(err)?;
            std::ptr::copy_nonoverlapping(ptr.cast::<u8>(), bytes.as_mut_ptr(), bytes.len());
            d.unmap_memory(self.readback.memory)
        }
        Ok(bytes)
    }
}

/// Procedural grass vertex IDs are pure functions of card/leaf, side and
/// normalized segment level. Reuse the *same IDs* at duplicate corners and
/// adjoining segments; not one leaf or triangle is removed.
fn grass_indices()->[u16;228]{
    let mut out=[0;228];
    for card in 0..2{for (i,k) in [0,1,2,0,2,5].into_iter().enumerate(){out[card*6+i]=(card*6+k)as u16;}}
    for blade in 0..12{
        let base=12+blade*18;
        let canonical=[0,1,2,0,2,5,5,2,8,5,8,11,11,8,14,11,14,17];
        for(i,k)in canonical.into_iter().enumerate(){out[base+i]=(base+k)as u16;}
    }
    out
}
#[test]
fn indexed_grass_preserves_card_leaf_side_and_segment_level(){
    let corners=[(-1,0),(1,0),(1,1),(-1,0),(1,1),(-1,1)];
    let key=|id:usize|if id<12{(id/6,corners[id%6].0,corners[id%6].1,0)}
        else{((id-12)/18,corners[id%6].0,((id-12)%18/6)as i32+corners[id%6].1,1)};
    let indices=grass_indices();
    for(i,&id)in indices.iter().enumerate(){assert_eq!(key(i),key(id as usize));}
    assert_eq!(indices.into_iter().collect::<std::collections::BTreeSet<_>>().len(),104);
}
// Bounded reusable instance buffer. One upload of visible 20-byte seeds,
// at most two draws (near curved blade geometry and far alpha-tested tufts).
struct GrassGpu<'a> {
    pipeline: Pipeline<'a>,
    blades:Pipeline<'a>,
    indices:Buffer<'a>,
    depth: Pipeline<'a>,
    depth_uniform: Buffer<'a>,
    caster_buffer: Buffer<'a>,
    casters: u32,
    uniform: Buffer<'a>,
    instances: Buffer<'a>,
    near: u32,
    total: u32,
}
impl<'a> GrassGpu<'a> {
    fn new(
        ctx: &'a Context,
        bank: &Bank<'a>,
        target: &Target<'a>,
        pass: vk::RenderPass,
    ) -> LabResult<Self> {
        let uniform = Buffer::new(
            ctx,
            layout::GRASS_BYTES as u64,
            vk::BufferUsageFlags::UNIFORM_BUFFER,
        )?;
        let pipeline = Pipeline::new(
            ctx,
            Family::Grass,
            target.pass,
            target.w,
            target.h,
            bank,
            &uniform,
        )?;
        let blades=Pipeline::solid(ctx,Family::Grass,target.pass,target.w,target.h,bank,&uniform)?;
        let index_data=grass_indices();
        let indices=Buffer::new(ctx,(index_data.len()*2)as u64,vk::BufferUsageFlags::INDEX_BUFFER)?;
        indices.write_bytes(unsafe{std::slice::from_raw_parts(index_data.as_ptr().cast::<u8>(),index_data.len()*2)})?;
        let instances = Buffer::new(ctx, 4096 * 20, vk::BufferUsageFlags::VERTEX_BUFFER)?;
        let depth_uniform = Buffer::new(
            ctx,
            layout::GRASS_DEPTH_BYTES as u64,
            vk::BufferUsageFlags::UNIFORM_BUFFER,
        )?;
        let depth = Pipeline::new(
            ctx,
            Family::GrassDepth,
            pass,
            bank.images["shade"].w,
            bank.images["shade"].h,
            bank,
            &depth_uniform,
        )?;
        let caster_buffer = Buffer::new(ctx, 4096 * 20, vk::BufferUsageFlags::VERTEX_BUFFER)?;
        Ok(Self {
            pipeline,
            blades,
            indices,
            depth,
            depth_uniform,
            caster_buffer,
            casters: 0,
            uniform,
            instances,
            near: 0,
            total: 0,
        })
    }
    fn prepare(&mut self, ctx: &'a Context, frame: &GrassFrame) -> LabResult<()> {
        let n = frame.seeds.len();
        if n > 65536 || frame.near as usize > n {
            return Err("unexpected meadow capacity".into());
        }
        self.total = n as u32;
        self.near = frame.near;
        self.casters = frame.casters.len() as u32;
        if self.casters > 65536 {
            return Err("unexpected grass caster capacity".into());
        }
        if self.casters > 0 {
            let size = frame.casters.len() * size_of::<Vertex>();
            if size as u64 > self.caster_buffer.size {
                self.caster_buffer = Buffer::new(
                    ctx,
                    (frame.casters.len().next_power_of_two() * size_of::<Vertex>()) as u64,
                    vk::BufferUsageFlags::VERTEX_BUFFER,
                )?;
            }
            let bytes =
                unsafe { std::slice::from_raw_parts(frame.casters.as_ptr().cast::<u8>(), size) };
            self.caster_buffer.write_bytes(bytes)?;
            self.depth_uniform.write_bytes(&frame.depth.bytes)?;
        }
        if n == 0 {
            return Ok(());
        }
        let size = n * size_of::<Vertex>();
        if size as u64 > self.instances.size {
            self.instances = Buffer::new(
                ctx,
                (n.next_power_of_two() * size_of::<Vertex>()) as u64,
                vk::BufferUsageFlags::VERTEX_BUFFER,
            )?;
        }
        let bytes = unsafe { std::slice::from_raw_parts(frame.seeds.as_ptr().cast::<u8>(), size) };
        self.instances.write_bytes(bytes)?;
        self.uniform.write_bytes(&frame.params.bytes)
    }
    unsafe fn record_depth(&self, cmd: vk::CommandBuffer) {
        if self.casters == 0 {
            return;
        }
        let d = self.depth.d;
        self.depth.bind(cmd);
        d.cmd_bind_vertex_buffers(cmd, 0, &[self.caster_buffer.handle], &[0]);
        d.cmd_bind_index_buffer(cmd,self.indices.handle,0,vk::IndexType::UINT16);
        d.cmd_draw_indexed(cmd,216,self.casters,12,0,0);
    }
    unsafe fn record(&self, cmd: vk::CommandBuffer) {
        if self.total == 0 {
            return;
        }
        let d = self.pipeline.d;
        self.pipeline.bind(cmd);
        d.cmd_bind_vertex_buffers(cmd, 0, &[self.instances.handle], &[0]);
        // Fine alpha-tested understory fills the spaces between individual
        // 3D curved blades; instanced silhouette remains at all distances.
        d.cmd_bind_index_buffer(cmd,self.indices.handle,0,vk::IndexType::UINT16);
        d.cmd_draw_indexed(cmd,12,self.total,0,0,0);
        if self.near > 0 {
            self.blades.bind(cmd);
            d.cmd_draw_indexed(cmd,216,self.near,12,0,0);
        }
    }
}

// One depth-tested, sorted, premultiplied instanced pass. A fixed
// host-visible buffer is reused only after the previous diagnostic fence.
struct ParticleGpu<'a> {
    pipeline: Pipeline<'a>,
    uniform: Buffer<'a>,
    instances: Buffer<'a>,
    count: u32,
}
impl<'a> ParticleGpu<'a> {
    fn new(ctx: &'a Context, bank: &Bank<'a>, target: &Target<'a>) -> LabResult<Self> {
        let uniform = Buffer::new(
            ctx,
            layout::PARTICLES_BYTES as u64,
            vk::BufferUsageFlags::UNIFORM_BUFFER,
        )?;
        let pipeline = Pipeline::new(
            ctx,
            Family::Particles,
            target.pass,
            target.w,
            target.h,
            bank,
            &uniform,
        )?;
        let instances = Buffer::new(
            ctx,
            (1188 * size_of::<particles::ParticleInstance>()) as u64,
            vk::BufferUsageFlags::VERTEX_BUFFER,
        )?;
        Ok(Self {
            pipeline,
            uniform,
            instances,
            count: 0,
        })
    }
    fn prepare(&mut self, frame: &particles::ParticleFrame) -> LabResult<()> {
        self.count = frame.instances.len().try_into().map_err(err)?;
        if self.count == 0 {
            return Ok(());
        }
        let size = std::mem::size_of_val(frame.instances.as_slice());
        let bytes =
            unsafe { std::slice::from_raw_parts(frame.instances.as_ptr().cast::<u8>(), size) };
        self.instances.write_bytes(bytes)?;
        self.uniform.write_bytes(&frame.params.bytes)
    }
    unsafe fn record(&self, cmd: vk::CommandBuffer) {
        if self.count == 0 {
            return;
        }
        let d = self.pipeline.d;
        self.pipeline.bind(cmd);
        d.cmd_bind_vertex_buffers(cmd, 0, &[self.instances.handle], &[0]);
        d.cmd_draw(cmd, 6, self.count, 0, 0);
    }
}

struct DecalGpu<'a> {
    pipelines: [Pipeline<'a>; 2],
    uniform: Buffer<'a>,
    vertices: Buffer<'a>,
    count: u32,
    winter: bool,
}
impl<'a> DecalGpu<'a> {
    fn new(ctx: &'a Context, bank: &Bank<'a>, target: &Target<'a>) -> LabResult<Self> {
        let uniform = Buffer::new(
            ctx,
            layout::WORLD_BYTES as u64,
            vk::BufferUsageFlags::UNIFORM_BUFFER,
        )?;
        let pipelines = [Family::DecalSummer, Family::DecalWinter]
            .map(|f| Pipeline::new(ctx, f, target.pass, target.w, target.h, bank, &uniform));
        let [a, b] = pipelines;
        let vertices = Buffer::new(
            ctx,
            (620 * 6 * size_of::<Vertex>()) as u64,
            vk::BufferUsageFlags::VERTEX_BUFFER,
        )?;
        Ok(Self {
            pipelines: [a?, b?],
            uniform,
            vertices,
            count: 0,
            winter: false,
        })
    }
    fn prepare(&mut self, frame: &DecalFrame) -> LabResult<()> {
        self.count = frame.vertices.len() as u32;
        self.winter = frame.params.family == Family::DecalWinter;
        if self.count == 0 {
            return Ok(());
        }
        let size = std::mem::size_of_val(frame.vertices.as_slice());
        let bytes =
            unsafe { std::slice::from_raw_parts(frame.vertices.as_ptr().cast::<u8>(), size) };
        self.vertices.write_bytes(bytes)?;
        self.uniform.write_bytes(&frame.params.bytes)
    }
    unsafe fn record(&self, cmd: vk::CommandBuffer) {
        if self.count == 0 {
            return;
        }
        let pipeline = &self.pipelines[self.winter as usize];
        pipeline.bind(cmd);
        pipeline
            .d
            .cmd_bind_vertex_buffers(cmd, 0, &[self.vertices.handle], &[0]);
        pipeline.d.cmd_draw(cmd, self.count, 1, 0, 0);
    }
}

#[cfg(all(feature="software-hiz",target_os="linux"))]
pub(super) fn verify_hiz_indirect(ctx:&Context)->LabResult<()>{hiz_gpu::verify(ctx)}
