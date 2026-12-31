use crate::{
    gl::*,
    mesh::{Mesh, Rng, WATER},
    road::*,
};
use glam::{vec2, vec3};
use std::f32::consts::TAU;

// The animated surface has its own grid, independent of the road and shadow map.
fn surface() -> (Mesh,Mesh) {
    let mut mesh = Mesh::default();
    // Keep the old water tessellation byte-for-byte. The new sea is a
    // separate patch, not a cross-product of winter rows through old islands.
    let xs: Vec<_> = [-1900., -480.]
        .into_iter().chain((-20..10).map(|i| i as f32 * 18.))
        .chain((30..=62).map(|i| i as f32 * 6.))
        .chain((66..=150).map(|i| i as f32 * 6.))
        .chain((151..=327).map(|i| i as f32 * 6.))
        .chain([2020., 2800.]).collect();
    let zs: Vec<_> = [-1900., -480., -432.]
        .into_iter().chain((-68..=68).map(|i| i as f32 * 6.))
        .chain((69..=115).map(|i| i as f32 * 6.))
        .chain([720., 1900.]).collect();
    for zz in zs.windows(2) {
        for xx in xs.windows(2) {
            if xx[1] <= 180. && xx[0] >= -360. && zz[0] >= -318. && zz[1] <= 318. { continue; }
            let v = |i, j| vec3(xx[i], 0., zz[j]);
            mesh.quad(v(0,0),v(0,1),v(1,1),v(1,0),WATER);
        }
    }
    // Water around the breakwaters. Omit cells fully covered by the city.
    for x in (-2200..2800).step_by(20){
        for z in (-4800..-1900).step_by(20){
            if x>= -900&&x<=1080&&z>= -3200{continue;}
            let a=vec3(x as f32,0.,z as f32);
            let b=a+vec3(0.,0.,20.);
            mesh.quad(a,b,b+vec3(20.,0.,0.),a+vec3(20.,0.,0.),WATER);
        }
    }
    let legacy=std::mem::take(&mut mesh);
    let mut zz=zs.clone();
    // 12m cells only alongside the remote snowy coast. Match old seam at
    // 2800m by fanning from its exact edge vertices to the new interior row.
    zz.extend((61..=133).map(|i|i as f32*12.));
    zz.sort_by(|a,b|a.total_cmp(b));zz.dedup();
    for span in zs.windows(2){
        let left=vec3(2800.,0.,span[0]);let right=vec3(2800.,0.,span[1]);
        let a=vec3(2820.,0.,span[0]);let b=vec3(2820.,0.,span[1]);
        let mut prev=a;
        for &z in zz.iter().filter(|&&z|z>span[0]&&z<span[1]){
            let next=vec3(2820.,0.,z);mesh.tri(left,next,prev,WATER);prev=next;
        }
        mesh.tri(left,b,prev,WATER);
        mesh.tri(left,right,b,WATER);
    }
    zz.extend([2300.,3000.]);
    let xx:Vec<_>=[2820.].into_iter().chain((236..=340).map(|i|i as f32*12.)).chain([4300.,5000.,5700.]).collect();
    for rows in zz.windows(2){for cols in xx.windows(2){
        // The central part of Nordvik is solid land, even the ice arena
        // is above the sea. Never draw hidden ocean under that sector.
        if cols[1]-cols[0]<=12.1&&rows[1]-rows[0]<=12.1
            &&[vec2(cols[0],rows[0]),vec2(cols[0],rows[1]),vec2(cols[1],rows[0]),vec2(cols[1],rows[1])]
            .iter().all(|p|crate::winter::radius(*p)<0.74){continue;}
        let v=|i,j|vec3(cols[i],0.,rows[j]);
        mesh.quad(v(0,0),v(0,1),v(1,1),v(1,0),WATER);
    }}
    // Beyond the original southern horizon use inexpensive offshore cells.
    for span in xs.windows(2){
       mesh.quad(vec3(span[0],0.,1900.),vec3(span[0],0.,3000.),
         vec3(span[1],0.,3000.),vec3(span[1],0.,1900.),WATER);
    }
    mesh.quad(vec3(2800.,0.,1900.),vec3(2800.,0.,3000.),vec3(2820.,0.,3000.),vec3(2820.,0.,1900.),WATER);
    (legacy,mesh)
}
// Sum integer wave vectors for a seamless periodic wind field. Store two
// slope components plus crest height, then let mip filtering damp distant ripples.
fn spectrum() -> Vec<u8> {
    let mut rng = Rng(8193);
    let mut field = vec![glam::Vec3::ZERO; 128 * 128];
    for k in 0..32 {
        let wavelength = 3. + k as f32 * 1.24;
        let angle = rng.range(-0.94, 0.86);
        let axis = (vec2(angle.cos(), angle.sin()) * wavelength).round();
        let wave = axis.normalize().extend(1.) * 0.049;
        let phase = rng.range(0., TAU);
        let lookup: [f32; 128] = std::array::from_fn(|i| (phase + TAU * i as f32 / 128.).sin());
        for (i, p) in field.iter_mut().enumerate() {
            let j = (i % 128) as i32 * axis.x as i32 + (i / 128) as i32 * axis.y as i32;
            *p += wave * lookup[(j & 127) as usize];
        }
    }
    field
        .into_iter()
        .flat_map(|v| v.to_array().map(|c| ((c + 0.5) * 255.) as u8))
        .collect()
}
pub struct Sea {
    program: Program,
    summer_program:Program,
    mesh: WorldIndexed,
    chunks:Vec<crate::indexed::Chunk>,
    summer_count:usize,
    bvh:crate::visibility::Bvh, candidates:Vec<usize>, commands:Vec<(usize,usize,u8)>,
    waves: u32,
    bed: u32,
    winter_bed:u32,
}
impl Sea {
    pub(crate) fn index_savings(&self)->usize{self.mesh.index_savings()}
    pub(crate) fn reflection_visible(&mut self,vp:glam::Mat4,pos:glam::Vec3,range:f32)->bool{
        // Beyond 410 m the existing shader has zero scene-reflection weight.
        // Conservative test only of camera-visible water that could sample it.
        let f=crate::visibility::Frustum::from_matrix(vp);
        self.bvh.any_near(f,pos,range,|id|{if pos.x<1690.&&id>=self.summer_count{return false;}let c=&self.chunks[id];c.bounds.distance_squared(pos)<range*range&&f.classify(c.bounds)!=crate::visibility::Visibility::Outside})
    }
    pub unsafe fn new() -> Self {
        let program = Program::new(
            include_str!("../shaders/sea.vert"),
            include_str!("../shaders/sea.frag"),
        );
        program.sampler(c"waves", 0);
        program.sampler(c"depthMap", 1);
        program.sampler(c"surfaceView", 2);
        program.sampler(c"skyMap", 6);
        program.sampler(c"winterBed", 3);
        program.sampler(c"winterPanorama",15);
        let summer_program=Program::new(include_str!("../shaders/sea.vert"),include_str!("../shaders/sea_summer.frag"));
        summer_program.sampler(c"waves",0);summer_program.sampler(c"depthMap",1);
        summer_program.sampler(c"surfaceView",2);summer_program.sampler(c"skyMap",6);
        let waves = texture();
        for axis in [0x2802, 0x2803] {
            glTexParameteri(TEX, axis, 0x2901);
        }
        glTexImage2D(
            TEX,
            0,
            0x8051,
            128,
            128,
            0,
            0x1907,
            0x1401,
            spectrum().as_ptr().cast(),
        );
        glGenerateMipmap(TEX);
        glTexParameteri(TEX, 0x2801, 0x2703);
        let mut g=crate::indexed::Geometry::default();
        // Ocean waves displace vertices by at most 0.225m, so padded bounds
        // remain valid at every time and quality setting.
        let (legacy,extension)=surface();
        let mut chunks=g.append(&legacy.0,96.,1,0.30);let summer_count=chunks.len();
        chunks.extend(g.append(&extension.0,96.,1,0.30));
        let bvh=crate::visibility::Bvh::new(&chunks.iter().map(|c|c.bounds).collect::<Vec<_>>());
        let mut mesh=WorldIndexed::new();mesh.set(&g);
        Self {
            program,summer_program,
            mesh,chunks,summer_count,bvh,candidates:Vec::new(),commands:Vec::new(),
            waves,
            bed: 0, winter_bed:0,
        }
    }
    pub unsafe fn draw(
        &mut self,
        world: &World,
        cam: glam::Mat4,
        eye: glam::Vec4,
        sun: glam::Vec4,
        reflection: Option<u32>,
        evening:f32,
    ) -> (usize,usize) {
        let frustum=crate::visibility::Frustum::from_matrix(cam);
        self.bvh.query(frustum,&mut self.candidates);
        if self.candidates.is_empty(){return (0,0);}
        if self.bed == 0 {
            let heights: Vec<_> = world.bed.iter().map(|h| ((h + 6.) * 21.25) as u8).collect();
            self.bed = mono(GRID_X as i32, GRID_Z as i32, &heights, false);
        }
        if self.winter_bed==0{
            let heights:Vec<_>=world.winter_bed.iter().map(|h|((h+6.)*21.25)as u8).collect();
            self.winter_bed=mono(crate::winter::NX as i32,crate::winter::NZ as i32,&heights,false);
        }
        bind(3,self.winter_bed);
        bind(0, self.waves);
        bind(1, self.bed);
        bind(2, reflection.unwrap_or(self.waves));
        let program=if eye.x<1690. {&self.summer_program}else{&self.program};
        program.bind();
        mat(program.loc(c"vp"), cam);
        vec(program.loc(c"eye"), eye);
        vec(program.loc(c"sun"), sun);
        vec(
            program.loc(c"params"),
            glam::vec4(
                evening.max((world.wet&&eye.z> -350.&&crate::winter::climate(vec2(eye.x,eye.z))<0.25) as u8 as f32),
                reflection.is_some() as u8 as f32,
                1. / (STEP * GRID_X as f32),
                1. / (STEP * GRID_Z as f32),
            ),
        );
        vec(program.loc(c"winterBedInfo"),glam::vec4(-crate::winter::ORIGIN.x+1.5,-crate::winter::ORIGIN.y+1.5,1./(3.*crate::winter::NX as f32),1./(3.*crate::winter::NZ as f32)));
        let cold=crate::winter::climate(vec2(eye.x,eye.z));
        let storm=if world.wet{0.85+0.15*(eye.w*0.18).sin()}else{0.10+0.07*(eye.w*0.12).sin()};
        vec(program.loc(c"winterWeather"),glam::vec4(cold,storm,410.*(1.-cold*(0.18+0.50*storm)),0.));
        vec(program.loc(c"bedOffset"), glam::vec4(HALF+STEP*0.5,HALF+STEP*0.5,0.,0.));
        self.commands.clear();let mut bound_page=None;let mut run:Option<(usize,usize)>=None;let mut tris=0;
        for &id in &self.candidates {
            if eye.x<1690.&&id>=self.summer_count{continue;}
            let chunk=&self.chunks[id];
            if frustum.classify(chunk.bounds)==crate::visibility::Visibility::Outside{continue;}
            tris+=chunk.count/3;
            if let Some((first,count))=run{
                if first+count==chunk.first{run=Some((first,count+chunk.count));continue;}
                self.commands.push((first,count,0));
            }
            run=Some((chunk.first,chunk.count));
        }
        if let Some((first,count))=run{self.commands.push((first,count,0));}
        (self.mesh.ranges(&self.commands,&mut bound_page),tris)
    }
}

