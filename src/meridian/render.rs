//! One reusable compact indexed mesh per active sector. Collision stays resident at all LODs.
//! The detailed rings are refreshed nearest-first. The skyline is independent
//! of the view direction, so a rapid camera turn doesn't expose missing streets.
use super::*;
use super::stream_mesh::{self,Range};
use crate::{
    gl::*,
    visibility::{Bounds, Frustum},
};
use glam::{vec4, Mat4, Vec4, Vec4Swizzles};
struct Cell {
    mesh: Option<IndexedBuffer>,
    glass: Option<IndexedBuffer>,
    ranges:Vec<Range>,
    glass_ranges:Vec<Range>,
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
    warehouse_relief:u32,
    studs: Buffer,
    vehicles: [[IndexedBuffer;3];3],
    traffic_atlas:u32,
    parked:Vec<street::Parked>,
    parked_grid:std::collections::HashMap<(i32,i32),Vec<usize>>,
    parked_candidates:Vec<usize>,
    traffic_groups:[[Vec<(Vec4,Vec4)>;3];automobiles::MODELS],
    contact_instances:Vec<(Vec4,Vec4)>,
    shadow_groups:[Vec<Vec4>;3],
    prefetch_candidates:Vec<(f32,usize,u8)>,
    centers: [Vec2; SECTORS],
    changes: Vec<(usize, i8)>,
    settled: Option<(usize, bool)>,
    warming: bool,
    dock_lamps:Vec<(Vec3,Vec3)>,
    crane_lamps:Vec<Vec3>,
    restaurant_lamps:Vec<Vec3>,
    contact:Buffer,
    pub shadow_sun: Vec3,
    pub bytes: usize,
    last: Vec2,
    active: bool,
    prefetch:stream_mesh::Prefetch,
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
// Spatial index for static parked cars, preserving the original iteration
// order (contact shadow blending and instanced batches are order-sensitive).
fn parked_near(grid:&std::collections::HashMap<(i32,i32),Vec<usize>>,out:&mut Vec<usize>,p:Vec2,r:f32){
    out.clear();
    let lo=((p-Vec2::splat(r+1.))/128.).floor().as_ivec2();
    let hi=((p+Vec2::splat(r+1.))/128.).floor().as_ivec2();
    for z in lo.y..=hi.y{for x in lo.x..=hi.x{
        if let Some(ids)=grid.get(&(x,z)){out.extend_from_slice(ids);}
    }}
    out.sort_unstable();
}
#[derive(Clone, Copy)]
struct Rings {
    near: f32,
    mid: f32,
    far: f32,
}

impl Rings {
    fn new(q: usize, scale: f32) -> Self {
        let gain = if scale < 0.8 { 0.85 } else { 1. };
        Self {
            near: [142., 184., 217.][q] * gain,
            mid: [312., 430., 548.][q] * gain,
            far: [1250., 1680., 2050.][q],
        }
    }

    fn tier(self, d: f32, old: i8) -> i8 {
        let radius = |n: i8, r: f32| r + if old >= n { 23. } else { 0. };
        if d > radius(0, self.far) { -1 }
        else if d < radius(2, self.near) { 2 }
        else if d < radius(1, self.mid) { 1 }
        else { 0 }
    }

