//! Optional real compute-to-indirect pipeline. Same draw order/material groups,
//! no new queue submissions, no readback in the gameplay path.
use super::*;
use crate::engine2::hiz::{self,Pyramid,DEPTH_WORDS};
use crate::engine2::vulkan::PipelineObjects;
const CAP:usize=2048;
const INPUT_WORDS:usize=DEPTH_WORDS+CAP*10;
pub(super) struct Gpu<'a>{
    ctx:&'a Context,objects:PipelineObjects<'a>,input:Buffer<'a>,output:Buffer<'a>,set:vk::DescriptorSet
}
pub(super) type Run=(u8,usize,usize);
impl<'a> Gpu<'a>{
    pub(super) fn new(ctx:&'a Context)->LabResult<Self>{
        if !ctx.caps.multi_draw_indirect||ctx.caps.max_indirect_count<2||ctx.caps.max_storage_bytes<(INPUT_WORDS*4)as u32||ctx.caps.max_workgroups<(CAP as u32).div_ceil(64){return Err("Hi-Z uses exact CPU fallback on this GPU".into());}
        #[cfg(not(target_os="android"))]
        if std::env::var_os("VEYRA_HIZ_CPU").is_some(){return Err("CPU Hi-Z selected".into());}
        let input=Buffer::new(ctx,(INPUT_WORDS*4)as u64,vk::BufferUsageFlags::STORAGE_BUFFER)?;
        let output=Buffer::new(ctx,(CAP*20)as u64,vk::BufferUsageFlags::STORAGE_BUFFER|vk::BufferUsageFlags::INDIRECT_BUFFER)?;
        let d=&ctx.device;let mut o=PipelineObjects::new(d);
        unsafe{
            let bindings=[0,1].map(|b|vk::DescriptorSetLayoutBinding::default().binding(b).descriptor_type(vk::DescriptorType::STORAGE_BUFFER).descriptor_count(1).stage_flags(vk::ShaderStageFlags::COMPUTE));
            o.layout=d.create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings),None).map_err(err)?;
            let layouts=[o.layout];let ranges=[vk::PushConstantRange::default().stage_flags(vk::ShaderStageFlags::COMPUTE).size(4)];
            o.pipeline_layout=d.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default().set_layouts(&layouts).push_constant_ranges(&ranges),None).map_err(err)?;
            let code=ash::util::read_spv(&mut std::io::Cursor::new(include_bytes!("../../../hiz.spv"))).map_err(err)?;
            o.module=d.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&code),None).map_err(err)?;
            let stage=vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::COMPUTE).module(o.module).name(c"main");
            o.pipeline=match d.create_compute_pipelines(ctx.pipeline_cache,&[vk::ComputePipelineCreateInfo::default().stage(stage).layout(o.pipeline_layout)],None){
                Ok(p)=>p[0],Err((partial,e))=>{for p in partial{d.destroy_pipeline(p,None);}return Err(err(e));}
            };
            let sizes=[vk::DescriptorPoolSize::default().ty(vk::DescriptorType::STORAGE_BUFFER).descriptor_count(2)];
            o.pool=d.create_descriptor_pool(&vk::DescriptorPoolCreateInfo::default().max_sets(1).pool_sizes(&sizes),None).map_err(err)?;
            let set=d.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo::default().descriptor_pool(o.pool).set_layouts(&layouts)).map_err(err)?[0];
            let a=[vk::DescriptorBufferInfo::default().buffer(input.handle).range(input.size)];let b=[vk::DescriptorBufferInfo::default().buffer(output.handle).range(output.size)];
            d.update_descriptor_sets(&[vk::WriteDescriptorSet::default().dst_set(set).dst_binding(0).descriptor_type(vk::DescriptorType::STORAGE_BUFFER).buffer_info(&a),vk::WriteDescriptorSet::default().dst_set(set).dst_binding(1).descriptor_type(vk::DescriptorType::STORAGE_BUFFER).buffer_info(&b)],&[]);
            eprintln!("HIZ_GPU enabled device={} capacity={} max_indirect_count={}",ctx.caps.name,CAP,ctx.caps.max_indirect_count);
            Ok(Self{ctx,objects:o,input,output,set})
        }
    }
    pub(super) fn prepare(&self,mesh:&GpuMesh<'_>,draws:&[(u8,DrawCommand)],vp:Mat4,h:&mut Pyramid)->LabResult<Option<Vec<Run>>>{
        if draws.len()<32||draws.len()>CAP||(!self.ctx.caps.indirect_first_instance&&draws.iter().any(|(_,d)|d.first_instance!=0)){return Ok(None);}
        let mut runs:Vec<Run>=vec![];
        let limit=self.ctx.caps.max_indirect_count as usize;
        for (i,&(s,_)) in draws.iter().enumerate(){
            if let Some(last)=runs.last_mut().filter(|r|r.0==s&&r.2<limit){last.2+=1;}
            else{runs.push((s,i,1));}
        }
        // Compute and buffer traffic must remove enough API calls to be worth
        // trying on mobile. A compatible direct path always remains available.
        if draws.len().saturating_sub(runs.len())<24||runs.len()*4>draws.len()*3{return Ok(None);}
        let start=std::time::Instant::now();
        let mut data=Vec::<u32>::with_capacity(DEPTH_WORDS+draws.len()*10);
        data.extend(h.depth.iter().map(|v|v.to_bits()));
        for &(_,d) in draws{
            data.extend([d.index_count,d.instance_count,d.first_index,d.vertex_offset as u32,d.first_instance]);
            let q=if h.stats.cells>=24&&d.first_instance==0&&d.instance_count==1{
                mesh.meshlet_index.static_range_bounds(d.first_index,d.index_count).and_then(|b|hiz::query(b,vp))
            }else{None};
            if let Some(q)=q{
                data.extend(q.rect);data.push(q.near.to_bits());
            }else{data.extend([64,64,64,64,0]);}
        }
        self.input.write_bytes(u32_bytes(&data))?;
        h.stats.indirect_calls=runs.len();h.stats.prep_us+=start.elapsed().as_micros() as u64;
        Ok(Some(runs))
    }
    pub(super) unsafe fn record(&self,cmd:vk::CommandBuffer,n:usize){
        let d=&self.ctx.device;let input=[vk::BufferMemoryBarrier::default().src_access_mask(vk::AccessFlags::HOST_WRITE).dst_access_mask(vk::AccessFlags::SHADER_READ).src_queue_family_index(vk::QUEUE_FAMILY_IGNORED).dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED).buffer(self.input.handle).size(vk::WHOLE_SIZE)];
        d.cmd_pipeline_barrier(cmd,vk::PipelineStageFlags::HOST,vk::PipelineStageFlags::COMPUTE_SHADER,vk::DependencyFlags::empty(),&[],&input,&[]);
        d.cmd_bind_pipeline(cmd,vk::PipelineBindPoint::COMPUTE,self.objects.pipeline);
        d.cmd_bind_descriptor_sets(cmd,vk::PipelineBindPoint::COMPUTE,self.objects.pipeline_layout,0,&[self.set],&[]);
        d.cmd_push_constants(cmd,self.objects.pipeline_layout,vk::ShaderStageFlags::COMPUTE,0,&(n as u32).to_ne_bytes());
        d.cmd_dispatch(cmd,(n as u32).div_ceil(64),1,1);
        let output=[vk::BufferMemoryBarrier::default().src_access_mask(vk::AccessFlags::SHADER_WRITE).dst_access_mask(vk::AccessFlags::INDIRECT_COMMAND_READ).src_queue_family_index(vk::QUEUE_FAMILY_IGNORED).dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED).buffer(self.output.handle).size(vk::WHOLE_SIZE)];
        d.cmd_pipeline_barrier(cmd,vk::PipelineStageFlags::COMPUTE_SHADER,vk::PipelineStageFlags::DRAW_INDIRECT,vk::DependencyFlags::empty(),&[],&output,&[]);
    }
    pub(super) unsafe fn draw(&self,cmd:vk::CommandBuffer,mesh:&GpuMesh<'_>,runs:&[Run],normal:&Pipeline<'_>,solid:&Pipeline<'_>,specials:&BTreeMap<u8,Pipeline<'_>>){
        let d=&self.ctx.device;
        d.cmd_bind_vertex_buffers(cmd,0,&[mesh.vertex.handle],&[0]);
        d.cmd_bind_index_buffer(cmd,mesh.index.handle,0,mesh.index_type());
        let mut last=None;
        for &(s,start,count) in runs{
            if last!=Some(s){match s{0=>normal.bind(cmd),255=>solid.bind(cmd),id=>specials[&id].bind(cmd)};last=Some(s);}
            d.cmd_draw_indexed_indirect(cmd,self.output.handle,(start*20)as u64,count as u32,20);
        }
    }
}


