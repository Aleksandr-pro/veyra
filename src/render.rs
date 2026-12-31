use crate::{huracan, gl::*, mesh::*, physics::*, road::*, scenery, Game};
use crate::indexed::{self,DrawTile};
use crate::visibility::{Bvh,Frustum,Visibility};
use glam::{vec2, vec3, vec4, Mat4, Vec3, Vec4, Vec3Swizzles};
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
    cockpit_light: i32,
    light: i32,
}
impl WorldProgram {
    unsafe fn new() -> Self {Self::new_material(None)}
    unsafe fn new_material(material:Option<i32>)->Self {
        Self::from_source(material,include_str!("../shaders/world_summer.frag"),false)
    }
    unsafe fn new_winter_material(material:Option<i32>)->Self {
        Self::from_source(material,include_str!("../shaders/world.frag"),false)
    }
    unsafe fn solid(winter:bool)->Self {
        Self::from_source(None,if winter{include_str!("../shaders/world.frag")}else{include_str!("../shaders/world_summer.frag")},true)
    }
    unsafe fn balanced_dry(material:i32)->Self{
        let original=include_str!("../shaders/world_summer.frag");
        let mut src=original.to_owned();
        for (a,b) in [("bool wet=dynamics.y>.5;","const bool wet=false;"),
                      ("uniform int terrainQuality;","const int terrainQuality=1;"),
                      ("if(sun.w>1.5)","if(false)"),
                      ("dist>86.||sun.w<.5","dist>86.")]{assert!(src.contains(a));src=src.replace(a,b);}
        Self::from_source(Some(material),&src,false)
    }
    unsafe fn from_source(material:Option<i32>,original:&str,solid:bool)->Self {
        // Compile the exact same shader math with a constant material ID.
        // These are main-view-only opaque terrain variants. Constant-folding
        // removes the unrelated vehicle/foliage/architecture shader paths and
        // all clip/discard operations, enabling normal early depth testing.
        let variant=(material.is_some()||solid).then(||{
            let mut src=if let Some(m)=material { original.replace(" int m=materialId;",&format!(" const int m={m};")) } else { original.to_owned() };
            let a=src.find(" bool mirrored=dynamics.w>.5;").expect("world shader mirror block");
            let b=src.find(" bool panel=").expect("world shader panel block");
            src.replace_range(a..b," const bool mirrored=false;\n");
            if solid {
                for statement in [
                    "if(mask.r<.46-.18*smoothstep(26.,142.,dist))discard;",
                    "if(border>(.25+leaf*.97))discard;",
                    "if(bar>.103 && abs(panelUV.y)<.82)discard;",
                ] {
                    assert!(src.contains(statement));
                    src=src.replace(statement,"");
                }
                assert!(!src.contains("discard;"),"opaque shader has an unclassified discard");
            }
            src
        });
        let vertex=include_str!("../shaders/world.vert");
        let static_vertex=material.filter(|_| cfg!(feature="material-streams")).filter(|m|!matches!(m,20|32..=35|200..=205)).map(|_|{
            let a=vertex.find(" float boatMat=").unwrap();
            let b=vertex.find(" gl_Position=").unwrap();
            let mut result=vertex.to_owned();
            result.replace_range(a..b," float m=color.a*255.; materialId=int(m+.5);\n");
            result
        });
        let p=Program::new(static_vertex.as_deref().unwrap_or(vertex),variant.as_deref().unwrap_or(original));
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
        for (name,unit) in [(c"earthColor",10),(c"earthNrm",11),(c"ruralColor",12),(c"ruralNrm",13)]{p.sampler(name,unit);}
        p.sampler(c"earthRelief",14);
        p.sampler(c"winterPanorama",15);
        Self {
            vp: p.loc(c"vp"),
            model: p.loc(c"model"),
            eye: p.loc(c"eye"),
            sun: p.loc(c"sun"),
            car: p.loc(c"car"),
            dyns: p.loc(c"dynamics"),
            cockpit_light: p.loc(c"cockpitLight"),
            light: p.loc(c"light"),
            p,
        }
    }
}
pub struct Renderer {
    metro:crate::meridian::render::Metro,
    pub metro_gpu_bytes:usize,
    #[cfg(not(target_arch = "wasm32"))]
    pub stream_us: u32,
    scene: WorldProgram,
    road_scene:WorldProgram,
    ground_scene:WorldProgram,
    winter_scene:WorldProgram,
    solid_scene:Option<WorldProgram>,
    material_streams:Option<[WorldProgram;10]>,
    balanced_dry:Option<[WorldProgram;4]>,
    dry_fast:bool,
    material_urban:bool,
    winter_streams:Option<[WorldProgram;10]>,
    seasonal_solid:Option<WorldProgram>,
    seasonal:[WorldProgram;3],
    winter_active:bool,
    other_sky:Program,
    sky: Program,
    post: Program,
    winter_post: Program,
    winter_ao: Program,
    ao_target: Target,
    ui: Program,
    depth: Program,
    depth_solid:Program,
    map: WorldIndexed,
    garage_doors:Buffer,
    garage_door_draw:f32,
    garage_door_shadow:f32,
    glass_shader:Program,
    garage_glass:[Buffer;2],
    glass_reflection:Target,
    glass_reflection_vp:Mat4,
    glass_reflection_side:Option<usize>,
    glass_reflection_pos:Vec3,
    glass_reflection_dir:Vec3,
    glass_reflection_clock:f32,
    glass_reflection_wet:bool,
    pub glass_reflections:u32,
    suv_gpu:Option<crate::suv::Gpu>,
    parked_shadow_model:Option<Vehicle>,
    body: IndexedBuffer,
    cockpit: IndexedBuffer,
    steering: IndexedBuffer,
    tire: IndexedBuffer,
    caliper: IndexedBuffer,
    hud: Buffer,
    fx: Buffer,
    empty: u32,
    tiles: Vec<DrawTile>,
    micro_chunks:Vec<indexed::MicroChunk>,
    tile_bvh:Bvh,
    tile_candidates:Vec<usize>,
    map_commands:Vec<(usize,usize,u8)>,
    road_ranges:Vec<(usize,usize,u8)>,
    road_commands:Vec<(usize,usize,u8)>,
    road_depth:Option<Program>,
    map_order:Vec<(usize,usize,u8,u16)>,
    pub bvh_nodes:usize,
    pub bvh_rejected_tiles:usize,
    meadow_grid:std::collections::HashMap<(i32,i32),Vec<usize>>,
    meadow_candidates:Vec<usize>,
    meadow_radius:f32,
    pub map_source_vertices:usize,
    pub map_unique_vertices:usize,
    pub map_gpu_bytes:usize,
    pub map_chunks:usize,
    pub visible_chunks:usize,
    pub culled_chunks:usize,
    pub map_triangles:usize,
    pub water_triangles:usize,
    noise: u32,
    materials: [u32; 6],
    winter_env:u32,
    winter_sky:u32,
    earth_materials:[u32;3],
    rural_materials:[u32;2],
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
    pub driver_stats:DriverStats,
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
        let base = lift(car.pos, car.ride.height + 0.028);
        // The suspension still controls the displayed body; the horizon and
        // driver's gaze have their own much smaller, damped inertial response.
        let body = Mat4::from_translation(base)
            * Mat4::from_rotation_y(-car.yaw)
            * Mat4::from_rotation_x(pitch)
            * Mat4::from_rotation_z(roll)
            * Mat4::from_translation(vec3(0.,0.,-car.model.body_offset()));
        let m = &g.motion;
        let seated = g.camera == 2;
        let first = seated || g.camera == 3;
        let a = m.accel;
        let (pos, target, bank, fov, near) = if first {
            let orbit = g.orbit.clamp(-1.12, 1.12);
            let manual = smooth(orbit.abs() / 0.57);
            let local = if seated {
                // Real driver eye inside the new cockpit; even at full
                // braking/steering, it stays below the 1.15 m roof and away
                // from the glass and steering wheel. Tiny local vibration
                // does not throw the eye through the roof/pillars.
                vec3(
                    (-0.358 - a.x * 0.032 + m.shake.x * 0.22).clamp(-0.40, -0.31),
                    (0.945 - a.y * 0.015 + m.shake.y * 0.18).clamp(0.920, 0.970),
                    (-0.285 + a.y * 0.039).clamp(-0.340, -0.230),
                )
            } else {
                if car.model.is_x6(){vec3(-a.x*0.016,1.64-a.y*0.012+m.shake.y*0.30,-0.95)}else{vec3(-a.x * 0.016, 1.135 - a.y * 0.012 + m.shake.y * 0.30, -0.78)}
            };
            let pos = body.transform_point3(local);
            let lead = m.turn * (1. - manual * 0.78);
            let yaw = car.yaw + orbit + lead + car.slide.clamp(-0.75, 0.75) * 0.115;
            // Follow grade, not body roll/instant suspension spikes. A small
            // acceleration pitch and shift nod give speed/weight sensation.
            let gaze_pitch = (g.view_pitch * 0.91 + g.look_up - if seated { 0.15 } else { 0.065 }
                + a.y * 0.035 - m.shift * 0.011).clamp(-0.46, 0.51);
            let target = pos + lift(forward(yaw), gaze_pitch.tan());
            let bank = roll * 0.13 - a.x * 0.029;
            let fov = if seated { 58. + m.speed * 8. } else { 61. + m.speed * 10. };
            (pos, target, bank, fov, if seated { 0.042 } else { 0.075 })
        } else {
            let (pos, target, fov) = m.chase_view(car, &g.world, g.camera,
                g.view_yaw, g.view_pitch, g.orbit, g.look_up);
            (pos, target, -a.x * 0.017, fov, 0.102)
        };
        let dir = (target - pos).normalize_or_zero();
        // Roll around the actual viewing axis (not the chassis while
        // orbiting). Keep a stable horizon even on steep off-camber roads.
        let right = dir.cross(Vec3::Y).normalize_or_zero();
        let up = (Vec3::Y + right * bank.clamp(-0.048, 0.048)).normalize();
        // Preserve a useful horizontal angle on smaller viewports without
        // allowing an extreme vertical fish-eye. fov is the vertical angle.
        let aspect = aspect.clamp(0.40, 4.);
        let horizon = fov.to_radians().max(2. * (0.684 / aspect).atan())
            .min(98_f32.to_radians());
        let vp = Mat4::perspective_rh_gl(horizon, aspect, near, 2400.)
            * Mat4::look_at_rh(pos, target, up);
        Self { pos, dir, vp, body, fov: horizon }
    }
}
#[cfg(test)]
mod camera_tests {
    use super::*;
    #[test]
    fn driver_eye_and_projection_remain_inside_the_real_cabin() {
        let mut g = Game::new();
        g.camera = 2;
        // Full combined braking/cornering and maximum residual vibration.
        g.motion.accel = vec2(0.8, -0.6);
        g.motion.shake = vec2(0.038, -0.036);
        g.car.ride.pitch = -0.12;
        g.car.ride.roll = 0.10;
        let cam = Camera::from(&g, 2.);
        let eye = cam.body.inverse().transform_point3(cam.pos);
        assert!((-0.42..=-0.22).contains(&eye.x));
        assert!((0.919..=0.971).contains(&eye.y));
        assert!((-0.341..=-0.229).contains(&eye.z));
        // The close near plane allows actual 3-D wheel/dashboard geometry
        // just in front of the driver's eyes, without clipping it wholesale.
        let projected = cam.vp.project_point3(cam.pos + cam.dir * 0.065);
        assert!(projected.is_finite() && projected.z > -1. && projected.z < 1.);
        let before = cam.dir;
        g.orbit = 0.8;
        let after = Camera::from(&g, 2.).dir;
        assert!(before.dot(after) < 0.82); // manual look is still authoritative
    }