    // Estimate distance along the current motion ray to the next ring,
    // including tangential approaches. Estimates schedule CPU work only.
    fn crossing(self, to: Vec2, direction: Vec2, old: i8) -> Option<(f32, u8)> {
        let along = to.dot(direction);
        let perpendicular2 = (to.length_squared() - along * along).max(0.);
        let mut best = None;
        let mut limit = 72.;
        if old < 2 && along > 0. {
            let inward = [self.far, self.mid, self.near][(old + 1) as usize];
            if perpendicular2 < inward * inward {
                let enter = (along - (inward * inward - perpendicular2).sqrt()).max(0.);
                if enter < limit {
                    best = Some((enter, (old + 1) as u8));
                    limit = enter;
                }
            }
        }
        if old > 0 {
            let outward = (if old == 2 { self.near } else { self.mid }) + 23.;
            let leave = along + (outward * outward - perpendicular2).max(0.).sqrt();
            if leave >= 0. && leave < limit { best = Some((leave, (old - 1) as u8)); }
        }
        best
    }
}

impl Metro {
    pub(crate) fn vehicle_atlas(&self)->u32{self.traffic_atlas}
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
            (c"trafficAtlas",8),
            (c"warehouseRelief",10),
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
        // Separately bound 2D relief on a unit whose array target remains
        // available for the old-world earth materials. Only warehouse
        // fragments sample it; all original texture layers are unchanged.
        let warehouse_relief=texture();
        let relief=jpeg_decoder::Decoder::new(&include_bytes!("../../assets/meridian/warehouse_relief.jpg")[..]).decode().expect("Warehouse relief RGB");
        assert_eq!(relief.len(),640*640*3);
        glTexParameteri(TEX,0x2802,0x2901);glTexParameteri(TEX,0x2803,0x2901);
        glTexImage2D(TEX,0,0x8051,640,640,0,0x1907,0x1401,relief.as_ptr().cast());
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
        let traffic_atlas=traffic_models::atlas();
        let vehicles=std::array::from_fn(|id|std::array::from_fn(|lod|{
            let mut v=IndexedBuffer::new();let m=traffic_models::mesh(id,lod);
            v.set_compact(&crate::indexed::Geometry::single(&m.0),false);v
        }));
        let mut contact=Buffer::new(false);
        contact.set(&automobiles::contact_mesh().0,false);
        let parked:Vec<_>=(0..196).flat_map(|i|street::parking(&address(i))).collect();
        let mut parked_grid=std::collections::HashMap::<(i32,i32),Vec<usize>>::new();
        for (i,a) in parked.iter().enumerate(){
            parked_grid.entry(((a.pos.x/128.).floor()as i32,(a.pos.y/128.).floor()as i32)).or_default().push(i);
        }
        let mut dock_lamps=Vec::new();for i in 0..196{architecture::freight_lamps(&address(i),&mut dock_lamps);}

