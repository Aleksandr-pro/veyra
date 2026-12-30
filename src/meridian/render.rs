//! One reusable VBO per active sector. Collision stays resident at all LODs.
//! The detailed rings are refreshed nearest-first. The skyline is independent
//! of the view direction, so a rapid camera turn doesn't expose missing streets.
use super::*;
use crate::{
    gl::*,
    visibility::{Bounds, Frustum, Visibility},
};
use glam::{vec4, Mat4, Vec4, Vec4Swizzles};
struct Cell {
    mesh: Option<Buffer>,
    glass: Option<Buffer>,
    bounds: Bounds,
    lod: i8,
    d: f32,
    walls: Vec<[Vec3; 4]>,
}
pub(crate) struct Metro {
    cells: Vec<Cell>,
    order: Vec<usize>,
    shader: Program,
    sign_atlas:u32,
    canopy_atlas:u32,
    studs: Buffer,
    vehicles: [Buffer; 6],
    pub shadow_sun: Vec3,
    pub bytes: usize,
    last: Vec2,
    active: bool,
}
// A convex shadow volume behind the actual opaque facade. Reject only
// boxes fully inside all five planes. Disabled in shadow and mirrored views.
fn occluder(v: [Vec3; 4], eye: Vec3) -> [Vec4; 5] {
    let c = (v[0] + v[2]) * 0.5;
    std::array::from_fn(|i| {
        let (p, d, inside) = if i == 4 {
            (c, (v[1] - v[0]).cross(v[3] - v[0]), c - eye)
        } else {
            (eye, (v[i] - eye).cross(v[(i + 1) % 4] - eye), c - eye)
        };
        let n = d.normalize_or_zero() * d.dot(inside).signum();
        n.extend(-p.dot(n))
    })
}
impl Metro {
    pub unsafe fn new() -> Self {
        let shader = Program::new(
            include_str!("../../shaders/meridian.vert"),
            include_str!("../../shaders/meridian.frag"),
        );
        for (name, unit) in [
            (c"grain", 0),
            (c"shade", 1),
            (c"mirror", 2),
            (c"pavement", 3),
            (c"variation", 4),
            (c"groundMap", 5),
            (c"panorama", 6),
            (c"masonry", 7),
            (c"foliage", 9),
            (c"scans", 12),
            (c"normalMap", 13),
            (c"streetSigns",14),
            (c"canopyAtlas",15),
        ] {
            shader.sampler(name, unit);
        }
        let sign_atlas=texture();
        let mut decoder=jpeg_decoder::Decoder::new(&include_bytes!("../../assets/meridian/street_signs.jpg")[..]);
        let signs=decoder.decode().expect("Meridian original signage JPEG");
        assert_eq!(signs.len(),1024*512*3);
        glTexImage2D(TEX,0,0x8051,1024,512,0,0x1907,0x1401,signs.as_ptr().cast());
        glGenerateMipmap(TEX);glTexParameteri(TEX,0x2801,0x2703);
        let canopy_atlas=texture();
        let color=jpeg_decoder::Decoder::new(&include_bytes!("../../assets/meridian/canopy_color.jpg")[..]).decode().expect("Canopy RGB");
        let alpha=jpeg_decoder::Decoder::new(&include_bytes!("../../assets/meridian/canopy_alpha.jpg")[..]).decode().expect("Canopy alpha");
        assert_eq!(color.len(),1024*1024*3);assert_eq!(alpha.len(),color.len());
        let rgba:Vec<u8>=color.chunks_exact(3).zip(alpha.chunks_exact(3)).flat_map(|(c,a)|[c[0],c[1],c[2],a[0]]).collect();
        glTexParameteri(TEX,0x2802,0x812F);glTexParameteri(TEX,0x2803,0x812F);
        glTexImage2D(TEX,0,0x8058,1024,1024,0,0x1908,0x1401,rgba.as_ptr().cast());
        glGenerateMipmap(TEX);glTexParameteri(TEX,0x2801,0x2703);
        let mut studs = Buffer::new(false);
        let mut detail = Mesh::default();
        detail.block(
            vec3(0., 0.02, 0.),
            vec3(0.12, 0.038, 0.16),
            (113 << 24) | 0x554e42,
        );
        detail.block(
            vec3(0., 0.033, 0.),
            vec3(0.089, 0.022, 0.174),
            (119 << 24) | 0xffbb4c,
        );
        studs.set(&detail.0, false);
        let vehicles = [0, 1, 11, 22, 15, 4].map(|id| {
            let mut v = Buffer::new(false);
            let mut m = Mesh::default();
            street::vehicle(&mut m, Vec3::ZERO, 1., id, true);
            v.set(&m.0, false);
            v
        });
        Self {
            vehicles,sign_atlas,canopy_atlas,
            cells: (0..SECTORS)
                .map(|_| Cell {
                    mesh: None,
                    glass:None,
                    bounds: Bounds::empty(),
                    lod: -1,
                    d: 0.,
                    walls: vec![],
                })
                .collect(),
            order: (0..SECTORS).collect(),
            shader,
            studs,
            shadow_sun: Vec3::ZERO,
            bytes: 0,
            last: Vec2::ZERO,
            active: false,
        }
    }
    pub unsafe fn bind_canopy(&self){bind(15,self.canopy_atlas);}
    pub unsafe fn stream(&mut self, p: Vec2, q: usize, scale: f32) -> bool {
        let active = p.y < -128. && (p.x - 100.).abs() < 1480.;
        if !active && !self.active {
            return false;
        }
        let jump = p.distance_squared(self.last) > 180. * 180. || !self.active;
        self.active = active;
        self.last = p;
        let gain = if scale < 0.8 { 0.85 } else { 1. };
        let near = [142., 184., 217.][q] * gain;
        let mid = [312., 430., 548.][q] * gain;
        let far = [1250., 1680., 2050.][q];
        for (i, c) in self.cells.iter_mut().enumerate() {
            c.d = center(i).distance(p);
        }
        self.order
            .sort_unstable_by(|&a, &b| self.cells[a].d.total_cmp(&self.cells[b].d));
        let mut budget = if jump { SECTORS } else { 3 };
        let mut rebuild_shadow = false;
        for &i in &self.order {
            let c = &mut self.cells[i];
            let radius = |n: i8, r: f32| r + if c.lod >= n { 23. } else { 0. };
            let desired = if !active || c.d > radius(0, far) {
                -1
            } else if c.d < radius(2, near) {
                2
            } else if c.d < radius(1, mid) {
                1
            } else {
                0
            };
            if desired == c.lod {
                continue;
            }
            if desired >= 0 && budget == 0 {
                continue;
            }
            let gpu = c.mesh.get_or_insert_with(|| Buffer::new(false));
            self.bytes -= gpu.count as usize * 20+c.glass.as_ref().map_or(0,|g|g.count as usize*20);
            if let Some(g)=&mut c.glass{g.set::<Vertex>(&[],true);}
            c.lod = desired;
            c.walls.clear();
            if desired < 0 {
                gpu.set::<Vertex>(&[], true);
                continue;
            }
            budget -= 1;
            let mesh = sector(i, desired as u8);
            c.bounds = Bounds::empty();
            for v in &mesh.0 {
                c.bounds.add(v.p.into());
            }
            if desired == 2 {
                rebuild_shadow = true;
                // Use only solid, vertical rectangular walls. Ignore individual
                // window frames, vegetation, cutouts and non-planar geometry.
                for f in mesh.0.chunks_exact(6) {
                    if !matches!(f[0].c[3], 110 | 111 | 112 | 116)
                        || f[0].p != f[3].p
                        || f[2].p != f[4].p
                    {
                        continue;
                    }
                    let corners = [0, 1, 2, 5].map(|k| Vec3::from(f[k].p));
                    let [a, b, d, e] = corners;
                    if (a + d - b - e).length_squared() < 0.000001
                        && (b - a).length_squared() > 324.
                        && (e - a).y.abs() > 12.
                        && (b - a).y.abs() < 0.01
                    {
                        c.walls.push(corners);
                    }
                }
            }
            // Transparent shelter panes have their own late color pass.
            // They never write opaque depth or cast solid shadow rectangles.
            let mut opaque=Vec::with_capacity(mesh.0.len());
            let mut glazing=Vec::new();
            for tri in mesh.0.chunks_exact(3){
                if tri[0].c[3]==SHELTER_GLASS {glazing.extend_from_slice(tri);}
                else{opaque.extend_from_slice(tri);}
            }
            gpu.set(&opaque,true);
            if !glazing.is_empty(){c.glass.get_or_insert_with(||Buffer::new(false)).set(&glazing,true);}
            self.bytes+=(opaque.len()+glazing.len())*20;
        }
        rebuild_shadow
    }
    pub unsafe fn draw(&self, vp: Mat4, eye: Vec4, pass: u32) -> (usize, usize) {
        if !self.active {
            return (0, 0);
        }
        let f = Frustum::from_matrix(vp);
        let mut calls = 0;
        let mut triangles = 0;
        let mut masks = Vec::with_capacity(24);
        for &i in &self.order {
            let c = &self.cells[i];
            if c.lod < 0 || f.classify(c.bounds) == Visibility::Outside {
                continue;
            }
            if (pass == 1 && c.d > 395.) || (pass == 2 && c.d > 720.) {
                continue;
            }
            if pass == 0
                && c.d > 190.
                && masks
                    .iter()
                    .any(|m: &[Vec4; 5]| m.iter().all(|&plane| c.bounds.projection(plane).0 > 0.16))
            {
                continue;
            }
            let gpu = c.mesh.as_ref().unwrap();
            gpu.all();
            calls += 1;
            triangles += gpu.count as usize / 3;
            if pass == 0 && c.lod == 2 && masks.len() < 24 {
                for &v in &c.walls {
                    if masks.len() >= 24 {
                        break;
                    }
                    if (v[0] + v[2]).xz().distance_squared(eye.xz() * 2.) < 170. * 170. {
                        masks.push(occluder(v, eye.truncate()));
                    }
                }
            }
        }
        if pass == 0 && island(eye.xz()) && (eye.x - 100.).abs() < 120. {
            self.studs.bind();
            let center = ((eye.z + 2304.) / 128.).round().clamp(-6., 6.);
            vec(self.shader.loc(c"instance"), vec4(1., center, 0., 0.));
            glDrawArraysInstanced(4, 0, self.studs.count, 4 * 23);
            triangles += self.studs.count as usize / 3 * 4 * 23;
            calls += 1;
        }
        (calls, triangles)
    }
    #[allow(clippy::too_many_arguments)]
    pub unsafe fn color(
        &self,
        vp: Mat4,
        eye: Vec4,
        pass: u32,
        light: Mat4,
        mirror: Mat4,
        plane: Vec4,
        sun: Vec4,
        car: Vec4,
        weather: Vec4,
        dynamics: Vec4,
        lamps: &[Vec4; 4],
        traffic: &traffic::Traffic,
    ) -> (usize, usize) {
        if pass == 3 || !self.active {
            return (0, 0);
        }
        let p = &self.shader;
        p.bind();
        bind(14,self.sign_atlas);
        self.bind_canopy();
        mat(p.loc(c"vp"), vp);
        mat(p.loc(c"light"), light);
        mat(p.loc(c"mirroredVP"), mirror);
        vec(p.loc(c"eye"), eye);
        vec(p.loc(c"sun"), sun);
        vec(p.loc(c"weather"), weather);
        vec(p.loc(c"clipPlane"), plane);
        vec(p.loc(c"car"), car);
        vec(p.loc(c"dyn"), dynamics);
        vec(p.loc(c"instance"), Vec4::ZERO);
        glUniform4fv(p.loc(c"lamps[0]"), 4, lamps.as_ptr().cast());
        let (mut calls, mut tris) = self.draw(vp, eye, pass);
        let frustum = Frustum::from_matrix(vp);
        for &(pos, yaw, id) in &traffic.visible {
            if !frustum.sphere(lift(pos, 6.9), 2.9) {
                continue;
            }
            vec(p.loc(c"instance"), vec4(2., pos.x, pos.y, yaw));
            self.vehicles[id].all();
            calls += 1;
            tris += self.vehicles[id].count as usize / 3;
        }
        (calls, tris)
    }
    pub unsafe fn glazing(&self,vp:Mat4)->(usize,usize){
        if !self.active{return (0,0)}
        let f=Frustum::from_matrix(vp);
        let p=&self.shader;p.bind();vec(p.loc(c"instance"),Vec4::ZERO);
        glEnable(BLEND);glBlendFunc(0x0302,0x0303);glDepthMask(0);
        let(mut calls,mut tris)=(0,0);
        for &i in self.order.iter().rev(){
            let c=&self.cells[i];
            if c.lod<1||c.d>430.||f.classify(c.bounds)==Visibility::Outside{continue}
            if let Some(g)=&c.glass{if g.count>0{g.all();calls+=1;tris+=g.count as usize/3;}}
        }
        glDepthMask(1);glDisable(BLEND);
        (calls,tris)
    }
}