#[cfg(feature="vulkan-lab")]
pub(crate) fn engine2_geometry()->(crate::indexed::Geometry,Vec<crate::indexed::Chunk>,usize){
    let mut g=crate::indexed::Geometry::default();
    let (legacy,extension)=surface();
    let mut chunks=g.append(&legacy.0,96.,1,0.30);
    let summer=chunks.len();
    chunks.extend(g.append(&extension.0,96.,1,0.30));
    (g,chunks,summer)
}
#[cfg(feature="vulkan-lab")]
pub(crate) fn engine2_textures(world:&World)->Vec<(&'static str,crate::materials::LabTexture)>{
    use crate::materials::LabTexture;
    let bed=|w:usize,h:usize,heights:&[f32]|LabTexture{width:w as u32,height:h as u32,layers:1,channels:1,array:false,repeat_x:false,repeat_y:false,
        bytes:heights.iter().map(|h|((h+6.)*21.25) as u8).collect()};
    vec![
        ("waves",LabTexture{width:128,height:128,layers:1,channels:3,array:false,repeat_x:true,repeat_y:true,bytes:spectrum()}),
        ("depthMap",bed(GRID_X,GRID_Z,&world.bed)),
        ("winterBed",bed(crate::winter::NX,crate::winter::NZ,&world.winter_bed)),
    ]
}