        let crane_lamps=coast::crane_lamps();
        let mut restaurant_lamps=Vec::new();for k in 0..4{restaurants::fixtures(&restaurants::address_for(k),&mut restaurant_lamps);}
        let car_bytes=vehicles.iter().flatten().map(IndexedBuffer::bytes).sum::<usize>()+contact.count as usize*20;
        Self {
            vehicles,parked,parked_grid,parked_candidates:Vec::new(),
            traffic_groups:std::array::from_fn(|_|std::array::from_fn(|_|Vec::new())),
            contact_instances:Vec::new(),shadow_groups:std::array::from_fn(|_|Vec::new()),
            centers: std::array::from_fn(center),
            changes: Vec::with_capacity(SECTORS),
            settled: None, warming: false,
            prefetch_candidates: Vec::with_capacity(SECTORS),contact,sign_atlas,canopy_atlas,traffic_atlas,warehouse_relief,dock_lamps,crane_lamps,restaurant_lamps,
            cells: (0..SECTORS)
                .map(|_| Cell {
                    mesh: None,
                    glass:None,
                    ranges:vec![],glass_ranges:vec![],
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
            bytes: car_bytes,
            last: Vec2::ZERO,
            active: false,
            prefetch:stream_mesh::Prefetch::new(),
        }
    }
    pub unsafe fn bind_canopy(&self){bind(15,self.canopy_atlas);}
    fn schedule(&mut self) {
        self.prefetch_candidates.sort_unstable_by(|a,b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for &(_, id, tier) in &self.prefetch_candidates {
            if !self.prefetch.room() { break; }
            self.prefetch.request(id, tier);
        }
    }

    // Anticipate crossing into the city before its original activation plane.
    // No prewarmed geometry is uploaded, drawn or used for collisions here.
    fn warm_approach(&mut self, p: Vec2, rings: Rings) {
        let entry = vec2(p.x.clamp(-1380.,1580.), p.y.min(-128.));
        if entry.distance_squared(p) > 88. * 88. {
            if self.warming { self.prefetch.clear(); self.warming = false; }
            return;
        }
        self.warming = true;
        self.prefetch.poll();
        if !self.prefetch.warm_room() { return; }
        self.prefetch_candidates.clear();
        for (i, center) in self.centers.iter().enumerate() {
            let d = entry.distance(*center);
            let lod = rings.tier(d, -1);
            if lod >= 0 { self.prefetch_candidates.push((d, i, lod as u8)); }
        }
        self.schedule();
    }

    pub unsafe fn stream(&mut self, p: Vec2, q: usize, scale: f32) -> bool {
        let rings = Rings::new(q, scale);
        let active = p.y < -128. && (p.x - 100.).abs() < 1480.;
        if !active && !self.active {
            self.warm_approach(p, rings);
            return false;
        }
        let profile = (q, scale < 0.8);
        if active && self.active && p == self.last && self.settled == Some(profile) {
            self.prefetch.poll();
            return false;
        }
        let movement = p - self.last;
        let jump = movement.length_squared() > 180. * 180. || !self.active;
        if !active || (jump && !self.warming) { self.prefetch.clear(); }
        self.warming = false;
        self.prefetch.poll();
        self.active = active;
        self.last = p;
        for (c, center) in self.cells.iter_mut().zip(&self.centers) {
            c.d = center.distance(p);
        }
        self.order.sort_unstable_by(|&a,&b| self.cells[a].d.total_cmp(&self.cells[b].d));
        // Freeze the same nearest-first decisions and upload budget as 0.9.6.
        // Lookahead can never promote a cell or postpone an on-screen update.
        self.changes.clear();
        self.settled = Some(profile);
        let mut budget = if jump { SECTORS } else { 3 };
        for &i in &self.order {
            let c = &self.cells[i];
            let desired = if active { rings.tier(c.d, c.lod) } else { -1 };
            if desired == c.lod { continue; }
            if desired >= 0 {
                if budget == 0 { self.settled = None; continue; }
                budget -= 1;
            }
            self.changes.push((i, desired));
        }

        let mut rebuild_shadow = false;
        for (index, &(i, desired)) in self.changes.iter().enumerate() {
            // During a teleport the render thread builds/uploads the head
            // while independent CPU workers prepare the next few sectors.
            if self.prefetch.room() {
                for &(id, tier) in self.changes[index + 1..].iter().take(5) {
                    if tier >= 0 { self.prefetch.request(id, tier as u8); }
                }
            }
            let c = &mut self.cells[i];
            let gpu = c.mesh.get_or_insert_with(|| IndexedBuffer::new());
            self.bytes -= gpu.bytes() + c.glass.as_ref().map_or(0, IndexedBuffer::bytes);
            c.lod = desired;
            if desired < 0 {
                let empty = crate::indexed::Geometry::default();
                gpu.set_compact(&empty, true);
                if let Some(g) = &mut c.glass { g.set_compact(&empty, true); }
                c.ranges.clear();
                c.glass_ranges.clear();
                c.walls.clear();
                continue;
            }
            let prep = self.prefetch.take(i, desired as u8);
            c.bounds = prep.bounds;
            c.walls.clone_from(&prep.walls);
            c.ranges.clone_from(&prep.ranges);
            c.glass_ranges.clone_from(&prep.glass_ranges);
            rebuild_shadow |= desired == 2;
            gpu.stream(&prep.opaque);
            if !prep.glass.is_empty() {
                c.glass.get_or_insert_with(|| IndexedBuffer::new()).stream(&prep.glass);
            } else if let Some(g) = &mut c.glass {
                if g.count != 0 { g.stream(&prep.glass); }
            }
            self.bytes += gpu.bytes() + c.glass.as_ref().map_or(0, IndexedBuffer::bytes);
            self.prefetch.recycle(i, desired as u8, prep);
        }
        if active && !jump && movement.length_squared() > 0.0001 && self.prefetch.room() {
            let direction = movement.normalize_or_zero();
            self.prefetch_candidates.clear();
            for &i in &self.order {
                let c = &self.cells[i];
                if let Some((distance, lod)) = rings.crossing(self.centers[i]-p, direction, c.lod) {
                    self.prefetch_candidates.push((distance, i, lod));
                }
            }
            self.schedule();
        }
        rebuild_shadow
    }
    pub unsafe fn draw(&self, vp: Mat4, eye: Vec4, pass: u32, clip:Option<Vec4>) -> (usize, usize) {
        if !self.active {
            return (0, 0);
        }
        let f = Frustum::from_matrix(vp);
        let mut calls = 0;
        let mut triangles = 0;
        let mut masks=[[Vec4::ZERO;5];24];let mut mask_count=0;
        for &i in &self.order {
            let c = &self.cells[i];
            if c.lod < 0 || (pass == 1 && c.d > 395.) || (pass == 2 && c.d > 720.) {
                continue;
            }
            let Some(planes) = f.mask(c.bounds, 63) else { continue; };
            if clip.is_some_and(|p|c.bounds.projection(p).1<0.014) { continue; }
            if pass == 0
                && c.d > 190.
                && masks[..mask_count]
                    .iter()
                    .any(|m: &[Vec4; 5]| m.iter().all(|&plane| c.bounds.projection(plane).0 > 0.16))
            {
                continue;
            }
            let gpu = c.mesh.as_ref().unwrap();
            if planes == 0 && clip.is_none() {
                gpu.all();calls+=1;triangles+=gpu.count as usize/3;
            }else{
                gpu.bind();let mut batch=gpu.draw_batch();
                stream_mesh::visible_runs(&c.ranges,f,planes,clip,if multi_draw_enabled(){0}else{384},|first,count|{
                    calls+=batch.push(first,count);triangles+=count/3;
                });
                calls+=batch.flush();
            }
            if pass == 0 && c.lod == 2 && mask_count < 24 {
                for &v in &c.walls {
                    if mask_count >= 24 {
                        break;
                    }
                    if (v[0] + v[2]).xz().distance_squared(eye.xz() * 2.) < 170. * 170. {
                        masks[mask_count]=occluder(v,eye.truncate());mask_count+=1;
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
        &mut self,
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
        bind(10,self.warehouse_relief);
        bind_array(8,self.traffic_atlas);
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
        // The actual fixture positions are shared with warehouse geometry.
        // Select a fixed number of nearest lights, only around the port.
        let mut dock=[Vec4::ZERO;8];
        if weather.x<0.99||weather.y>0.01||weather.z>0.01{
            if eye.x< -185.&&eye.z< -1950.{
                let mut distances=[120.*120.;8];
                let f=Frustum::from_matrix(vp);
                for &(pos,n) in &self.dock_lamps{
                    // Only fixtures that could illuminate the current view
                    // and whose emitting face is not on the far side of
                    // the enclosing building compete for the light budget.
                    if !f.sphere(pos,17.)||(eye.xz()-pos.xz()).dot(n.xz())< -10.{continue;}
                    let d=pos.xz().distance_squared(eye.xz());
                    let i=distances.partition_point(|&v|v<d);
                    if i<8{for j in (i+1..8).rev(){distances[j]=distances[j-1];dock[j]=dock[j-1];}
                        distances[i]=d;dock[i]=pos.extend((1.-((d.sqrt()-85.)/35.).clamp(0.,1.)) .max(0.));}
                }
            }
        }
        glUniform4fv(p.loc(c"dockLamps[0]"),8,dock.as_ptr().cast());
        // Distinct small budget for crane-mounted floodlights; warehouses
        // retain their original light selection. No global nearest-light
        // displacement and no allocations per frame.
        let mut cranes=[Vec4::ZERO;4];
        if weather.x<0.99||weather.y>0.01||weather.z>0.01{
            let mut scores=[110.*110.;4];let f=Frustum::from_matrix(vp);
            for &pos in &self.crane_lamps{
                if !f.sphere(pos,21.){continue}
                let d=pos.xz().distance_squared(eye.xz());
                let i=scores.partition_point(|&v|v<d);
                if i<4{
                    for j in (i+1..4).rev(){scores[j]=scores[j-1];cranes[j]=cranes[j-1];}
                    scores[i]=d;cranes[i]=pos.extend(1.-((d.sqrt()-82.)/28.).clamp(0.,1.));
                }
            }
        }
        glUniform4fv(p.loc(c"craneLamps[0]"),4,cranes.as_ptr().cast());
        let mut restaurant=[Vec4::ZERO;6];let mut rdist=[100.*100.;6];
        if weather.x<0.99||weather.y>0.01||weather.z>0.01{
            for &pos in &self.restaurant_lamps{
                let d=pos.xz().distance_squared(eye.xz());
                let i=rdist.partition_point(|&v|v<d);
                if i<6{for j in (i+1..6).rev(){rdist[j]=rdist[j-1];restaurant[j]=restaurant[j-1];}
                    rdist[i]=d;restaurant[i]=pos.extend(1.-((d.sqrt()-74.)/26.).clamp(0.,1.));}
            }
        }
        glUniform4fv(p.loc(c"restaurantLamps[0]"),6,restaurant.as_ptr().cast());



        let (mut calls, mut tris) = self.draw(vp, eye, pass, (pass==1).then_some(plane));
        let frustum=Frustum::from_matrix(vp);
        parked_near(&self.parked_grid,&mut self.parked_candidates,eye.xz(),if pass==0{335.}else{210.});
        for g in self.traffic_groups.iter_mut().flatten(){g.clear();}
        self.contact_instances.clear();
        let groups=&mut self.traffic_groups;
        let contacts=&mut self.contact_instances;
        let mut submit=|pos:Vec2,yaw:f32,id:usize,motion:Vec4|{
            let d=pos.distance(eye.xz());
            if d>if pass==0{335.}else{210.} || !frustum.sphere(lift(pos,6.95),2.83){return}
            let lod=if pass==0&&d<33.{2}else if d<108.{1}else{0};
            let pose=vec4(pos.x,pos.y,yaw,0.);
            let mut motion=motion;if lod==0{motion.x=0.;}
            groups[id][lod].push((pose,motion));
            if pass==0&&d<76.{contacts.push((pose,Vec4::ZERO));}
        };
        for &i in &self.parked_candidates{let a=&self.parked[i];submit(a.pos,a.yaw,a.id,Vec4::ZERO);}
        for a in &traffic.visible{submit(a.pos,a.yaw,a.id,vec4(a.angle,a.brake,1.,0.));}
        vec(p.loc(c"instance"),vec4(2.,0.,0.,0.));
        // Contact shadows are blended only over the road, before the body.
        // Moving vehicles never leave a stale shadow in the cached sun map.
        if !contacts.is_empty(){
            glEnable(BLEND);glBlendFunc(0x0302,0x0303);glDepthMask(0);
            let (a,b)=draw_batch(p,&self.contact,contacts);
            calls+=a;tris+=b;
            glDepthMask(1);glDisable(BLEND);
        }
        for (id,family) in groups.iter().enumerate(){
            let b=automobiles::body(id);
            let w=traffic_models::wheel(id);
            vec(p.loc(c"wheelGeom"),vec4(w[0],w[1],w[2],w[3]));
            let color=b.color;
            vec(p.loc(c"carPaint"),vec4(((color>>16)&255) as f32/255.,((color>>8)&255) as f32/255.,(color&255) as f32/255.,if id%3==2{1.}else{0.}));
            for (lod,instances) in family.iter().enumerate(){
                let(a,b)=draw_indexed_batch(p,&self.vehicles[id%3][lod],instances);
                calls+=a;tris+=b;
            }
        }
        vec(p.loc(c"instance"),Vec4::ZERO);
        (calls, tris)
    }
    // Static parked cars cast real cached sun shadows. One instanced draw
    // per model family, only within the orthographic shadow frustum.
    pub unsafe fn parked_shadows(&mut self,p:&Program,vp:Mat4,eye:Vec3)->(usize,usize){
        if !self.active{return (0,0)}
        let f=Frustum::from_matrix(vp);
        parked_near(&self.parked_grid,&mut self.parked_candidates,eye.xz(),108.);
        let groups=&mut self.shadow_groups;
        for group in groups.iter_mut(){group.clear();}
        for &i in &self.parked_candidates{let a=&self.parked[i];
            if a.pos.distance_squared(eye.xz())<108.*108.&&f.sphere(lift(a.pos,6.95),2.83){
                groups[a.id%3].push(vec4(a.pos.x,a.pos.y,a.yaw,0.));
            }
        }
        glUniform1i(p.loc(c"trafficBatch"),1);
        let(mut calls,mut tris)=(0,0);
        for (id,group) in groups.iter().enumerate(){
            let b=&self.vehicles[id][0];
            if group.is_empty(){continue}
            b.bind();
            for batch in group.chunks(24){
                glUniform4fv(p.loc(c"trafficPose[0]"),batch.len() as i32,batch.as_ptr().cast());
                b.instances(batch.len() as i32);
                calls+=1;tris+=b.count as usize/3*batch.len();
            }
        }
        glUniform1i(p.loc(c"trafficBatch"),0);
        (calls,tris)
    }
    pub unsafe fn glazing(&self,vp:Mat4)->(usize,usize){
        if !self.active{return (0,0)}
        let f=Frustum::from_matrix(vp);
        let p=&self.shader;p.bind();vec(p.loc(c"instance"),Vec4::ZERO);
        glEnable(BLEND);glBlendFunc(0x0302,0x0303);glDepthMask(0);
        let(mut calls,mut tris)=(0,0);
        for &i in self.order.iter().rev(){
            let c=&self.cells[i];
            if c.lod < 1 || c.d > 430. { continue; }
            if let Some(g)=&c.glass{if g.count>0{
                let Some(planes) = f.mask(c.bounds, 63) else { continue; };
                if planes == 0 {
                    g.all();
                    calls += 1;
                    tris += g.count as usize / 3;
                    continue;
                }
                g.bind();let mut batch=g.draw_batch();stream_mesh::visible_runs(&c.glass_ranges,f,planes,None,if multi_draw_enabled(){0}else{384},|first,count|{
                    calls+=batch.push(first,count);tris+=count/3;
                });calls+=batch.flush();
            }}
        }
        glDepthMask(1);glDisable(BLEND);
        (calls,tris)
    }
}

unsafe fn draw_batch(p:&Program,b:&Buffer,instances:&[(Vec4,Vec4)])->(usize,usize){
    if instances.is_empty(){return (0,0)}
    b.bind();let mut calls=0;
    for batch in instances.chunks(24){
        let mut poses=[Vec4::ZERO;24];let mut motions=[Vec4::ZERO;24];
        for (i,(pose,motion)) in batch.iter().enumerate(){poses[i]=*pose;motions[i]=*motion;}
        glUniform4fv(p.loc(c"trafficPose[0]"),batch.len() as i32,poses.as_ptr().cast());
        glUniform4fv(p.loc(c"trafficMotion[0]"),batch.len() as i32,motions.as_ptr().cast());
        glDrawArraysInstanced(4,0,b.count,batch.len() as i32);calls+=1;
    }
    (calls,b.count as usize/3*instances.len())
}

unsafe fn draw_indexed_batch(p:&Program,b:&IndexedBuffer,instances:&[(Vec4,Vec4)])->(usize,usize){
    if instances.is_empty(){return (0,0)}
    b.bind();let mut calls=0;
    for batch in instances.chunks(24){
        let mut poses=[Vec4::ZERO;24];let mut motions=[Vec4::ZERO;24];
        for (i,(pose,motion)) in batch.iter().enumerate(){poses[i]=*pose;motions[i]=*motion;}
        glUniform4fv(p.loc(c"trafficPose[0]"),batch.len() as i32,poses.as_ptr().cast());
        glUniform4fv(p.loc(c"trafficMotion[0]"),batch.len() as i32,motions.as_ptr().cast());
        b.instances(batch.len() as i32);calls+=1;
    }
    (calls,b.count as usize/3*instances.len())
}

#[cfg(test)]
mod visibility_tests{
    use super::*;
    #[test]
    fn streaming_preserves_every_ring_edge_and_hysteresis() {
        for q in 0..3 {
            for scale in [0.68, 0.799, 0.8, 1.] {
                let rings = Rings::new(q, scale);
                for old in -1..=2 {
                    for n in 0..=21000 {
                        let d = n as f32 * 0.1;
                        let gain = if scale < 0.8 { 0.85 } else { 1. };
                        let radius = |n: i8, r: f32| r + if old >= n { 23. } else { 0. };
                        let expected = if d > radius(0, [1250.,1680.,2050.][q]) { -1 }
                        else if d < radius(2, [142.,184.,217.][q]*gain) { 2 }
                        else if d < radius(1, [312.,430.,548.][q]*gain) { 1 }
                        else { 0 };
                        assert_eq!(rings.tier(d,old), expected);
                    }
                }
            }
        }
    }

    #[test]
    fn prediction_uses_next_boundary_in_both_directions() {
        let rings = Rings::new(1, 1.);
        assert_eq!(rings.crossing(vec2(195.,0.),Vec2::X,1),Some((11.,2)));
        assert_eq!(rings.crossing(vec2(-195.,0.),Vec2::X,2),Some((12.,1)));
        assert_eq!(rings.crossing(vec2(1700.,0.),Vec2::X,-1),Some((20.,0)));
        assert_eq!(rings.crossing(vec2(200.,0.),Vec2::Y,1),None);
    }
    #[test]
    fn parked_grid_preserves_all_visible_candidates_in_original_order(){
        let parked:Vec<_>=(0..196).flat_map(|i|street::parking(&address(i))).collect();
        let mut grid=std::collections::HashMap::<(i32,i32),Vec<usize>>::new();
        for(i,a)in parked.iter().enumerate(){grid.entry(((a.pos.x/128.).floor()as i32,(a.pos.y/128.).floor()as i32)).or_default().push(i);}
        let mut ids=Vec::new();
        for n in 0..100{
            let a=n as f32*0.21;let p=vec2(100.+a.sin()*900.,-2304.+a.cos()*900.);
            for r in [108.,210.,335.]{
                parked_near(&grid,&mut ids,p,r);
                let actual:Vec<_>=ids.iter().copied().filter(|&i|parked[i].pos.distance(p)<=r).collect();
                let expected:Vec<_>=parked.iter().enumerate().filter(|(_,a)|a.pos.distance(p)<=r).map(|(i,_)|i).collect();
                assert_eq!(actual,expected);
            }
        }
    }
    #[test]
    fn solid_facade_volume_rejects_only_boxes_fully_behind_it(){
        let wall=[vec3(-5.,-4.,-10.),vec3(5.,-4.,-10.),vec3(5.,5.,-10.),vec3(-5.,5.,-10.)];
        let mask=occluder(wall,Vec3::ZERO);
        let covered=|p:Vec3,r:f32|{
            let b=Bounds{lo:p-Vec3::splat(r),hi:p+Vec3::splat(r)};
            mask.iter().all(|&plane|b.projection(plane).0>0.16)
        };
        assert!(covered(vec3(0.,0.,-20.),0.5));
        assert!(!covered(vec3(0.,0.,-9.),0.5));
        assert!(!covered(vec3(0.,0.,-10.),0.5));
        assert!(!covered(vec3(12.,0.,-20.),0.5));
        assert!(!covered(vec3(9.9,0.,-20.),1.));
    }
}