#[cfg(target_os="linux")]
pub(super) fn verify(ctx:&Context)->LabResult<()>{
    let g=Gpu::new(ctx)?;
    let mut h=Pyramid::empty();h.depth[..64*64].fill(10.);
    h.depth[19*64+19]=f32::INFINITY;h.reduce();
    let queries=[
        hiz::Query{rect:[32,32,39,39],near:20.},
        hiz::Query{rect:[16,16,23,23],near:20.},
        hiz::Query{rect:[32,32,39,39],near:10.},
        hiz::Query{rect:[64,0,64,0],near:20.},
        hiz::Query{rect:[0,0,63,63],near:20.},
        hiz::Query{rect:[32,32,32,32],near:5.},
        hiz::Query{rect:[0,0,0,0],near:f32::NAN},
    ];
    let mut data=h.depth.iter().map(|v|v.to_bits()).collect::<Vec<_>>();
    let expected=queries.iter().enumerate().map(|(i,q)|{
        let d=DrawCommand{index_count:if h.occluded(*q){0}else{9},instance_count:1,first_index:3*i as u32,vertex_offset:i as i32-2,first_instance:0};
        data.extend([9,1,d.first_index,d.vertex_offset as u32,0]);data.extend(q.rect);data.push(q.near.to_bits());
        d
    }).collect::<Vec<_>>();
    g.input.write_bytes(u32_bytes(&data))?;
    let mut immediate=Immediate::new(ctx)?;
    immediate.run(|cmd|{unsafe{
        g.record(cmd,queries.len());
        let b=[vk::BufferMemoryBarrier::default().src_access_mask(vk::AccessFlags::SHADER_WRITE).dst_access_mask(vk::AccessFlags::HOST_READ).src_queue_family_index(vk::QUEUE_FAMILY_IGNORED).dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED).buffer(g.output.handle).size(vk::WHOLE_SIZE)];
        ctx.device.cmd_pipeline_barrier(cmd,vk::PipelineStageFlags::COMPUTE_SHADER,vk::PipelineStageFlags::HOST,vk::DependencyFlags::empty(),&[],&b,&[]);
    }Ok(())})?;
    let got=g.output.read_commands(queries.len())?;
    if got!=expected{return Err(format!("GPU Hi-Z command mismatch: {got:?} != {expected:?}"));}
    println!("PASS Hi-Z GPU commands match CPU: {} cases, covered cells, holes, conservative depth, invalid rectangle and NaN",got.len());
    Ok(())
}
