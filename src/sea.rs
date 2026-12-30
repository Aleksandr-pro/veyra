use crate::{
    gl::*,
    mesh::{Mesh, Rng, WATER},
    road::*,
};
use glam::{vec2, vec3};
use std::f32::consts::TAU;

// The animated surface has its own grid, independent of the road and shadow map.
fn surface() -> Mesh {
    let mut mesh = Mesh::default();
    // Concentrate vertices beside the driveable coast and widen cells offshore.
    let xs: Vec<_> = [-1900., -480.]
        .into_iter()
        .chain((-20..10).map(|i| i as f32 * 18.))
        .chain((30..=62).map(|i| i as f32 * 6.))
        .chain((66..=150).map(|i| i as f32 * 6.))
        .chain((151..=327).map(|i| i as f32 * 6.))
        .chain([2020., 2400., 2800.])
        .chain((235..=340).map(|i| i as f32 * 12.))
        .chain([4300., 5000., 5700.])
        .collect();
    let zs: Vec<_> = [-1900., -480., -432.]
        .into_iter()
        .chain((-68..=68).map(|i| i as f32 * 6.))
        .chain((69..=115).map(|i| i as f32 * 6.))
        .chain([720.])
        .chain((61..=133).map(|i| i as f32*12.))
        .chain([1720.,1900.,2700.])
        .collect();
    for zz in zs.windows(2) {
        for xx in xs.windows(2) {
            if xx[1] <= 180. && xx[0] >= -360. && zz[0] >= -318. && zz[1] <= 318. {
                continue;
            }
            let v = |i, j| vec3(xx[i], 0., zz[j]);
            mesh.quad(v(0, 0), v(0, 1), v(1, 1), v(1, 0), WATER);
        }
    }
    mesh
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
    mesh: IndexedBuffer,
    chunks:Vec<crate::indexed::Chunk>,
    bvh:crate::visibility::Bvh, candidates:Vec<usize>,
    waves: u32,
    bed: u32,
    winter_bed:u32,
}
impl Sea {
    pub(crate) fn reflection_visible(&mut self,vp:glam::Mat4,pos:glam::Vec3)->bool{
        // Beyond 410 m the existing shader has zero scene-reflection weight.
        // Conservative test only of camera-visible water that could sample it.
        let f=crate::visibility::Frustum::from_matrix(vp);
        self.bvh.query(f,&mut self.candidates);
        self.candidates.iter().any(|&id|{let c=&self.chunks[id];c.bounds.distance_squared(pos)<410.*410.&&f.classify(c.bounds)!=crate::visibility::Visibility::Outside})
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
        let chunks=g.append(&surface().0,96.,1,0.30);
        let bvh=crate::visibility::Bvh::new(&chunks.iter().map(|c|c.bounds).collect::<Vec<_>>());
        let mut mesh=IndexedBuffer::new();mesh.set(&g);
        Self {
            program,
            mesh,chunks,bvh,candidates:Vec::new(),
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
        self.program.bind();
        mat(self.program.loc(c"vp"), cam);
        vec(self.program.loc(c"eye"), eye);
        vec(self.program.loc(c"sun"), sun);
        vec(
            self.program.loc(c"params"),
            glam::vec4(
                (world.wet&&crate::winter::climate(vec2(eye.x,eye.z))<0.25) as u8 as f32,
                reflection.is_some() as u8 as f32,
                1. / (STEP * GRID_X as f32),
                1. / (STEP * GRID_Z as f32),
            ),
        );
        vec(self.program.loc(c"winterBedInfo"),glam::vec4(-crate::winter::ORIGIN.x+1.5,-crate::winter::ORIGIN.y+1.5,1./(3.*crate::winter::NX as f32),1./(3.*crate::winter::NZ as f32)));
        vec(self.program.loc(c"winterWeather"),glam::vec4(crate::winter::climate(vec2(eye.x,eye.z)),if world.wet{0.9}else{0.12},0.,0.));
        vec(self.program.loc(c"bedOffset"), glam::vec4(HALF+STEP*0.5,HALF+STEP*0.5,0.,0.));
        self.mesh.bind();let mut run:Option<(usize,usize)>=None;let mut draws=0;let mut tris=0;
        for &id in &self.candidates {
            let chunk=&self.chunks[id];
            if frustum.classify(chunk.bounds)==crate::visibility::Visibility::Outside{continue;}
            tris+=chunk.count/3;
            if let Some((first,count))=run{
                if first+count==chunk.first{run=Some((first,count+chunk.count));continue;}
                self.mesh.range(first,count);draws+=1;
            }
            run=Some((chunk.first,chunk.count));
        }
        if let Some((first,count))=run{self.mesh.range(first,count);draws+=1;}
        (draws,tris)
    }
}