    #[test]
    fn all_four_views_have_finite_matrices_and_smooth_speed_fov_range() {
        let mut g = Game::new();
        for view in 0..4 {
            g.camera = view;
            g.motion.speed = 0.;
            let slow = Camera::from(&g, 2.).fov;
            g.motion.speed = 1.;
            let quick = Camera::from(&g, 2.).fov;
            assert!((quick - slow).to_degrees() >= 7.9);
            for aspect in [0.45, 1., 2., 3.] {
                let c = Camera::from(&g, aspect);
                assert!(c.pos.is_finite() && c.dir.is_finite() && c.vp.is_finite());
                assert!((c.dir.length() - 1.).abs() < 0.001);
                assert!(c.fov.to_degrees() <= 98.01);
            }
        }
    }
}

impl Default for Renderer {
    fn default() -> Self {
        Self::new()
    }
}

fn fixed_vehicle_pose(model:Vehicle,p:glam::Vec2)->(Mat4,[Mat4;4]){
    let yaw=std::f32::consts::FRAC_PI_2;let level=crate::garage::floor()+0.028;
    let rot=Mat4::from_rotation_y(-yaw);
    let body=Mat4::from_translation(lift(p,level))*rot*Mat4::from_translation(vec3(0.,0.,-model.body_offset()));
    let hubs=std::array::from_fn(|i|{
        let(x,y)=model.axles()[i];
        Mat4::from_translation(lift(p,level+model.visual_radius(i)))*rot*Mat4::from_translation(vec3(x,0.,-y))
    });
    (body,hubs)
}
fn driving_hubs(c:&Car)->[Mat4;4]{
    std::array::from_fn(|i|{
        let (x,y)=c.model.axles()[i];
        let height=c.ride.wheel_bottom(i)+0.028+c.model.visual_radius(i);
        Mat4::from_translation(lift(c.pos,height))*Mat4::from_rotation_y(-c.yaw)*
         Mat4::from_translation(vec3(x,0.,-y))*Mat4::from_rotation_z(c.ride.roll.atan()*0.60)*
         Mat4::from_rotation_y(-c.wheel_steer(i))
    })
}
impl Renderer {
    pub fn static_index_savings(&self)->usize{
        [&self.body,&self.cockpit,&self.steering,&self.tire,&self.caliper].iter()
            .map(|b|b.index_savings()).sum::<usize>()+self.sea.index_savings()
    }
    // Render resources are owned by one EGL/WebGL context and reclaimed with that context.
    pub fn new() -> Self {
        unsafe {
            reset_driver_cache();
            let scene = WorldProgram::new();
            let road_scene=WorldProgram::new_material(Some(40));
            // IDs 2, 90 and 91 share the exact same natural-ground path.
            let ground_scene=WorldProgram::new_material(Some(90));
            let winter_scene=WorldProgram::new_winter_material(Some(100));
            let seasonal=[WorldProgram::new_winter_material(None),WorldProgram::new_winter_material(Some(40)),WorldProgram::new_winter_material(Some(90))];
            let glass_shader=Program::new(include_str!("../shaders/world.vert"),include_str!("../shaders/garage_glass.frag"));
            glass_shader.sampler(c"grain",0);
            glass_shader.sampler(c"panorama",6);
            glass_shader.sampler(c"windowMirror",14);
            let garage_glass=std::array::from_fn(|side|{
                let mut b=Buffer::new(false);b.set(&crate::garage::glass(side).0,false);b
            });
            let sky = Program::new(TRI, include_str!("../shaders/sky_summer.frag"));
            sky.sampler(c"panorama", 6);
            let other_sky=Program::new(TRI,include_str!("../shaders/sky.frag"));other_sky.sampler(c"panorama",6);other_sky.sampler(c"winterPanorama",15);other_sky.sampler(c"winterSky",14);
            let post = Program::new(TRI, include_str!("../shaders/present.frag"));
            post.sampler(c"scene", 0);
            let winter_post=Program::new(TRI,include_str!("../shaders/present_winter.frag"));
            winter_post.sampler(c"scene",0);winter_post.sampler(c"ambientOcclusion",1);winter_post.sampler(c"sceneDepth",2);
            let winter_ao=Program::new(TRI,include_str!("../shaders/winter_ao.frag"));
            winter_ao.sampler(c"sceneDepth",0);
            let ui = Program::new(
                include_str!("../shaders/hud.vert"),
                include_str!("../shaders/hud.frag"),
            );
            ui.sampler(c"atlas", 0);
            ui.sampler(c"scenePreview", 1);
            let depth = Program::new(
                include_str!("../shaders/depth.vert"),
                include_str!("../shaders/depth.frag"),
            );
            depth.sampler(c"foliage", 9);
            depth.sampler(c"canopyAtlas", 15);
            let depth_solid=Program::new("#version 300 es\nlayout(location=0) in vec3 pos;uniform mat4 light;void main(){gl_Position=light*vec4(pos,1.);}","#version 300 es\nprecision highp float;void main(){}");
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
            let body=IndexedBuffer::from_vertices(&huracan::body().0);
            // Same authored car geometry. Indexed buffers avoid re-transforming
            // identical vertices, including the repeated four wheel draws.
            let cockpit=IndexedBuffer::from_vertices(&huracan::cockpit().0);
            let steering=IndexedBuffer::from_vertices(&huracan::steering_wheel().0);
            let tire=IndexedBuffer::from_vertices(&huracan::wheel().0);
            let caliper=IndexedBuffer::from_vertices(&huracan::caliper().0);
            Self {
                metro:crate::meridian::render::Metro::new(),metro_gpu_bytes:0,
                #[cfg(not(target_arch = "wasm32"))]
                stream_us: 0,
                scene,road_scene,ground_scene,winter_scene,solid_scene:cfg!(any(feature="opaque-early-z",feature="material-streams")).then(||WorldProgram::solid(false)),seasonal_solid:cfg!(any(feature="opaque-early-z",feature="material-streams")).then(||WorldProgram::solid(true)),seasonal,winter_active:false,other_sky,
                balanced_dry:cfg!(feature="dry-material-fast").then(||[40,90,1,13].map(|id|WorldProgram::balanced_dry(id))),dry_fast:false,material_urban:false,
                material_streams:cfg!(feature="material-streams").then(||[1,13,10,206,207,0,9,36,17,55].map(|id|WorldProgram::new_material(Some(id)))),
                winter_streams:cfg!(feature="material-streams").then(||[1,13,10,206,207,0,9,36,17,55].map(|id|WorldProgram::new_winter_material(Some(id)))) ,
                sky,
                post,winter_post,winter_ao,
                // The AO depth attachment is required for strict image parity on
                // tested drivers, even with depth testing disabled.
                ao_target:Target::new(false),
                ui,
                depth,depth_solid,
                map: WorldIndexed::new(),
                garage_doors:Buffer::new(false),
                garage_door_draw:-1.,
                garage_door_shadow:-1.,
                glass_shader,
                garage_glass,
                glass_reflection:Target::new(false),
                glass_reflection_vp:Mat4::IDENTITY,
                glass_reflection_side:None,
                glass_reflection_pos:Vec3::splat(1e5),
                glass_reflection_dir:Vec3::ZERO,
                glass_reflection_clock:-100.,
                glass_reflection_wet:false,
                glass_reflections:0,
                suv_gpu:None,parked_shadow_model:None,
                body,
                cockpit,
                steering,
                tire,
                caliper,
                hud: Buffer::new(true),
                fx: Buffer::new(false),
                empty,
                tiles: vec![],micro_chunks:Vec::new(),
                tile_bvh:Bvh::default(),tile_candidates:vec![],map_commands:vec![],road_commands:vec![],road_ranges:vec![],
                road_depth:(cfg!(feature="road-depth-prepass")&&!cfg!(feature="material-streams")).then(||Program::new(include_str!("../shaders/world.vert"),"#version 300 es\nprecision highp float;void main(){}")),
                map_order:vec![],bvh_nodes:0,bvh_rejected_tiles:0,
                meadow_grid:std::collections::HashMap::new(),
                meadow_candidates:vec![],
                meadow_radius:0.,
                map_source_vertices:0,map_unique_vertices:0,map_gpu_bytes:0,map_chunks:0,
                visible_chunks:0,culled_chunks:0,map_triangles:0,water_triangles:0,
                noise,
                materials: crate::materials::upload(),
                winter_env:crate::materials::upload_winter_env(),
                winter_sky:crate::materials::upload_winter_sky(),
                earth_materials:crate::materials::upload_earth(),
                rural_materials:crate::materials::upload_rural(),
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
                driver_stats:DriverStats::default(),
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
        // Index 16m meadow patches by location: visit only nearby buckets,
        // in original order so alpha-test/depth behavior remains the same.
        self.meadow_candidates.clear();
        let origin=cam.pos.xz();let r=range+self.meadow_radius;
        let lo=((origin-glam::Vec2::splat(r))/16.).floor().as_ivec2();
        let hi=((origin+glam::Vec2::splat(r))/16.).floor().as_ivec2();
        for z in lo.y..=hi.y {for x in lo.x..=hi.x {
            if let Some(indices)=self.meadow_grid.get(&(x,z)){self.meadow_candidates.extend(indices);}
        }}
        self.meadow_candidates.sort_unstable();
        let frustum=Frustum::from_matrix(cam.vp);
        for &index in &self.meadow_candidates {
            let patch=&self.meadow[index];
            if !frustum.sphere(patch.center,patch.radius+1.){continue;}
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
                        && frustum.sphere(Vec3::from(seed.p),2.8)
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
    fn map_program(&self,class:u8)->&Program{
        if self.dry_fast {
            if let Some(i)=match class{1=>Some(0),2=>Some(1),7=>Some(2),8=>Some(3),_=>None} {
                return &self.balanced_dry.as_ref().unwrap()[i].p;
            }
        }
        match class {1=>&self.road_scene.p,2=>&self.ground_scene.p,5=>&self.winter_scene.p,6|17=>&self.solid_scene.as_ref().unwrap().p,7..=16=>&self.material_streams.as_ref().unwrap()[(class-7) as usize].p,3=>&self.depth_solid,4=>&self.depth,_=>&self.scene.p}
    }
    unsafe fn setup_terrain_programs(&self,camera:&Camera,eye:Vec4,sun:Vec4,car:Vec4,dyns:Vec4,lamps:&[Vec4;4],mirror:Mat4,garage:Vec4,quarry:Vec4,weather:Vec4,urban_light:Vec4){
        for p in [&self.road_scene,&self.ground_scene,&self.winter_scene].into_iter().chain(self.solid_scene.iter()).chain(self.material_streams.iter().flatten()).chain(self.balanced_dry.iter().flatten()){
            p.p.bind();mat(p.vp,camera.vp);mat(p.model,Mat4::IDENTITY);
            vec(p.eye,eye);vec(p.sun,sun);vec(p.car,car);vec(p.dyns,dyns);vec(p.cockpit_light,Vec4::ZERO);
            mat(p.light,self.light);mat(p.p.loc(c"mirroredVP"),mirror);
            glUniform1i(p.p.loc(c"terrainQuality"),self.quality);
            glUniform4fv(p.p.loc(c"lamps[0]"),4,lamps.as_ptr().cast());
            vec(p.p.loc(c"garageInfo"),garage);vec(p.p.loc(c"quarryInfo"),quarry);
            vec(p.p.loc(c"vehicleDirt"),Vec4::ZERO);vec(p.p.loc(c"winterWeather"),weather);
            let original_generic=self.solid_scene.as_ref().is_some_and(|q|std::ptr::eq(p,q))
                ||self.material_streams.iter().flatten().any(|q|std::ptr::eq(p,q))
                ||self.balanced_dry.as_ref().is_some_and(|q|q[2..].iter().any(|x|std::ptr::eq(p,x)));
            if original_generic{vec(p.p.loc(c"urbanLight"),urban_light);}
        }
        self.scene.p.bind();
    }
    fn parent_visible(tile:&DrawTile,cam:&Camera,quality:usize,s:f32,c:f32,depth:bool,pass:u32)->bool {
            let parent=&tile.legacy;
            // Preserve the existing ranges, LOD cutovers and sea/garage
            // reflection rules; tighten only actual visibility within them.
            if parent.lod!=0 {
                let distance=parent.lod_center.distance(cam.pos.xz());
                if parent.lod>=7{
                    let chosen=if parent.lod>=11{
                        if distance<[150.,195.,240.][quality]{11}else{12}
                    }else if distance<[82.,108.,142.][quality]{7}else if distance<[150.,195.,240.][quality]{9}else{8};
                    if parent.lod!=chosen{return false;}
                }else{
                    let near=distance<[92.,128.,164.][quality];
                    if matches!(parent.lod,1|3)!=near{return false;}
                }
            }
            let delta=parent.center-cam.pos;let dist=delta.length();
            if parent.center.x>500.&&parent.range==152.&&dist>[86.,122.,152.][quality]+parent.radius{return false;}
            if pass==3&&parent.range<1000.&&(dist>parent.radius+132.||parent.range<160.){return false;}
            if pass==2&&parent.range<1000.&&(dist>parent.radius+316.||parent.range<160.){return false;}
            if pass==2&&parent.range<1000.&&parent.center.x<151.&&parent.center.z.abs()<277.{return false;}
            if pass==1&&(parent.range<100.||parent.range>1000.||dist>parent.radius+105.){return false;}
            if depth {
                if parent.range<100.||parent.range>1000.||dist>parent.radius+118.{return false;}
            }else{
                let dot=cam.dir.dot(delta);let lateral=(delta.length_squared()-dot*dot).max(0.).sqrt();
                if dist>parent.range+parent.radius||dot< -parent.radius||lateral*c-dot*s>parent.radius{return false;}
            }
        true
    }
    unsafe fn draw_map(&mut self, cam: &Camera, aspect: f32, depth: bool, pass: u32, clip:Vec4) {
        let mut bound_page=None;
        // A shadow caster out of camera view can still cast a visible shadow.
        // Each pass has its own exact view/projection or light matrix.
        let frustum=Frustum::from_matrix(if depth{self.light}else{cam.vp});
        let vertical=(cam.fov*0.5).tan();
        let (s,c)=(vertical*(1.+aspect*aspect).sqrt()).atan().sin_cos();
        let quality=self.quality.clamp(0,2)as usize;
        let mut run:Option<(usize,usize,u8)>=None;
        self.map_commands.clear();self.road_commands.clear();
        self.map_order.clear();
        let mut draws=0usize;let mut tris=0usize;
        let mut visible=0usize;let mut culled=0usize;
        let (visited,rejected)=self.tile_bvh.query(frustum,&mut self.tile_candidates);
        self.bvh_nodes+=visited;self.bvh_rejected_tiles+=rejected;
        for &id in &self.tile_candidates {
            let tile=&self.tiles[id];
            if !Self::parent_visible(tile,cam,quality,s,c,depth,pass){continue;}
            let Some(tile_mask) = frustum.mask(tile.bounds, 63) else {
                culled += tile.chunks.len();
                continue;
            };
            let parent_class=if depth {if tile.shadow_cutout{4}else{3}}
                else if pass==0{if tile.terrain_class==0&&!tile.color_cutout&&self.solid_scene.is_some() {6}else{tile.terrain_class}}else{0};
            let mut emit = |offset: usize, size: usize, class:u8, bucket:u16| {
                visible += 1;
                tris += size / 3;
                if cfg!(feature="front-to-back")&&self.material_streams.is_some()&&!depth&&pass==0{
                    self.map_order.push((offset,size,class,bucket));return;
                }
                if let Some((first, count, old_class)) = run {
                    if first + count == offset && class == old_class {
                        run = Some((first, count + size, class));
                        return;
                    }
                    self.map_commands.push((first, count, old_class));
                }
                run = Some((offset, size, class));
            };
            let clipped = |b: crate::visibility::Bounds, wet: bool| match pass {
                1 => !wet || b.projection(clip).1 < 0.003,
                2 => b.hi.y < 0.,
                3 => b.projection(clip).1 < 0.012,
                _ => false,
            };
            for chunk in &tile.chunks {
                let bucket=if cfg!(feature="front-to-back"){(chunk.bounds.distance_squared(cam.pos).sqrt()/32.).min(65535.) as u16}else{0};
                let class=if self.material_streams.is_some()&&!depth&&pass==0 {
                    if self.material_urban&&matches!(chunk.terrain_class,1|2|5)&&chunk.terrain_class!=parent_class {
                        // Original mixed parent used generic urban tint;
                        // retain that path rather than invent a material.
                        0
                    }else{chunk.terrain_class}
                }else{parent_class};
                let Some(mask) = frustum.mask(chunk.bounds, tile_mask) else {
                    culled += 1;
                    continue;
                };
                if clipped(chunk.bounds, chunk.reflects_wet) { culled += 1; continue; }
                if self.road_depth.is_some()&&!depth&&pass==0 {
                    self.road_commands.extend_from_slice(&self.road_ranges[chunk.road_first..chunk.road_first+chunk.road_count]);
                }
                let clip_boundary = match pass {
                    1 => true,
                    2 => chunk.bounds.lo.y < 0.,
                    3 => chunk.bounds.projection(clip).0 < 0.012,
                    _ => false,
                };
                if chunk.sub_count > 0 && (mask != 0 || clip_boundary) {
                    for c in &self.micro_chunks[chunk.sub_first..chunk.sub_first+chunk.sub_count] {
                        if frustum.mask(c.bounds,mask).is_none() || clipped(c.bounds,c.reflects_wet) {
                            culled += 1;
                        } else {
                            emit(c.first as usize,c.count as usize,class,bucket);
                        }
                    }
                } else { emit(chunk.first,chunk.count,class,bucket); }
            }
        }
        if let Some(command)=run{self.map_commands.push(command);}
        // Group identical shader variants while preserving order inside each
        // family. Only the opaque main map uses this path; shadow/reflections
        // retain their existing command ordering.
        if self.material_streams.is_some() {
            if !self.map_order.is_empty(){
                // Keep pipeline state and draw locality within coarse depth
                // bands, but submit nearby opaque geometry before far layers.
                self.map_order.sort_unstable_by_key(|&(first,_,class,bucket)| {
                    // Road surface and paint are nearer than the terrain
                    // underneath. Shade them first, so expensive terrain
                    // PBR fragments covered by asphalt fail depth before
                    // shading. Within a depth band, maintain one pipeline.
                    let priority=match class{7=>0,8=>1,1=>2,17=>19,2|5=>20,0=>21,_=>class+2};
                    (priority,bucket,first)
                });
                self.map_commands.extend(self.map_order.iter().map(|&(first,count,class,_)|(first,count,class)));
            }else{self.map_commands.sort_by_key(|r|(r.2,r.0));}
            // Merge adjacent intervals now that the material-major stream
            // is in GPU address order. On GLES drivers without multidraw
            // this still reduces individual draw submissions.
            let mut write=0;
            for read in 0..self.map_commands.len(){
                let cur=self.map_commands[read];
                if write>0 && self.map_commands[write-1].2==cur.2 &&
                    self.map_commands[write-1].0+self.map_commands[write-1].1==cur.0 {
                    self.map_commands[write-1].1+=cur.1;
                } else {self.map_commands[write]=cur;write+=1;}
            }
            self.map_commands.truncate(write);
        }
        #[cfg(not(target_arch="wasm32"))]
        if let Some(prepass)=&self.road_depth {
            if !self.road_commands.is_empty() {
                prepass.bind();mat(prepass.loc(c"vp"),cam.vp);
                mat(prepass.loc(c"model"),Mat4::IDENTITY);
                // Only existing opaque road triangles. The original shader
                // has no discard/animation for IDs 1,13,40 in the main pass.
                // Same draw order for all color writes, no replacement mesh.
                glColorMask(0,0,0,0);
                tris+=self.road_commands.iter().map(|r|r.1/3).sum::<usize>();
                draws+=self.map.ranges(&self.road_commands,&mut bound_page);
                glColorMask(1,1,1,1);
            }
        }
        let mut start=0;
        while start<self.map_commands.len(){
            let class=self.map_commands[start].2;
            let end=start+1+self.map_commands[start+1..].iter().take_while(|r|r.2==class).count();
            self.map_program(class).bind();
            draws+=self.map.ranges(&self.map_commands[start..end],&mut bound_page);
            start=end;
        }
        // Subsequent door/particle calls still expect the original program.
        if depth{self.depth.bind();}else{self.scene.p.bind();}
        self.draws+=draws;self.triangles+=tris;self.map_triangles+=tris;
        self.visible_chunks+=visible;self.culled_chunks+=culled;
    }
    // Glass blends over the actual world/room behind each pane, using the
    // opaque depth buffer. Draw the further facade first; never put panes in
    // depth or shadow passes (the windows are physically open to daylight).
    unsafe fn draw_glass(&mut self,camera:&Camera,eye:Vec4,sun:Vec4,wet:bool,local:Option<usize>){
        let center=lift(crate::garage::CENTER,crate::garage::floor()+2.7);
        if camera.pos.distance(center)>160.||(!crate::garage::inside(camera.pos.xz())&&camera.dir.dot((center-camera.pos).normalize_or_zero())< -0.40){return;}
        self.glass_shader.bind();
        mat(self.glass_shader.loc(c"vp"),camera.vp);
        mat(self.glass_shader.loc(c"model"),Mat4::IDENTITY);
        mat(self.glass_shader.loc(c"glassVP"),self.glass_reflection_vp);
        vec(self.glass_shader.loc(c"eye"),eye);
        vec(self.glass_shader.loc(c"sun"),sun);
        vec(self.glass_shader.loc(c"garageRoom"),vec4(crate::garage::floor(),0.,0.,0.));
        bind(0,self.noise);bind(6,self.materials[3]);
        bind(14,if self.glass_reflection_side.is_some(){self.glass_reflection.color}else{self.noise});
        glEnable(BLEND);glBlendFunc(0x0302,0x0303);glDepthMask(0);
        let order=if camera.pos.z>=crate::garage::CENTER.y{[0,1]}else{[1,0]};
        for side in order {
            let sign=if side==0{-1.}else{1.};
            vec(self.glass_shader.loc(c"glassInfo"),vec4(crate::garage::WINDOW_PLANE[side],sign,
                (local==Some(side))as i32 as f32,wet as i32 as f32));
            self.garage_glass[side].all();self.triangles+=self.garage_glass[side].count as usize/3;self.draws+=1;
        }
        glDepthMask(1);glDisable(BLEND);
    }
    // The map is plain CPU data. Do its one-time indexing in parallel
    // with program linking and material creation on the EGL owner thread.
    #[cfg(target_os = "android")]
    pub(crate) fn load(game: &mut Game) -> Self {
        unsafe { reset_driver_cache(); }
        let fine = multi_draw_enabled();
        let mut source = game.first_map.take();
        let (mut renderer, prepared) = std::thread::scope(|scope| {
            let worker = std::thread::Builder::new().name("veyra-world".into())
                .spawn_scoped(scope, || {
                    let map = source.take().unwrap_or_else(|| scenery::build(&mut World::new()));
                    indexed::prepare(map, fine)
                });
            let mut renderer = Self::new();
            // Loading a second car on the first frame near the garage used
            // to link a shader and decode both 1024px maps on the road.
            renderer.suv_gpu = Some(unsafe { crate::suv::Gpu::new() });
            (renderer, worker.ok().map(|job| job.join().expect("world indexing")))
        });
        if let Some(world) = prepared {
            unsafe { renderer.install_world(world); }
        } else {
            // A phone can refuse another worker. Leave the original serial
            // path available, even for a newly recreated context.
            game.first_map = source;
        }
        renderer
    }

    unsafe fn install_world(&mut self, prepared: indexed::PreparedWorld) {
        self.map_source_vertices=prepared.original_vertices;
        self.map_unique_vertices=prepared.geometry.vertices.len();
        self.map_chunks=prepared.tiles.iter().map(|t|t.chunks.len()).sum();
        self.map.set(&prepared.geometry);
        self.map_gpu_bytes=self.map.bytes();
        self.tiles=prepared.tiles;self.micro_chunks=prepared.micro_chunks;self.road_ranges=prepared.road_ranges;
        self.tile_bvh=Bvh::new(&self.tiles.iter().map(|t|t.bounds).collect::<Vec<_>>());
        self.meadow=prepared.meadow;
        for (i,p) in self.meadow.iter().enumerate(){
            let x=(p.center.x/16.).floor()as i32;let z=(p.center.z/16.).floor()as i32;
            self.meadow_grid.entry((x,z)).or_default().push(i);
            self.meadow_radius=self.meadow_radius.max(p.radius);
        }
    }

    /// Notify optional streaming jobs that the preceding real frame had budget.
    /// The Android presenter supplies submit+swap; native probes may supply
    /// completion time instead. This never changes visual settings.
    #[cfg(not(target_arch="wasm32"))]
    pub fn set_stream_headroom(&mut self,ok:bool){self.metro.set_warm_headroom(ok);}
    pub fn render(&mut self, g: &mut Game, width: i32, height: i32) {
        let _=frame_driver_stats();
        unsafe {
            if self.tiles.is_empty() {
                let map = if let Some(stored) = g.first_map.take() {
                    stored
                } else {
                    scenery::build(&mut World::new())
                };
                // Fine cuts are most useful when the driver can batch their
                // disjoint index ranges. Core GLES fallback retains precisely
                // the old coarse batches and avoids extra CPU metadata.
                let prepared=indexed::prepare(map,multi_draw_enabled());
                self.install_world(prepared);
            }
            let park_near=g.car.pos.distance(crate::garage::CENTER)<185.;
            if self.suv_gpu.is_none()&&(g.car.model.is_x6()||park_near) {self.suv_gpu=Some(crate::suv::Gpu::new());}
            let quality = g.quality;
            let aspect = width as f32 / height as f32;
            let max_h = [540., 810., 1080.][quality as usize] * g.scale;
            let h = (height as f32).min(max_h).round() as i32;
            let w = (h as f32 * aspect).round() as i32;
            self.view.resize(w, h);
            self.res = (w, h);
            let cam = Camera::from(g, aspect);
            // Compile both regions at startup, swap precompiled programs
            // before the bridge, never compile shaders during a drive.
            let winter=if self.winter_active {g.car.pos.x>1620.}else{g.car.pos.x>1690.};
            if winter!=self.winter_active {
                std::mem::swap(&mut self.scene,&mut self.seasonal[0]);
                std::mem::swap(&mut self.road_scene,&mut self.seasonal[1]);
                std::mem::swap(&mut self.ground_scene,&mut self.seasonal[2]);
                std::mem::swap(&mut self.solid_scene,&mut self.seasonal_solid);
                std::mem::swap(&mut self.material_streams,&mut self.winter_streams);
                std::mem::swap(&mut self.sky,&mut self.other_sky);
                self.winter_active=winter;
            }
            let cold=crate::winter::climate(cam.pos.xz());
            let sun=SUN.normalize().lerp(vec3(-0.54,0.64,-0.55).normalize(),cold).normalize();
            let urban=smooth((-g.car.pos.y-325.)/365.);
            let film=g.world.wetness(g.car.pos);
            let mut city_light=vec4(1.,0.20,0.,0.).lerp(g.climate.light(),urban);
            let sun=sun.lerp(g.climate.sun(),urban).normalize();
            #[cfg(not(target_arch = "wasm32"))]
            let stream_start = std::time::Instant::now();
            let city_change=self.metro.stream(cam.pos.xz(),quality as usize,g.scale);
            #[cfg(not(target_arch = "wasm32"))]
            { self.stream_us = stream_start.elapsed().as_micros() as u32; }
            self.metro_gpu_bytes=self.metro.resident_bytes();
            if crate::meridian::tunnel(g.car.pos)&&g.car.ride.height<11. {city_light.w=0.;}
            let night=urban*(1.-city_light.x);
            let gate_open=g.world.garage_open;
            if (self.garage_door_draw-gate_open).abs()>0.006||gate_open==0.&&self.garage_door_draw!=0.||gate_open==1.&&self.garage_door_draw!=1. {
                self.garage_doors.set(&crate::garage::doors(gate_open).0,true);
                self.garage_door_draw=gate_open;
            }
            let door_in_view=cam.pos.distance(lift(crate::garage::CENTER,crate::garage::floor()))<530.;
            let gate_shadow_changed=cam.pos.distance(lift(crate::garage::CENTER,crate::garage::floor()))<100.
                && (self.garage_door_shadow-gate_open).abs()>0.12;
            self.draws = 0;
            self.triangles = 0;
            self.visible_chunks=0;self.culled_chunks=0;self.map_triangles=0;self.water_triangles=0;self.bvh_nodes=0;self.bvh_rejected_tiles=0;
            self.glass_reflections=0;
            glEnable(DEPTH);
            glDepthFunc(0x0203);
            glDepthMask(1);
            glDisable(BLEND);
            bind(9, self.foliage);
            self.metro.bind_canopy();
            if self.quality != quality || self.shadow_pos.distance(cam.pos) > 8. || gate_shadow_changed || (park_near&&self.parked_shadow_model!=Some(g.car.model)) || city_change || (urban>0. && self.metro.shadow_sun.distance(sun)>0.018) {
                self.metro.shadow_sun=sun;
                self.quality = quality;
                let size = [512, 1024, 1536][quality as usize];
                self.shadow.resize(size, size);
                self.shadow_pos = cam.pos;
                let focus = cam.pos;
                self.light = Mat4::orthographic_rh_gl(-63., 63., -63., 63., 0.5, 282.)
                    * Mat4::look_at_rh(focus + sun * 139., focus, Vec3::Y);
                self.shadow.begin();
                glClear(0x0100);
                self.depth_solid.bind();mat(self.depth_solid.loc(c"light"),self.light);
                self.depth.bind();
                mat(self.depth.loc(c"light"), self.light);
                self.draw_map(&cam, aspect, true, 0,Vec4::ZERO);
                if door_in_view {self.garage_doors.all(); self.draws+=1;self.triangles+=self.garage_doors.count as usize/3;}
                if park_near{
                    let other=crate::garage::other_vehicle(g.car.model);
                    let (pose,_)=fixed_vehicle_pose(other,crate::garage::vehicle_slot(other));
                    let shell=if other.is_x6(){&self.suv_gpu.as_ref().unwrap().body}else{&self.body};
                    if Frustum::from_matrix(self.light).classify(shell.bounds.transformed(pose))!=Visibility::Outside{
                        self.depth_solid.bind();mat(self.depth_solid.loc(c"light"),self.light*pose);shell.all();self.draws+=1;self.triangles+=shell.count as usize/3;
                        mat(self.depth_solid.loc(c"light"),self.light);
                    }
                    self.parked_shadow_model=Some(g.car.model);
                }
                self.depth.bind();
                let (calls,tris)=self.metro.draw(self.light,cam.pos.extend(0.),4,None);
                self.draws+=calls;self.triangles+=tris;
                let(calls,tris)=self.metro.parked_shadows(&self.depth,self.light,cam.pos);
                self.draws+=calls;self.triangles+=tris;
                self.garage_door_shadow=gate_open;
            }
            let storm=if g.world.wet {0.85+0.15*(g.clock*0.18).sin()}else{0.10+0.07*(g.clock*0.12).sin()};
            let weather=vec4(cold,storm*cold,0.,0.);
            let wet = (film>0.08||night>0.36)&&cold<0.25;
            self.dry_fast=self.balanced_dry.is_some()&&quality==1&&!wet&&!winter;
            self.material_urban=urban>0.;
            let main_frustum=Frustum::from_matrix(cam.vp);
            // Those three road materials are the only clients of the local
            // wet mirror. Their shader samples the rendered reflection only
            // within 49m; if none could be visible, omit the complete pass.
            let reflective_road=wet&&quality>0&&!crate::garage::inside(g.car.pos)&&self.tile_bvh.any_near(main_frustum,cam.pos,50.,|id|{
                let t=&self.tiles[id];t.bounds.distance_squared(cam.pos)<50.*50.
                && main_frustum.classify(t.bounds)!=Visibility::Outside
                && t.chunks.iter().any(|c|c.uses_wet&&c.bounds.distance_squared(cam.pos)<50.*50.
                    && main_frustum.classify(c.bounds)!=Visibility::Outside)
            });
            let reflected = wet && quality > 0 && !crate::garage::inside(g.car.pos)&&(reflective_road||urban>0.01&&film>0.08);
            // Keep the road and sea reflection planes independent. Inland and Eco
            // use the sky panorama instead of a second off-screen scene.
            let coast_view =
                quality > 0 && (cam.pos.x > 118. || cam.pos.z.abs() > 252.) && cam.pos.y > 0.3
                // Deep inside the new island, the distant bay uses the existing
                // panorama fallback; the full reflected scene is reserved for
                // the coast, bridge and elevated views where water is visible.
                && !(cam.pos.x>470. && crate::road::island_radius(glam::vec2(cam.pos.x,cam.pos.z))<0.64 && cam.pos.y<22.)
                && !(cam.pos.x>1080. && crate::taiga::radius(cam.pos.xz())<0.68 && cam.pos.xz().distance(crate::taiga::LAKE)>110.)
                && !(cold>0.99&&crate::winter::radius(cam.pos.xz())<0.54
                    && cam.pos.y-g.world.ground(cam.pos.xz())<7.)
                && !(crate::meridian::island(cam.pos.xz())&&(cam.pos.x-100.).abs()<838.&&(cam.pos.z+2304.).abs()<724.)
                && self.sea.reflection_visible(cam.vp,cam.pos,410.*(1.-cold*(0.18+0.50*storm)));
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
            // A local planar mirror for the exterior-facing bank of windows.
            // The virtual camera is mirrored through the pane and the world
            // shader clips the room half-space. The texture is reused between
            // small movements; Eco uses panorama and no extra scene pass.
            let center=lift(crate::garage::CENTER,crate::garage::floor()+2.7);
            let look=(center-cam.pos).normalize_or_zero();
            let glass_side=if quality>0&&cam.pos.distance(center)<55.&&cam.dir.dot(look)>0.25 {
                if cam.pos.z<crate::garage::WINDOW_PLANE[0]-0.24{Some(0)}else if cam.pos.z>crate::garage::WINDOW_PLANE[1]+0.24{Some(1)}else{None}
            }else{None};
            let glass_cam=glass_side.map(|side|{
                let z=crate::garage::WINDOW_PLANE[side];
                let mirror=Mat4::from_translation(vec3(0.,0.,2.*z))*Mat4::from_scale(vec3(1.,1.,-1.));
                Camera{pos:mirror.transform_point3(cam.pos),dir:mirror.transform_vector3(cam.dir),vp:cam.vp*mirror,body:cam.body,fov:cam.fov}
            });
            let glass_w=(w/if quality==1{5}else{3}).clamp(192,480);
            let glass_h=(glass_w as f32/aspect).round().max(96.)as i32;
            let refresh=glass_side.is_some()&&(self.glass_reflection_side!=glass_side||self.glass_reflection_wet!=wet||self.glass_reflection.w!=glass_w||self.glass_reflection.h!=glass_h
                || (g.clock-self.glass_reflection_clock).abs()>0.085&&(cam.pos.distance(self.glass_reflection_pos)>0.34||cam.dir.dot(self.glass_reflection_dir)<0.997||(g.clock-self.glass_reflection_clock).abs()>0.32));
            if refresh {
                self.glass_reflection.resize(glass_w,glass_h);
                self.glass_reflection_vp=glass_cam.as_ref().unwrap().vp;
                self.glass_reflection_side=glass_side;self.glass_reflection_pos=cam.pos;
                self.glass_reflection_dir=cam.dir;self.glass_reflection_clock=g.clock;self.glass_reflection_wet=wet;
                self.glass_reflections=1;
            }
            let window_clip=if let Some(side)=glass_side{
                let sign=if side==0{-1.}else{1.};
                vec4(0.,0.,sign,-sign*crate::garage::WINDOW_PLANE[side])
            }else{Vec4::ZERO};
            let mut lamps = [Vec4::ZERO; 4];
            if wet||urban>0.01 {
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
            for (i,&t) in self.earth_materials[..2].iter().enumerate(){bind_array(10+i as u32,t);}
            bind_array(14,self.earth_materials[2]);
            bind(15,self.winter_env);
            for (i,&t) in self.rural_materials.iter().enumerate(){bind_array(12+i as u32,t);}
            bind(0, self.noise);
            bind(1, self.shadow.depth);
            self.scene.p.bind();
            glUniform1i(self.scene.p.loc(c"terrainQuality"),quality);
            mat(self.scene.light, self.light);
            mat(self.scene.p.loc(c"mirroredVP"), mirrored.vp);
            vec(self.scene.p.loc(c"clipPlane"), plane);
            vec(self.scene.p.loc(c"windowClip"),window_clip);
            glUniform4fv(self.scene.p.loc(c"lamps[0]"), 4, lamps.as_ptr().cast());
            vec(self.scene.sun, l);
            vec(self.scene.p.loc(c"urbanLight"),vec4(urban,city_light.x,city_light.y,city_light.z));
            vec(self.scene.p.loc(c"winterWeather"),weather);
            let quarry=g.world.quarry_machine.map_or(Vec4::ZERO,|p|vec4(p.x,p.y,1.,0.));
            vec(self.scene.p.loc(c"quarryInfo"),quarry);
            let garage_info=vec4(crate::garage::CENTER.x,crate::garage::floor(),crate::garage::CENTER.y,gate_open);
            vec(self.scene.p.loc(c"garageInfo"),garage_info);
            let car = vec4(g.car.pos.x, g.car.pos.y, f.x, f.y);
            vec(self.scene.car, car);
            for pass in [3, 2, 1, 0] {
                if (pass==3&&!refresh)||(pass == 2 && !coast_view) || (pass == 1 && !reflected) {
                    continue;
                }
                let reflection = pass != 0;
                let camera = if pass==3 {
                    self.glass_reflection.begin();glass_cam.as_ref().unwrap()
                }else if pass == 2 {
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
                    (reflected&&pass!=3) as i32 as f32,
                    pass as f32,
                );
                mat(self.scene.vp, camera.vp);
                vec(self.scene.eye, eye);
                vec(self.scene.dyns, dyns);
                vec(self.scene.cockpit_light, Vec4::ZERO);
                vec(self.scene.p.loc(c"vehicleDirt"),Vec4::ZERO);
                if pass!=2&&g.car.model.is_x6(){
                    let dirt=Vec4::from_array(std::array::from_fn(|i|g.car.grime[i].max(g.car.snow_coating[i]*cold)));
                    let (calls,tris)=self.suv_gpu.as_ref().unwrap().draw(camera.vp,cam.body,driving_hubs(&g.car),g.car.wheels.map(|w|w.angle),
                        eye,l,self.light,city_light,vec4(weather.x,weather.y,film,0.),pass,if pass==3{window_clip}else{plane},
                        g.car.brake,dirt,garage_info,self.metro.vehicle_atlas());
                    self.draws+=calls;self.triangles+=tris;self.scene.p.bind();
                }else if pass != 2 {
                    let object_frustum=Frustum::from_matrix(camera.vp);
                    mat(self.scene.model, cam.body);
                    let inside = pass == 0 && g.camera == 2;
                    let shell = if inside { &self.cockpit } else { &self.body };
                    if inside { vec(self.scene.cockpit_light, Vec4::X); }
                    else {vec(self.scene.p.loc(c"vehicleDirt"),Vec4::from_array(std::array::from_fn(|i|g.car.grime[i].max(g.car.snow_coating[i]*cold))));}
                    if object_frustum.classify(shell.bounds.transformed(cam.body))!=Visibility::Outside{
                        shell.all();self.triangles+=shell.count as usize/3;self.draws+=1;
                    }
                    if inside {
                        // The wheel is the original mesh, separated from its
                        // static cockpit. Rotation follows actual steering input.
                        let model=cam.body*huracan::steering_transform(g.car.steer);
                        if object_frustum.classify(self.steering.bounds.transformed(model))!=Visibility::Outside{
                            mat(self.scene.model,model);self.steering.all();self.triangles+=self.steering.count as usize/3;self.draws+=1;
                        }
                    }
                    vec(self.scene.cockpit_light, Vec4::ZERO);
                    for (i, (x, y)) in AXLES.iter().copied().enumerate() {
                        let steer = -g.car.wheel_steer(i);
                        let height = g.car.ride.wheel_bottom(i) + 0.028 + RADIUS;
                        let hub = Mat4::from_translation(lift(g.car.pos, height))
                            * Mat4::from_rotation_y(-g.car.yaw)
                            * Mat4::from_translation(vec3(x, 0., -y))
                            * Mat4::from_rotation_z(g.car.ride.roll.atan() * 0.60)
                            * Mat4::from_rotation_y(steer);
                        let mirror = Mat4::from_scale(vec3(x.signum(), 1., 1.));
                        let tire_model=hub*Mat4::from_rotation_x(-g.car.wheels[i].angle)*mirror;
                        let caliper_model=hub*mirror;
                        let tire_visible=object_frustum.classify(self.tire.bounds.transformed(tire_model))!=Visibility::Outside;
                        let caliper_visible=object_frustum.classify(self.caliper.bounds.transformed(caliper_model))!=Visibility::Outside;
                        if tire_visible||caliper_visible {vec(self.scene.p.loc(c"vehicleDirt"),Vec4::splat(g.car.wheels[i].coating));}
                        if tire_visible {mat(self.scene.model,tire_model);self.tire.all();self.triangles+=self.tire.count as usize/3;self.draws+=1;}
                        // Brake calipers steer with the wheel carrier, but do not roll.
                        if caliper_visible {mat(self.scene.model,caliper_model);self.caliper.all();self.triangles+=self.caliper.count as usize/3;self.draws+=1;}
                    }
                }
                if pass!=2&&park_near&&camera.pos.distance(lift(crate::garage::CENTER,crate::garage::floor()))<150.{
                    let other=crate::garage::other_vehicle(g.car.model);
                    let (pose,hubs)=fixed_vehicle_pose(other,crate::garage::vehicle_slot(other));
                    if other.is_x6(){
                        let(calls,tris)=self.suv_gpu.as_ref().unwrap().draw(camera.vp,pose,hubs,[0.;4],eye,l,self.light,city_light,
                            vec4(weather.x,weather.y,film,0.),pass,if pass==3{window_clip}else{plane},0.,Vec4::ZERO,garage_info,self.metro.vehicle_atlas());
                        self.draws+=calls;self.triangles+=tris;self.scene.p.bind();
                    }else{
                        let frustum=Frustum::from_matrix(camera.vp);
                        vec(self.scene.dyns,vec4(0.,dyns.y,dyns.z,dyns.w));
                        vec(self.scene.p.loc(c"vehicleDirt"),Vec4::ZERO);
                        if frustum.classify(self.body.bounds.transformed(pose))!=Visibility::Outside{
                            mat(self.scene.model,pose);self.body.all();self.draws+=1;self.triangles+=self.body.count as usize/3;
                        }
                        for (i,hub) in hubs.into_iter().enumerate(){
                            let m=hub*Mat4::from_scale(vec3(if i%2==0{-1.}else{1.},1.,1.));
                            for mesh in [&self.tire,&self.caliper]{
                                if frustum.classify(mesh.bounds.transformed(m))!=Visibility::Outside{
                                    mat(self.scene.model,m);mesh.all();self.draws+=1;self.triangles+=mesh.count as usize/3;
                                }
                            }
                        }
                        vec(self.scene.dyns,dyns);
                    }
                }
                mat(self.scene.model, Mat4::IDENTITY);
                vec(self.scene.p.loc(c"vehicleDirt"),Vec4::ZERO);

                if pass==0{self.setup_terrain_programs(camera,eye,l,car,dyns,&lamps,mirrored.vp,garage_info,quarry,weather,vec4(urban,city_light.x,city_light.y,city_light.z));}
                self.draw_map(camera, aspect, false, pass,if pass==3{window_clip}else{plane});
                if door_in_view && self.garage_doors.count>0 {
                    self.garage_doors.all();self.draws+=1;self.triangles+=self.garage_doors.count as usize/3;
                }
                if pass == 0 {
                    self.draw_grass(camera, aspect, eye, wet, car, &lamps);
                }
                let (calls,tris)=self.metro.color(camera.vp,eye,pass,self.light,mirrored.vp,plane,l,car,city_light,vec4(dyns.x,film,dyns.z,dyns.w),&lamps,&g.world.traffic);
                self.draws+=calls;self.triangles+=tris;
                bind(15,self.winter_env); // Meridian canopy shares this unit only during city draws.
                if winter{bind(14,self.winter_sky);}
                self.sky.bind();
                mat(self.sky.loc(c"inv_vp"), camera.vp.inverse());
                vec(self.sky.loc(c"eye"), eye);
                vec(self.sky.loc(c"sun"), l);
                vec(self.sky.loc(c"dynamics"), dyns);
                vec(self.sky.loc(c"winterWeather"),weather);
                vec(self.sky.loc(c"urbanSky"),vec4(urban,city_light.x,city_light.y,city_light.z));
                glBindVertexArray(self.empty);
                glDrawArrays(4, 0, 3);
                if pass==0 {
                    let (calls,tris)=self.metro.glazing(camera.vp);
                    self.draws+=calls;self.triangles+=tris;
                }
                if pass==1 {self.draw_glass(camera,eye,l,wet,None);}
                if pass!=0{glInvalidateFramebuffer(FB,1,&0x8d00);}
            }
            let (water_draws,water_tris)=self.sea.draw(
                &g.world,
                cam.vp,
                cam.pos.extend(g.clock),
                l,
                coast_view.then_some(self.bay.color),
                night.max(film*urban*0.62),
            );
            self.draws+=water_draws;self.triangles+=water_tris;self.water_triangles=water_tris;
            self.draw_glass(&cam,cam.pos.extend(g.clock),l,wet,glass_side.filter(|s|Some(*s)==self.glass_reflection_side));
            // Restore the main world program for original particle effects.
            self.scene.p.bind();
            mat(self.scene.vp,cam.vp);mat(self.scene.model,Mat4::IDENTITY);
            vec(self.scene.eye,cam.pos.extend(g.clock));
            g.effects.mesh_quality(cam.dir,quality);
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
            // Main depth remains live through sea, glass and particles; only
            // after the last consumer can the GPU discard its tile store.
            let use_ao=cold>0.01||urban>0.01;
            glDisable(DEPTH);
            let near=if g.camera==2{0.042}else if g.camera==3{0.075}else{0.102};
            if use_ao {
                let div=if quality==0{3}else{2};
                self.ao_target.resize((w/div).max(1),(h/div).max(1));
                self.ao_target.begin();
                self.winter_ao.bind();
                bind(0,self.view.depth);
                vec(self.winter_ao.loc(c"params"),vec4(near,aspect,(cam.fov*0.5).tan(),cold.max(urban)));
                vec(self.winter_ao.loc(c"pixelSize"),vec4(1./w as f32,1./h as f32,0.,0.));
                glBindVertexArray(self.empty);
                glDrawArrays(4,0,3);
                self.draws+=1;
            } else { glInvalidateFramebuffer(FB,1,&0x8d00); }
            glBindFramebuffer(FB, 0);
            glViewport(0, 0, width, height);
            let post=if use_ao {&self.winter_post}else{&self.post};
            post.bind();
            vec(post.loc(c"rainFX"),vec4(urban,city_light.w,g.clock,night));
            bind(0, self.view.color);
            if use_ao{
                bind(1,self.ao_target.color);bind(2,self.view.depth);
                vec(post.loc(c"aoParams"),vec4(near,cold,1./self.ao_target.w as f32,1./self.ao_target.h as f32));
            }
            glBindVertexArray(self.empty);
            vec(
                post.loc(c"speedFX"),
                vec4(g.motion.speed * if g.camera == 2 { 0.48 } else { 1. }, g.motion.lean, g.view_pitch, 0.),
            );
            let spot = cam.vp * sun.extend(0.);
            let sun_uv = vec2(spot.x, spot.y) / spot.w.max(0.001) * 0.5 + 0.5;
            let visible = city_light.x*(1.-city_light.z*0.91)*(1.-cold*0.92)*(if crate::garage::inside(cam.pos.xz()){0.}else{1.}) * smooth((spot.w - 0.42) * 4.)
                * smooth((1.08 - sun_uv.x) * 6.)
                * smooth((sun_uv.x + 0.08) * 6.)
                * smooth((1.07 - sun_uv.y) * 5.);
            vec(
                post.loc(c"glow"),
                vec4(sun_uv.x, sun_uv.y, visible, (wet||urban>0.5&&city_light.y>0.48) as i32 as f32),
            );
            vec(
                post.loc(c"viewport"),
                vec4(1. / w as f32, 1. / h as f32, aspect, quality as f32),
            );
            glDrawArrays(4, 0, 3);
            let mut hud = std::mem::take(&mut g.hud);
            hud.draw(g, self.res);
            self.ui.bind();
            glEnable(BLEND);
            glBlendFunc(0x0302, 0x0303);
            bind(0, self.atlas);
            // Sample the already-rendered scene for the UI-only weather card.
            bind(1, self.view.color);
            vec(
                self.ui.loc(c"screen"),
                Vec4::new(2. / g.layout.x, -2. / g.layout.y, 0., 0.),
            );
            self.hud.set(&hud.0, true);
            self.hud.all();
            g.hud = hud;
            glDisable(BLEND);
            self.driver_stats=frame_driver_stats();
        }
    }
}
