use crate::{huracan, gl::*, mesh::*, physics::*, road::*, scenery, Game};
use glam::{vec2, vec3, vec4, Mat4, Vec3, Vec4};
const TRI: &str = include_str!("../shaders/triangle.vert");
const SUN: Vec3 = Vec3::new(0.367, 0.125, -0.922);
struct WorldProgram {
    p: Program,
    vp: i32,
    model: i32,
    eye: i32,
    sun: i32,
    car: i32,
    dyns: i32,
    light: i32,
}
impl WorldProgram {
    unsafe fn new() -> Self {
        let p = Program::new(
            include_str!("../shaders/world.vert"),
            include_str!("../shaders/world.frag"),
        );
        p.sampler(c"grain", 0);
        p.sampler(c"shade", 1);
        p.sampler(c"mirror", 2);
        p.sampler(c"pavement", 3);
        p.sampler(c"variation", 4);
        p.sampler(c"ground", 5);
        p.sampler(c"panorama", 6);
        p.sampler(c"masonry", 7);
        p.sampler(c"biome", 8);
        p.sampler(c"foliage", 9);
        Self {
            vp: p.loc(c"vp"),
            model: p.loc(c"model"),
            eye: p.loc(c"eye"),
            sun: p.loc(c"sun"),
            car: p.loc(c"car"),
            dyns: p.loc(c"dynamics"),
            light: p.loc(c"light"),
            p,
        }
    }
}
pub struct Renderer {
    scene: WorldProgram,
    sky: Program,
    post: Program,
    ui: Program,
    depth: Program,
    map: Buffer,
    body: Buffer,
    bonnet: Buffer,
    cabin: Program,
    tire: Buffer,
    caliper: Buffer,
    hud: Buffer,
    fx: Buffer,
    empty: u32,
    tiles: Vec<scenery::Tile>,
    noise: u32,
    materials: [u32; 6],
    foliage: u32,
    meadow: Vec<scenery::flora::Patch>,
    visible: Vec<Vertex>,
    tufts: Buffer,
    grass: Program,
    atlas: u32,
    shadow: Target,
    view: Target,
    mirror: Target,
    sea: crate::sea::Sea,
    bay: Target,
    shadow_pos: Vec3,
    light: Mat4,
    quality: i32,
    pub draws: usize,
    pub triangles: usize,
    pub res: (i32, i32),
}
struct Camera {
    pos: Vec3,
    dir: Vec3,
    vp: Mat4,
    body: Mat4,
    fov: f32,
}
impl Camera {
    fn from(g: &Game, aspect: f32) -> Self {
        let car = &g.car;
        let pitch = car.ride.pitch.atan();
        let roll = car.ride.roll.atan();
        let up = Vec3::Y;
        let base = lift(car.pos, car.ride.height + 0.028);
        let body = Mat4::from_translation(base)
            * Mat4::from_rotation_y(-car.yaw)
            * Mat4::from_rotation_x(pitch)
            * Mat4::from_rotation_z(roll);
        let m = &g.motion;
        let seated = g.camera == 2;
        let first = seated || g.camera == 3;
        let fast = m.speed;
        let (back, h, aim, fov) = match g.camera {
            1 => (
                8.45 + fast * 0.66,
                3.82 + fast * 0.21,
                0.01,
                54. + fast * 6.,
            ),
            2 => (0., 1.128, 0., 66. + fast * 6.5),
            3 => (0., 1.175, 0., 60. + fast * 7.),
            _ => (
                6.22 + fast * 0.84,
                2.08 + fast * 0.17,
                0.005,
                51. + fast * 8.5,
            ),
        };
        let side = lift(right(forward(car.yaw)), 0.);
        let a = m.accel;
        let (pos, target, bank) = if first {
            let orbit = g.orbit.clamp(-1.12, 1.12);
            let local = if seated {
                vec3(-0.285 - a.x * 0.036, h - 0.018 * a.y, -0.17 + a.y * 0.052)
            } else {
                vec3(0., h, -0.672)
            };
            let pos = body.transform_point3(local) + side * m.shake.x + up * m.shake.y;
            let yaw = car.yaw + orbit + m.lean * 0.105 + car.slide.clamp(-0.75, 0.75) * 0.23;
            let look = g.view_pitch + g.look_up - 0.052 + a.y * 0.012 - m.shift * 0.012;
            (
                pos,
                pos + lift(forward(yaw), look),
                roll * 0.36 - a.x * 0.025,
            )
        } else {
            let track = lift(forward(g.view_yaw + g.orbit), 0.);
            let mut pos = base - track * (back + 0.37 * a.y - 0.075 * m.shift)
                + up * (h - back * g.view_pitch * 0.68 - a.y * 0.075 + m.shake.y * 1.4)
                + side * (m.shake.x - a.x * 0.17);
            let pos2 = vec2(pos.x, pos.z);
            pos.y = pos.y.max(g.world.terrain(pos2) + 0.78);
            for o in g.world.nearby(pos2) {
                let d = pos2.distance(o.center) - o.radius;
                if d < 0.68 {
                    pos.y += 0.72 * smooth((0.68 - d) / 0.65);
                    break;
                }
            }
            let target = base
                + track * 3.
                + side * m.lean * 0.58
                + up * (aim + g.view_pitch * 2.8 + (back + 3.) * g.look_up);
            (pos, target, -a.x * 0.019)
        };
        let up = (up + side * bank.clamp(-0.085, 0.085)).normalize();
        let dir = (target - pos).normalize();
        let horizon = fov.to_radians().max(2. * (0.684 / aspect).atan());
        let vp = Mat4::perspective_rh_gl(horizon, aspect, 0.102, 2400.)
            * Mat4::look_at_rh(pos, target, up);
        Self {
            pos,
            dir,
            vp,
            body,
            fov: horizon,
        }
    }
}
impl Default for Renderer {
    fn default() -> Self {
        Self::new()
    }
}

impl Renderer {
    // Render resources are owned by one EGL/WebGL context and reclaimed with that context.
    pub fn new() -> Self {
        unsafe {
            let scene = WorldProgram::new();
            let sky = Program::new(TRI, include_str!("../shaders/sky.frag"));
            sky.sampler(c"panorama", 6);
            let post = Program::new(TRI, include_str!("../shaders/present.frag"));
            post.sampler(c"scene", 0);
            let ui = Program::new(
                include_str!("../shaders/hud.vert"),
                include_str!("../shaders/hud.frag"),
            );
            ui.sampler(c"atlas", 0);
            let depth = Program::new(
                include_str!("../shaders/depth.vert"),
                include_str!("../shaders/depth.frag"),
            );
            depth.sampler(c"foliage", 9);
            let grass = Program::new(
                include_str!("../shaders/grass.vert"),
                include_str!("../shaders/grass.frag"),
            );
            grass.sampler(c"shade", 1);
            grass.sampler(c"foliage", 9);
            let tufts = Buffer::new(false);
            for i in 0..3 {
                glVertexAttribDivisor(i, 1);
            }
            let mut rng = Rng(39397);
            let noise = mono(
                256,
                256,
                &(0..65536)
                    .map(|_| (rng.next_f() * 256.) as u8)
                    .collect::<Vec<_>>(),
                true,
            );
            let atlas = mono(1024, 384, include_bytes!("../assets/inter.r8"), false);
            let mut empty = 0;
            glGenVertexArrays(1, &mut empty);
            let mut body = Buffer::new(false);
            let exterior = huracan::body();
            body.set(&exterior.0, false);
            // Only the nose is visible through the windscreen. The exterior
            // glass is opaque from inside, so keep it out of the driver's pass.
            let nose: Vec<Vertex> = exterior
                .0
                .chunks_exact(3)
                .filter(|t| t.iter().all(|v| v.p[2] < -0.84 && v.p[1] < 0.85))
                .flatten()
                .copied()
                .collect();
            let mut bonnet = Buffer::new(false);
            bonnet.set(&nose, false);
            let cabin = Program::new(TRI, include_str!("../shaders/cabin.frag"));
            let mut tire = Buffer::new(false);
            tire.set(&huracan::wheel().0, false);
            let mut caliper = Buffer::new(false);
            caliper.set(&huracan::caliper().0, false);
            Self {
                scene,
                sky,
                post,
                ui,
                depth,
                map: Buffer::new(false),
                body,
                bonnet,
                cabin,
                tire,
                caliper,
                hud: Buffer::new(true),
                fx: Buffer::new(false),
                empty,
                tiles: vec![],
                noise,
                materials: crate::materials::upload(),
                foliage: crate::foliage::upload(),
                meadow: vec![],
                visible: vec![],
                tufts,
                grass,
                atlas,
                shadow: Target::new(true),
                view: Target::new(false),
                mirror: Target::new(false),
                sea: crate::sea::Sea::new(),
                bay: Target::new(false),
                shadow_pos: Vec3::splat(1e5),
                light: Mat4::IDENTITY,
                quality: -1,
                draws: 0,
                triangles: 0,
                res: (0, 0),
            }
        }
    }
    unsafe fn draw_grass(
        &mut self,
        cam: &Camera,
        aspect: f32,
        eye: Vec4,
        wet: bool,
        car: Vec4,
        lamps: &[Vec4; 4],
    ) {
        let range = [24., 38., 52.][self.quality as usize];
        let (s, c) = ((cam.fov * 0.5).tan() * (1. + aspect * aspect).sqrt())
            .atan()
            .sin_cos();
        self.visible.clear();
        for patch in &self.meadow {
            let v = patch.center - cam.pos;
            let sq = v.length_squared();
            if sq > (range + patch.radius).powi(2) {
                continue;
            }
            let along = cam.dir.dot(v);
            if along < -patch.radius
                || (sq - along * along).max(0.).sqrt() * c - along * s > patch.radius
            {
                continue;
            }
            // Only upload instances that can contribute to the main camera.
            self.visible
                .extend(patch.seeds.iter().copied().filter(|seed| {
                    let d = Vec3::from(seed.p) - cam.pos;
                    let depth = cam.dir.dot(d);
                    let sq = d.length_squared();
                    sq < range * range
                        && depth > -2.
                        && (sq - depth * depth) * c * c < (depth * s + 2.).powi(2)
                }));
        }
        if self.visible.is_empty() {
            return;
        }
        self.grass.bind();
        mat(self.grass.loc(c"vp"), cam.vp);
        mat(self.grass.loc(c"light"), self.light);
        vec(self.grass.loc(c"eye"), eye);
        vec(self.grass.loc(c"car"), car);
        if wet {
            glUniform4fv(self.grass.loc(c"lamps[0]"), 4, lamps.as_ptr().cast());
        }
        vec(
            self.grass.loc(c"environment"),
            vec4(range, wet as i32 as f32, cam.dir.dot(SUN).max(0.), 0.),
        );
        self.tufts.bind();
        self.tufts.set(&self.visible, true);
        glDrawArraysInstanced(4, 0, 12, self.tufts.count);
        self.draws += 1;
        self.triangles += 4 * self.visible.len();
    }
    unsafe fn draw_map(&mut self, cam: &Camera, aspect: f32, depth: bool, pass: u32) {
        self.map.bind();
        let vertical = (cam.fov * 0.5).tan();
        let limit = (vertical * (1. + aspect * aspect).sqrt()).atan();
        let (s, c) = limit.sin_cos();
        for tile in &self.tiles {
            let delta = tile.center - cam.pos;
            let dist = delta.length();
            if pass == 2 && tile.range < 1000. && (dist > tile.radius + 316. || tile.range < 160.) {
                continue;
            }
            // Only the sea-facing fringe and far peaks can reach the bay mirror.
            if pass == 2 && tile.range < 1000. && tile.center.x < 151. && tile.center.z.abs() < 277.
            {
                continue;
            }
            if pass == 1 && (tile.range < 100. || tile.range > 1000. || dist > tile.radius + 105.) {
                continue;
            }
            if depth {
                if tile.range < 100. || tile.range > 1000. || dist > tile.radius + 118. {
                    continue;
                }
            } else {
                let dot = cam.dir.dot(delta);
                let lateral = (delta.length_squared() - dot * dot).max(0.).sqrt();
                if dist > tile.range + tile.radius
                    || dot < -tile.radius
                    || lateral * c - dot * s > tile.radius
                {
                    continue;
                }
            }
            glDrawArrays(4, tile.begin, tile.count);
            self.draws += 1;
            self.triangles += tile.count as usize / 3;
        }
    }
    pub fn render(&mut self, g: &mut Game, width: i32, height: i32) {
        unsafe {
            if self.tiles.is_empty() {
                let map = if let Some(stored) = g.first_map.take() {
                    stored
                } else {
                    scenery::build(&mut World::new())
                };
                self.map.count = map.count as i32;
                glBindBuffer(0x8892, self.map.vbo);
                glBufferData(0x8892, (map.count * 20) as isize, std::ptr::null(), 0x88e4);
                let mut offset = 0;
                for block in map.blocks {
                    let size = (block.0.len() * 20) as isize;
                    glBufferSubData(0x8892, offset, size, block.0.as_ptr().cast());
                    offset += size;
                }
                self.tiles = map.tiles;
                self.meadow = map.meadow;
            }
            let quality = g.quality;
            let aspect = width as f32 / height as f32;
            let max_h = [540., 810., 1080.][quality as usize] * g.scale;
            let h = (height as f32).min(max_h).round() as i32;
            let w = (h as f32 * aspect).round() as i32;
            self.view.resize(w, h);
            self.res = (w, h);
            let cam = Camera::from(g, aspect);
            let sun = SUN.normalize();
            self.draws = 0;
            self.triangles = 0;
            glEnable(DEPTH);
            glDepthFunc(0x0203);
            glDepthMask(1);
            glDisable(BLEND);
            bind(9, self.foliage);
            if self.quality != quality || self.shadow_pos.distance(cam.pos) > 8. {
                self.quality = quality;
                let size = [512, 1024, 1536][quality as usize];
                self.shadow.resize(size, size);
                self.shadow_pos = cam.pos;
                let focus = cam.pos;
                self.light = Mat4::orthographic_rh_gl(-63., 63., -63., 63., 0.5, 282.)
                    * Mat4::look_at_rh(focus + sun * 139., focus, Vec3::Y);
                self.shadow.begin();
                glClear(0x0100);
                self.depth.bind();
                mat(self.depth.loc(c"light"), self.light);
                self.draw_map(&cam, aspect, true, 0);
            }
            let wet = g.world.wet;
            let reflected = wet && quality > 0;
            // Keep the road and sea reflection planes independent. Inland and Eco
            // use the sky panorama instead of a second off-screen scene.
            let coast_view =
                quality > 0 && (cam.pos.x > 118. || cam.pos.z.abs() > 252.) && cam.pos.y > 0.3;
            if coast_view {
                let div = if quality == 1 { 4 } else { 3 };
                self.bay.resize((w / div).max(1), (h / div).max(1));
            }
            let flip = Mat4::from_scale(vec3(1., -1., 1.));
            let sea_cam = Camera {
                pos: flip.transform_point3(cam.pos),
                dir: flip.transform_vector3(cam.dir),
                vp: cam.vp * flip,
                body: cam.body,
                fov: cam.fov,
            };
            let f = forward(g.car.yaw);
            let l = sun.extend(if quality == 0 { 1. } else { quality as f32 });
            if reflected {
                let div = if quality == 1 { 3 } else { 2 };
                self.mirror.resize((w / div).max(1), (h / div).max(1));
            }
            // Reflect the view about the local road tangent. The approximation
            // fades out before distant terrain diverges too far from that plane.
            let slope = crate::suspension::Suspension::plane(g.car.ride.ground);
            let normal = lift(-f * slope.y - right(f) * slope.z, 1.).normalize();
            let plane = normal.extend(-normal.dot(lift(g.car.pos, slope.x + 0.022)));
            let col = |v: Vec4| v - normal.extend(0.) * (2. * plane.dot(v));
            let mirror_mat =
                Mat4::from_cols(col(Vec4::X), col(Vec4::Y), col(Vec4::Z), col(Vec4::W));
            let mirrored = Camera {
                pos: mirror_mat.transform_point3(cam.pos),
                dir: mirror_mat.transform_vector3(cam.dir),
                vp: cam.vp * mirror_mat,
                body: cam.body,
                fov: cam.fov,
            };
            let mut lamps = [Vec4::ZERO; 4];
            if wet {
                let mut distances = [f32::MAX; 4];
                for &lamp in &g.world.lamps {
                    let d = lamp.distance_squared(cam.pos);
                    let index = distances.partition_point(|&a| a < d);
                    if index < 4 {
                        for j in (index + 1..4).rev() {
                            lamps[j] = lamps[j - 1];
                            distances[j] = distances[j - 1];
                        }
                        lamps[index] = lamp.extend(1.);
                        distances[index] = d;
                    }
                }
            }
            for (i, &t) in self.materials.iter().enumerate() {
                bind(3 + i as u32, t);
            }
            bind(0, self.noise);
            bind(1, self.shadow.depth);
            self.scene.p.bind();
            mat(self.scene.light, self.light);
            mat(self.scene.p.loc(c"mirroredVP"), mirrored.vp);
            vec(self.scene.p.loc(c"clipPlane"), plane);
            glUniform4fv(self.scene.p.loc(c"lamps[0]"), 4, lamps.as_ptr().cast());
            vec(self.scene.sun, l);
            let car = vec4(g.car.pos.x, g.car.pos.y, f.x, f.y);
            vec(self.scene.car, car);
            for pass in [2, 1, 0] {
                if (pass == 2 && !coast_view) || (pass == 1 && !reflected) {
                    continue;
                }
                let reflection = pass != 0;
                let camera = if pass == 2 {
                    self.bay.begin();
                    &sea_cam
                } else if reflection {
                    self.mirror.begin();
                    &mirrored
                } else {
                    self.view.begin();
                    &cam
                };
                bind(
                    2,
                    if reflected && !reflection {
                        self.mirror.color
                    } else {
                        self.noise
                    },
                );
                glClear(0x4100);
                self.scene.p.bind();
                let eye = camera.pos.extend(g.clock);
                let dyns = vec4(
                    g.car.brake.max(g.input.hand as i32 as f32),
                    wet as i32 as f32,
                    reflected as i32 as f32,
                    pass as f32,
                );
                mat(self.scene.vp, camera.vp);
                vec(self.scene.eye, eye);
                vec(self.scene.dyns, dyns);
                if pass != 2 {
                    mat(self.scene.model, cam.body);
                    let shell = if pass == 0 && g.camera == 2 { &self.bonnet } else { &self.body };
                    shell.all();
                    self.triangles += shell.count as usize / 3;
                    self.draws += 1;
                    for (i, (x, y)) in AXLES.iter().copied().enumerate() {
                        let steer = -g.car.wheel_steer(i);
                        let height = g.car.ride.wheel_bottom(i) + 0.028 + RADIUS;
                        let hub = Mat4::from_translation(lift(g.car.pos, height))
                            * Mat4::from_rotation_y(-g.car.yaw)
                            * Mat4::from_translation(vec3(x, 0., -y))
                            * Mat4::from_rotation_z(g.car.ride.roll.atan() * 0.60)
                            * Mat4::from_rotation_y(steer);
                        let mirror = Mat4::from_scale(vec3(x.signum(), 1., 1.));
                        mat(self.scene.model, hub * Mat4::from_rotation_x(-g.car.wheels[i].angle) * mirror);
                        self.tire.all();
                        // Brake calipers steer with the wheel carrier, but do not roll.
                        mat(self.scene.model, hub * mirror);
                        self.caliper.all();
                        self.triangles += (self.tire.count + self.caliper.count) as usize / 3;
                        self.draws += 2;
                    }
                }
                mat(self.scene.model, Mat4::IDENTITY);

                self.draw_map(camera, aspect, false, pass);
                if pass == 0 {
                    self.draw_grass(camera, aspect, eye, wet, car, &lamps);
                }
                self.sky.bind();
                mat(self.sky.loc(c"inv_vp"), camera.vp.inverse());
                vec(self.sky.loc(c"eye"), eye);
                vec(self.sky.loc(c"sun"), l);
                vec(self.sky.loc(c"dynamics"), dyns);
                glBindVertexArray(self.empty);
                glDrawArrays(4, 0, 3);
            }
            self.sea.draw(
                &g.world,
                cam.vp,
                cam.pos.extend(g.clock),
                l,
                coast_view.then_some(self.bay.color),
            );
            self.draws += 1;
            self.triangles += self.sea.mesh_count() / 3;
            g.effects.mesh(cam.dir);
            if !g.effects.mesh.0.is_empty() {
                bind(0, self.noise);
                bind(1, self.shadow.depth);
                self.scene.p.bind();
                glDepthMask(0);
                glEnable(BLEND);
                glBlendFunc(0x0302, 0x0303);
                self.fx.set(&g.effects.mesh.0, true);
                self.fx.all();
                glDisable(BLEND);
                glDepthMask(1);
            }
            glDisable(DEPTH);
            glBindFramebuffer(FB, 0);
            glViewport(0, 0, width, height);
            self.post.bind();
            bind(0, self.view.color);
            glBindVertexArray(self.empty);
            vec(
                self.post.loc(c"speedFX"),
                vec4(g.motion.speed, g.motion.lean, g.view_pitch, 0.),
            );
            let spot = cam.vp * sun.extend(0.);
            let sun_uv = vec2(spot.x, spot.y) / spot.w.max(0.001) * 0.5 + 0.5;
            let visible = smooth((spot.w - 0.42) * 4.)
                * smooth((1.08 - sun_uv.x) * 6.)
                * smooth((sun_uv.x + 0.08) * 6.)
                * smooth((1.07 - sun_uv.y) * 5.);
            vec(
                self.post.loc(c"glow"),
                vec4(sun_uv.x, sun_uv.y, visible, wet as i32 as f32),
            );
            vec(
                self.post.loc(c"viewport"),
                vec4(1. / w as f32, 1. / h as f32, aspect, quality as f32),
            );
            glDrawArrays(4, 0, 3);
            if g.camera == 2 {
                self.cabin.bind();
                vec(
                    self.cabin.loc(c"dash"),
                    vec4(
                        aspect,
                        g.car.steer * 4.45,
                        g.car.rpm / 8400.,
                        wet as i32 as f32,
                    ),
                );
                vec(
                    self.cabin.loc(c"head"),
                    vec4(
                        g.motion.accel.x,
                        g.motion.accel.y,
                        g.orbit.clamp(-1.12, 1.12),
                        g.look_up,
                    ),
                );
                glDrawArrays(4, 0, 3);
            }
            let mut hud = std::mem::take(&mut g.hud);
            hud.draw(g, self.res);
            self.ui.bind();
            glEnable(BLEND);
            glBlendFunc(0x0302, 0x0303);
            bind(0, self.atlas);
            vec(
                self.ui.loc(c"screen"),
                Vec4::new(2. / g.layout.x, -2. / g.layout.y, 0., 0.),
            );
            self.hud.set(&hud.0, true);
            self.hud.all();
            g.hud = hud;
            glDisable(BLEND);
        }
    }
}
