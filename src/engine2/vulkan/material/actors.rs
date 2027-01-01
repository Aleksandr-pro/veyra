//! Immutable scene actor snapshots: original meshes, simulation poses, original
//! traffic models/materials/lods, independent reflection and light visibility.
use super::*;
use crate::meridian::traffic::Visible;
use crate::{
    physics::{Car, Vehicle},
    visibility::{Bounds, Frustum, Visibility},
};

const P_BODY: usize = 0;
const P_COCKPIT: usize = 1;
const P_STEER: usize = 2;
const P_TIRE: usize = 3;
const P_CALIPER: usize = 4;
const X_BODY: usize = 5;
const X_WHEEL: usize = 6;
const X_BRAKE: usize = 8;
const TRAFFIC: usize = 10;
const CONTACT: usize = 19;
#[cfg(feature="npc-test")]
const PEDESTRIAN:usize=20;
#[cfg(feature="meridian-greenway")]
const BICYCLE:usize=PEDESTRIAN+crate::pedestrians::MODELS*crate::pedestrians::FRAMES_PER_MODEL;
#[cfg(feature="meridian-transit")]
const BUS:usize=BICYCLE+crate::meridian::greenway::BIKE_GEOMETRIES;

pub(super) struct ActorGeometry {
    pub meshes: Vec<Geometry>,
    pub bounds: Vec<Bounds>,
}
impl ActorGeometry {
    pub fn new() -> Self {
        let mut source = vec![
            crate::huracan::body(),
            crate::huracan::cockpit(),
            crate::huracan::steering_wheel(),
            crate::huracan::wheel(),
            crate::huracan::caliper(),
            crate::suv::body(),
            crate::suv::wheel(true),
            crate::suv::wheel(false),
            crate::suv::brake(true),
            crate::suv::brake(false),
        ];
        for family in 0..3 {
            for lod in 0..3 {
                source.push(crate::meridian::engine2_traffic_mesh(family, lod));
            }
        }
        source.push(crate::meridian::engine2_traffic_contact());
        let mut bounds = Vec::new();
        let mut meshes:Vec<Geometry> = source
            .into_iter()
            .map(|m| {
                let mut b = Bounds::empty();
                for v in &m.0 {
                    b.add(Vec3::from(v.p));
                }
                bounds.push(b);
                Geometry::single(&m.0)
            })
            .collect();
        #[cfg(feature="npc-test")]
        {
            assert_eq!(meshes.len(),PEDESTRIAN);
            for mesh in crate::pedestrians::geometries(){
                let mut b=Bounds::empty();
                for v in &mesh.vertices {b.add(Vec3::from(v.p));}
                bounds.push(b);meshes.push(mesh);
            }
        }
        #[cfg(feature="meridian-greenway")]
        {
            assert_eq!(meshes.len(), BICYCLE);
            for m in crate::meridian::greenway::bicycle_meshes() {
                let mut b=Bounds::empty();
                for v in &m.0 { b.add(Vec3::from(v.p)); }
                bounds.push(b);
                meshes.push(Geometry::single(&m.0));
            }
        }
        #[cfg(feature="meridian-transit")]
        {
            assert_eq!(meshes.len(),BUS);
            for m in (0..3).map(|lod|crate::meridian::bus_model::mesh(0,lod)).chain((0..3).map(crate::meridian::bus_model::glazing)) {
                let mut b=Bounds::empty();
                for v in &m.0{b.add(Vec3::from(v.p));}
                bounds.push(b);meshes.push(Geometry::single(&m.0));
            }
        }
        Self { meshes, bounds }
    }
}
pub(super) struct ActorDraw {
    pub mesh: usize,
    pub params: Params,
    pub instances: u32,
}
#[derive(Clone)]
pub(super) struct ActorSnapshot {
    pub car: Car,
    pub body: Mat4,
    pub hubs: [Mat4; 4],
    pub cockpit: bool,
    pub park_near: bool,
    pub parked: Vec<Visible>,
    pub moving: Vec<Visible>,
    #[cfg(feature="meridian-transit")]
    pub buses:Vec<crate::meridian::transit::Visible>,
    pub gate: f32,
    #[cfg(feature="npc-test")]
    pub pedestrians: Vec<crate::pedestrians::VisiblePedestrian>,
    #[cfg(feature="meridian-greenway")]
    bike_limit:usize,
}
impl ActorSnapshot {
    pub fn from_game(g: &crate::Game, body: Mat4, parked: &[Visible]) -> Self {
        Self {
            car: g.car.clone(),
            body,
            hubs: crate::render::engine2_vehicle_hubs(&g.car),
            cockpit: g.camera == 2,
            park_near: g.car.pos.distance(crate::garage::CENTER) < 185.,
            parked: parked.to_vec(),
            moving: g.world.traffic.visible.clone(),
            #[cfg(feature="meridian-transit")]
            buses:g.world.traffic.transit.snapshot(),
            gate: g.world.garage_open,
            #[cfg(feature="npc-test")]
            pedestrians: Vec::new(),
            #[cfg(feature="meridian-greenway")]
            bike_limit:g.crowd.bicycle_limit(),
        }
    }
}
pub(super) struct ActorPasses {
    pub main: Vec<ActorDraw>,
    pub reflected: [Vec<ActorDraw>; 3],
    pub depth: Vec<ActorDraw>,
    pub player_parts: usize,
    pub traffic_instances: usize,
    pub moving_visible: usize,
    pub shadow_instances: usize,
    pub offscreen_shadow: usize,
}
fn render_family(view: View) -> Family {
    if view.eye.x >= 1690. {
        Family::Winter
    } else {
        Family::Summer
    }
}
fn player_params(
    plan: &FramePlan,
    view: View,
    pass: u32,
    clip: Vec4,
    car: &Car,
    model: Mat4,
    grime: Vec4,
    brake: f32,
    cockpit: bool,
    gate: f32,
) -> Params {
    let light = plan.light;
    if car.model.is_x6() {
        let mut p = Params::new(Family::Suv);
        p.mat("vp", view.vp);
        p.mat("model", model);
        p.mat("light", light.light);
        p.vec("eye", view.eye.extend(view.clock));
        p.vec("sun", light.sun.extend(2.));
        p.vec("climate", light.city_light);
        p.vec(
            "weather",
            Vec4::new(light.winter.x, light.winter.y, light.film, 0.),
        );
        p.vec("clip", clip);
        p.vec("state", Vec4::new(pass as f32, brake, 0., 0.));
        p.vec("grime", grime);
        p.vec(
            "garage",
            Vec4::new(
                crate::garage::CENTER.x,
                crate::garage::floor(),
                crate::garage::CENTER.y,
                gate,
            ),
        );
        p
    } else {
        let v = View {
            family: render_family(plan.view),
            ..view
        };
        let mut p = v.params(light);
        let wet = (light.film > 0.08 || light.urban * (1. - light.city_light.x) > 0.36)
            && light.winter.x < 0.25;
        let f = crate::road::forward(car.yaw);
        p.mat("model", model);
        p.mat(
            "mirroredVP",
            plan.job(ReflectionKind::Road)
                .map_or(plan.view.vp, |j| j.view.vp),
        );
        p.vec("car", Vec4::new(car.pos.x, car.pos.y, f.x, f.y));
        p.vec(
            "dynamics",
            Vec4::new(brake, wet as u8 as f32, 0., pass as f32),
        );
        p.vec("clipPlane", plan.road_plane);
        p.vec("windowClip", if pass == 3 { clip } else { Vec4::ZERO });
        p.vec("vehicleDirt", grime);
        p.vec("cockpitLight", if cockpit { Vec4::X } else { Vec4::ZERO });
        p.vec("winterWeather", light.winter);
        p.vec("urbanLight", light.urban_sky());
        p.vec(
            "garageInfo",
            Vec4::new(
                crate::garage::CENTER.x,
                crate::garage::floor(),
                crate::garage::CENTER.y,
                gate,
            ),
        );
        p
    }
}
#[derive(Clone, Copy)]
struct Part {
    mesh: usize,
    model: Mat4,
    grime: Vec4,
    cockpit: bool,
}
fn player_parts(car: &Car, body: Mat4, hubs: [Mat4; 4], inside: bool, cold: f32) -> Vec<Part> {
    let mut out = Vec::with_capacity(10);
    let grime = Vec4::from_array(std::array::from_fn(|i| {
        car.grime[i].max(car.snow_coating[i] * cold)
    }));
    let mesh = if car.model.is_x6() {
        X_BODY
    } else if inside {
        P_COCKPIT
    } else {
        P_BODY
    };
    out.push(Part {
        mesh,
        model: body,
        grime,
        cockpit: inside,
    });
    if inside && !car.model.is_x6() {
        out.push(Part {
            mesh: P_STEER,
            model: body * crate::huracan::steering_transform(car.steer),
            grime: Vec4::ZERO,
            cockpit: true,
        });
    }
    for (i, hub) in hubs.into_iter().enumerate() {
        let sign = if i % 2 == 0 { -1. } else { 1. };
        let mirror = Mat4::from_scale(Vec3::new(sign, 1., 1.));
        let wheel = if car.model.is_x6() {
            X_WHEEL + i / 2
        } else {
            P_TIRE
        };
        let brake = if car.model.is_x6() {
            X_BRAKE + i / 2
        } else {
            P_CALIPER
        };
        let grime = if car.model.is_x6() {
            grime
        } else {
            Vec4::splat(car.wheels[i].coating)
        };
        out.push(Part {
            mesh: wheel,
            model: hub * Mat4::from_rotation_x(-car.wheels[i].angle) * mirror,
            grime,
            cockpit: false,
        });
        out.push(Part {
            mesh: brake,
            model: hub * mirror,
            grime,
            cockpit: false,
        });
    }
    out
}
fn traffic_pose(a: &Visible, moving: bool, lod: usize) -> (Vec4, Vec4) {
    let pose = Vec4::new(a.pos.x, a.pos.y, a.yaw, 0.);
    let motion = if moving {
        Vec4::new(if lod == 0 { 0. } else { a.angle }, a.brake, 1., 0.)
    } else {
        Vec4::ZERO
    };
    (pose, motion)
}
fn traffic_params(
    plan: &FramePlan,
    view: View,
    job: Option<&ReflectionJob>,
    family: Family,
    id: usize,
    instances: &[(Vec4, Vec4)],
) -> Params {
    let mut p = if family == Family::TrafficDepth {
        let mut p = Params::new(family);
        p.mat("vp", plan.light.light);
        p
    } else {
        let mut p = plan.material_params(job, job.is_none());
        p.family = family;
        p
    };
    let w = crate::meridian::engine2_traffic_wheel(id);
    p.vec("instance", Vec4::new(2., 0., 0., 0.));
    p.vec("wheelGeom", Vec4::new(w[0], w[1], w[2], w[3]));
    let poses = instances.iter().map(|x| x.0).collect::<Vec<_>>();
    let motions = instances.iter().map(|x| x.1).collect::<Vec<_>>();
    p.vec_array("trafficPose", &poses);
    p.vec_array("trafficMotion", &motions);
    if family != Family::TrafficDepth {
        let color = crate::meridian::engine2_traffic_color(id);
        p.vec(
            "carPaint",
            Vec4::new(
                ((color >> 16) & 255) as f32 / 255.,
                ((color >> 8) & 255) as f32 / 255.,
                (color & 255) as f32 / 255.,
                (id % 3 == 2) as u8 as f32,
            ),
        );
        p.vec("eye", view.eye.extend(view.clock));
    }
    p
}
#[cfg(feature="meridian-transit")]
fn transit_params(plan:&FramePlan,view:View,job:Option<&ReflectionJob>,family:Family,route:usize,pose:Vec4,motion:Vec4)->Params{
    let mut p=traffic_params(plan,view,job,family,0,&[(pose,motion)]);
    let w=crate::meridian::transit::WHEEL;
    p.vec("wheelGeom",Vec4::new(w[0],w[1],w[2],w[3]));
    if family!=Family::TrafficDepth{
        let color=crate::meridian::bus_model::color(route);
        p.vec("carPaint",Vec4::new(((color>>16)&255)as f32/255.,((color>>8)&255)as f32/255.,(color&255)as f32/255.,route as f32+2.));
    }
    p
}
#[cfg(feature="meridian-transit")]
fn transit_draws(r:&mut ActorPasses,plan:&FramePlan,s:&ActorSnapshot,cam:&Frustum,light:&Frustum){
    let mut candidates=s.buses.iter().collect::<Vec<_>>();
    candidates.sort_by(|a,b|a.pos.distance_squared(plan.view.eye.xz()).total_cmp(&b.pos.distance_squared(plan.view.eye.xz())));
    let mut near=0;let mut shadows=0;
    let mut transparent:[Vec<ActorDraw>;4]=std::array::from_fn(|_|Vec::new());
    for bus in candidates{
        let distance=bus.pos.distance(plan.view.eye.xz());
        let center=crate::road::lift(bus.pos,7.65);
        let pose=Vec4::new(bus.pos.x,bus.pos.y,bus.yaw,bus.steer);
        let motion=Vec4::new(bus.wheel,bus.brake,1.,bus.doors);
        // Use a low source hull for the dynamic shadow. No transparent
        // window casters or heavyweight seat geometry in the shadow pass.
        if distance<62.&&shadows<2&&light.sphere(center,6.5){
            r.depth.push(ActorDraw{mesh:BUS,params:transit_params(plan,plan.view,None,Family::TrafficDepth,bus.route,pose,motion),instances:1});
            r.shadow_instances+=1;shadows+=1;
            if !cam.sphere(center,6.5){r.offscreen_shadow+=1;}
        }
        for i in 0..=3{
            let job=if i==0{None}else{plan.job(ReflectionKind::ALL[i-1])};
            if i>0&&(job.is_none()||distance>38.){continue;}
            let pass=job.map_or(0,|j|j.kind.pass());if pass==3{continue;}
            let view=job.map_or(plan.view,|j|j.view);
            if !Frustum::from_matrix(view.vp).sphere(center,6.5){continue;}
            let d=bus.pos.distance(view.eye.xz());
            // High-detail source surface and true interior only for the
            // closest bus; additional buses use decimated source LODs.
            let lod=if i==0&&d<31.&&near<1{near+=1;2}else if i==0&&d<88.{1}else{0};
            let motion=if lod==0{Vec4::new(0.,bus.brake,1.,bus.doors)}else{motion};
            let out=if i==0{r.traffic_instances+=1;r.moving_visible+=usize::from(bus.speed>0.1);&mut r.main}else{&mut r.reflected[i-1]};
            out.push(ActorDraw{mesh:BUS+lod,params:transit_params(plan,view,job,Family::City,bus.route,pose,motion),instances:1});
            transparent[i].push(ActorDraw{mesh:BUS+3+lod,params:transit_params(plan,view,job,Family::CityContact,bus.route,pose,motion),instances:1});
        }
    }
    // All opaque vehicles and source interiors precede their glass; blend
    // far-to-near with the original shared city alpha pipeline.
    for i in 0..4{let out=if i==0{&mut r.main}else{&mut r.reflected[i-1]};out.extend(transparent[i].drain(..).rev());}
}

fn shadow_draw(part: Part, light: Mat4) -> ActorDraw {
    let mut p = Params::new(Family::ActorDepth);
    p.mat("light", light);
    p.mat("model", part.model);
    ActorDraw {
        mesh: part.mesh,
        params: p,
        instances: 1,
    }
}
fn parked_render_car(model:crate::physics::Vehicle,pos:Vec2)->Car {
    Car::new_model(pos,std::f32::consts::FRAC_PI_2,model)
}
/// The only parked actor fields consumed by rendering are explicitly tested:
/// body/hub transforms are sourced independently; color, wheel rotation,
/// coating, steering, position, yaw and brake remain byte-identical.
#[cfg(test)]
#[test]
fn parked_actor_needs_no_world_and_preserves_every_draw_parameter() {
    use crate::physics::Vehicle;
    let start=std::time::Instant::now();
    let flat=crate::road::World::flat_test_track(false);
    let old_world_ms=start.elapsed().as_secs_f64()*1000.;
    let start=std::time::Instant::now();
    for i in 0..10000 {
        let model=if i%2==0{Vehicle::Panther}else{Vehicle::X6};
        std::hint::black_box(parked_render_car(model,crate::garage::vehicle_slot(model)));
    }
    let cheap_us=start.elapsed().as_secs_f64()*100.;
    println!("PARKED_CPU old_world_ms={old_world_ms:.3} new_actor_mean_us={cheap_us:.3}");
    for model in [Vehicle::Panther,Vehicle::X6]{
        let pos=crate::garage::vehicle_slot(model);
        let old=Car::on_surface_model(&flat,pos,std::f32::consts::FRAC_PI_2,model);
        let new=parked_render_car(model,pos);
        let (body,hubs)=crate::render::engine2_parked_pose(model,pos);
        for cold in [0.,1.]{
            for inside in [false,true]{
                let a=player_parts(&old,body,hubs,inside,cold);
                let b=player_parts(&new,body,hubs,inside,cold);
                assert_eq!(a.len(),b.len());
                for (a,b)in a.iter().zip(&b){
                    assert_eq!(a.mesh,b.mesh);
                    assert_eq!(a.model.to_cols_array(),b.model.to_cols_array());
                    assert_eq!(a.grime.to_array(),b.grime.to_array());
                    assert_eq!(a.cockpit,b.cockpit);
                }
            }
        }
        assert_eq!(old.model,new.model);
        assert_eq!(old.pos,new.pos);
        assert_eq!(old.yaw.to_bits(),new.yaw.to_bits());
        assert_eq!(old.brake.to_bits(),new.brake.to_bits());
        assert_eq!(old.steer.to_bits(),new.steer.to_bits());
        assert_eq!(old.grime,new.grime);
        assert_eq!(old.snow_coating,new.snow_coating);
        for (a,b) in old.wheels.iter().zip(&new.wheels){
            assert_eq!(a.angle.to_bits(),b.angle.to_bits());
            assert_eq!(a.coating.to_bits(),b.coating.to_bits());
        }
    }
}
impl ActorPasses {
    pub fn new(plan: &FramePlan, s: &ActorSnapshot, g: &ActorGeometry) -> Self {
        let mut r = Self {
            main: vec![],
            reflected: std::array::from_fn(|_| vec![]),
            depth: vec![],
            player_parts: 0,
            traffic_instances: 0,
            moving_visible: 0,
            shadow_instances: 0,
            offscreen_shadow: 0,
        };
        let cam_frustum = Frustum::from_matrix(plan.view.vp);
        let light_frustum = Frustum::from_matrix(plan.light.light);
        let parked_car = if s.park_near {
            let other = crate::garage::other_vehicle(s.car.model);
            let pos = crate::garage::vehicle_slot(other);
            // The garage car is an authored fixed-pose display actor. Its
            // chassis/hub matrices come from engine2_parked_pose, not the
            // simulation suspension. Never construct the entire flat test
            // world (including every island heightfield) on the render path.
            let car = parked_render_car(other, pos);
            let (body, hubs) = crate::render::engine2_parked_pose(other, pos);
            Some((car, body, hubs))
        } else {
            None
        };
        let source = std::iter::once((&s.car, s.body, s.hubs))
            .chain(parked_car.as_ref().map(|(c, b, h)| (c, *b, *h)));
        for (car, body, hubs) in source {
            let cast = player_parts(car, body, hubs, false, plan.light.winter.x);
            for part in cast {
                let bound = g.bounds[part.mesh].transformed(part.model);
                if light_frustum.classify(bound) != Visibility::Outside {
                    r.shadow_instances += 1;
                    if cam_frustum.classify(bound) == Visibility::Outside {
                        r.offscreen_shadow += 1;
                    }
                    r.depth.push(shadow_draw(part, plan.light.light));
                }
            }
            for i in 0..=3 {
                let job = if i == 0 {
                    None
                } else {
                    plan.job(ReflectionKind::ALL[i - 1])
                };
                if i > 0 && job.is_none() {
                    continue;
                }
                let pass = job.map_or(0, |j| j.kind.pass());
                if pass == 2 {
                    continue;
                } // original sea pass omits the player car
                let view = job.map_or(plan.view, |j| j.view);
                if !std::ptr::eq(car, &s.car)
                    && view.eye.distance(crate::road::lift(
                        crate::garage::CENTER,
                        crate::garage::floor(),
                    )) >= 150.
                {
                    continue;
                }
                let clip = job.map_or(plan.road_plane, |j| j.clip);
                let frustum = Frustum::from_matrix(view.vp);
                let inside = i == 0 && s.cockpit && std::ptr::eq(car, &s.car);
                for part in player_parts(car, body, hubs, inside, plan.light.winter.x) {
                    if frustum.classify(g.bounds[part.mesh].transformed(part.model))
                        == Visibility::Outside
                    {
                        continue;
                    }
                    let draw = ActorDraw {
                        mesh: part.mesh,
                        params: player_params(
                            plan,
                            view,
                            pass,
                            clip,
                            car,
                            part.model,
                            part.grime,
                            car.brake,
                            part.cockpit,
                            s.gate,
                        ),
                        instances: 1,
                    };
                    if i == 0 {
                        r.player_parts += 1;
                        r.main.push(draw)
                    } else {
                        r.reflected[i - 1].push(draw)
                    }
                }
            }
        }
        #[cfg(feature="npc-test")]
        {
            let mut shadow_count=0;
            for npc in &s.pedestrians {
                let part=Part{mesh:PEDESTRIAN+npc.mesh_frame(),model:npc.matrix(),grime:Vec4::ZERO,cockpit:false};
                let bound=g.bounds[part.mesh].transformed(part.model);
                if npc.distance<32. && shadow_count<crate::pedestrians::SHADOW_LIMIT && light_frustum.classify(bound)!=Visibility::Outside {
                    r.depth.push(shadow_draw(part,plan.light.light));shadow_count+=1;
                }
                for i in 0..=3 {
                    let job=if i==0{None}else{plan.job(ReflectionKind::ALL[i-1])};
                    if i>0 && (job.is_none()||npc.distance>20.){continue;}
                    let view=job.map_or(plan.view,|j|j.view);
                    if Frustum::from_matrix(view.vp).classify(bound)==Visibility::Outside{continue;}
                    let v=View{family:Family::Summer,..view};
                    let mut p=v.params(plan.light);
                    p.mat("model",part.model);
                    p.vec("clipPlane",plan.road_plane);
                    p.vec("windowClip",job.filter(|j|j.kind==ReflectionKind::Window).map_or(Vec4::ZERO,|j|j.clip));
                    p.vec("dynamics",Vec4::new(0.,(plan.light.film>0.08) as u8 as f32,0.,job.map_or(0,|j|j.kind.pass()) as f32));
                    let draw=ActorDraw{mesh:part.mesh,params:p,instances:1};
                    if i==0 {r.main.push(draw)}else{r.reflected[i-1].push(draw)}
                }
            }
        }
        if plan.view.family != Family::City {
            return r;
        }
        #[cfg(feature="meridian-greenway")]
        {
            let mut shadows=0;
            for rider in crate::meridian::greenway::riders(plan.view.eye,&cam_frustum,plan.view.clock).into_iter().take(s.bike_limit){
                let part=Part{mesh:BICYCLE+rider.frame,model:rider.matrix(),grime:Vec4::ZERO,cockpit:false};
                let bound=g.bounds[part.mesh].transformed(part.model);
                if rider.dist<28.&&shadows<2&&light_frustum.classify(bound)!=Visibility::Outside {
                    r.depth.push(shadow_draw(part,plan.light.light));shadows+=1;
                }
                for i in 0..=3 {
                    let job=if i==0{None}else{plan.job(ReflectionKind::ALL[i-1])};
                    if i>0&&(job.is_none()||rider.dist>22.){continue;}
                    let view=job.map_or(plan.view,|j|j.view);
                    if Frustum::from_matrix(view.vp).classify(bound)==Visibility::Outside{continue;}
                    let v=View{family:Family::Summer,..view};
                    let mut p=v.params(plan.light);
                    p.mat("model",part.model);
                    p.vec("clipPlane",plan.road_plane);
                    p.vec("windowClip",job.filter(|j|j.kind==ReflectionKind::Window).map_or(Vec4::ZERO,|j|j.clip));
                    p.vec("dynamics",Vec4::new(0.,(plan.light.film>0.08) as u8 as f32,0.,job.map_or(0,|j|j.kind.pass()) as f32));
                    let draw=ActorDraw{mesh:part.mesh,params:p,instances:1};
                    if i==0{r.main.push(draw)}else{r.reflected[i-1].push(draw)}
                }
            }
        }
        // Retain original instance grouping and exact source LOD cutovers.
        for i in 0..=3 {
            let job = if i == 0 {
                None
            } else {
                plan.job(ReflectionKind::ALL[i - 1])
            };
            if i > 0 && job.is_none() {
                continue;
            }
            let pass = job.map_or(0, |j| j.kind.pass());
            if pass == 3 {
                continue;
            }
            let view = job.map_or(plan.view, |j| j.view);
            let f = Frustum::from_matrix(view.vp);
            let mut groups: [Vec<(Vec4, Vec4)>; 27] = std::array::from_fn(|_| vec![]);
            let mut contacts = vec![];
            for (a, moving) in s
                .parked
                .iter()
                .map(|x| (x, false))
                .chain(s.moving.iter().map(|x| (x, true)))
            {
                let distance = a.pos.distance(view.eye.xz());
                if distance > if pass == 0 { 335. } else { 210. } {
                    continue;
                }
                if !f.sphere(crate::road::lift(a.pos, 6.95), 2.83) {
                    continue;
                }
                let lod = if pass == 0 && distance < 33. {
                    2
                } else if distance < 108. {
                    1
                } else {
                    0
                };
                let p = traffic_pose(a, moving, lod);
                groups[a.id % 9 * 3 + lod].push(p);
                if pass == 0 && distance < 76. {
                    contacts.push((p.0, Vec4::ZERO));
                }
                if i == 0 {
                    r.traffic_instances += 1;
                    if moving {
                        r.moving_visible += 1;
                    }
                }
            }
            let out = if i == 0 {
                &mut r.main
            } else {
                &mut r.reflected[i - 1]
            };
            if i == 0 {
                for batch in contacts.chunks(24) {
                    out.push(ActorDraw {
                        mesh: CONTACT,
                        params: traffic_params(plan, view, job, Family::CityContact, 0, batch),
                        instances: batch.len() as u32,
                    });
                }
            }
            for (idx, group) in groups.iter().enumerate() {
                let id = idx / 3;
                let lod = idx % 3;
                for batch in group.chunks(24) {
                    out.push(ActorDraw {
                        mesh: TRAFFIC + (id % 3) * 3 + lod,
                        params: traffic_params(plan, view, job, Family::City, id, batch),
                        instances: batch.len() as u32,
                    });
                }
            }
        }
        #[cfg(feature="meridian-transit")]
        transit_draws(&mut r,plan,s,&cam_frustum,&light_frustum);
        // All real shadow casters visible to the light, including cars behind
        // the camera. Moving traffic uses the same rotating wheel transform
        // as its color pass, not the old static-only parked shadow shortcut.
        let mut groups: [Vec<(Vec4, Vec4)>; 9] = std::array::from_fn(|_| vec![]);
        for (a, moving) in s
            .parked
            .iter()
            .map(|x| (x, false))
            .chain(s.moving.iter().map(|x| (x, true)))
        {
            if !light_frustum.sphere(crate::road::lift(a.pos, 6.95), 2.83) {
                continue;
            }
            let d = a.pos.distance(plan.view.eye.xz());
            let lod = if d < 33. {
                2
            } else if d < 108. {
                1
            } else {
                0
            };
            groups[(a.id % 3) * 3 + lod].push(traffic_pose(a, moving, lod));
            r.shadow_instances += 1;
            if !cam_frustum.sphere(crate::road::lift(a.pos, 6.95), 2.83) {
                r.offscreen_shadow += 1;
            }
        }
        for (idx, group) in groups.iter().enumerate() {
            for batch in group.chunks(24) {
                r.depth.push(ActorDraw {
                    mesh: TRAFFIC + idx,
                    params: traffic_params(
                        plan,
                        plan.view,
                        None,
                        Family::TrafficDepth,
                        idx / 3,
                        batch,
                    ),
                    instances: batch.len() as u32,
                });
            }
        }
        r
    }
}

#[derive(Clone, Copy)]
struct Scene {
    name: &'static str,
    model: Vehicle,
    pos: Vec2,
    yaw: f32,
    family: Family,
    weather: u8,
    wet: bool,
    ticks: usize,
    camera: i32,
}
fn scenes() -> Vec<Scene> {
    use crate::road::START;
    use glam::vec2;
    vec![
        Scene {
            name: "panther-coast",
            model: Vehicle::Panther,
            pos: START,
            yaw: 0.,
            family: Family::Summer,
            weather: 2,
            wet: false,
            ticks: 64,
            camera: 0,
        },
        Scene {
            name: "panther-wet",
            model: Vehicle::Panther,
            pos: vec2(236., 152.),
            yaw: 0.,
            family: Family::Summer,
            weather: 2,
            wet: true,
            ticks: 110,
            camera: 0,
        },
        Scene {
            name: "panther-cockpit",
            model: Vehicle::Panther,
            pos: vec2(236., 152.),
            yaw: 0.,
            family: Family::Summer,
            weather: 2,
            wet: false,
            ticks: 32,
            camera: 2,
        },
        Scene {
            name: "x6-bridge",
            model: Vehicle::X6,
            pos: vec2(390., 175.),
            yaw: 1.57,
            family: Family::Summer,
            weather: 2,
            wet: false,
            ticks: 90,
            camera: 0,
        },
        Scene {
            name: "x6-village",
            model: Vehicle::X6,
            pos: vec2(580., 175.),
            yaw: 1.57,
            family: Family::Summer,
            weather: 2,
            wet: false,
            ticks: 100,
            camera: 0,
        },
        Scene {
            name: "x6-quarry",
            model: Vehicle::X6,
            pos: vec2(1479., 201.),
            yaw: 1.57,
            family: Family::Summer,
            weather: 2,
            wet: false,
            ticks: 50,
            camera: 0,
        },
        Scene {
            name: "x6-winter",
            model: Vehicle::X6,
            pos: vec2(3230., 1152.),
            yaw: 1.57,
            family: Family::Winter,
            weather: 2,
            wet: true,
            ticks: 65,
            camera: 0,
        },
        Scene {
            name: "garage-both",
            model: Vehicle::Panther,
            pos: vec2(551., 202.8),
            yaw: -1.57,
            family: Family::Summer,
            weather: 2,
            wet: false,
            ticks: 0,
            camera: 0,
        },
        Scene {
            name: "city-day",
            model: Vehicle::Panther,
            pos: vec2(106., -1894.),
            yaw: 0.,
            family: Family::City,
            weather: 2,
            wet: false,
            ticks: 100,
            camera: 0,
        },
        Scene {
            name: "city-rain",
            model: Vehicle::X6,
            pos: vec2(106., -2160.),
            yaw: 0.,
            family: Family::City,
            weather: 5,
            wet: true,
            ticks: 110,
            camera: 0,
        },
        Scene {
            name: "city-night",
            model: Vehicle::Panther,
            pos: vec2(247., -2050.),
            yaw: 0.,
            family: Family::City,
            weather: 4,
            wet: false,
            ticks: 115,
            camera: 0,
        },
    ]
}
fn setup_game(g: &mut crate::Game, s: Scene) {
    // Real physics and real production camera; only initial scene location and
    // normal input differ, no replacement model or scripted mesh animation.
    let mut pos = s.pos;
    let mut f = crate::road::forward(s.yaw);
    if s.family != Family::City && s.name != "garage-both" {
        let p = g.world.nearest(pos);
        pos = p.pos;
        if p.dir.dot(f) < 0. {
            f = -p.dir
        } else {
            f = p.dir;
        }
        pos += crate::road::right(f) * 1.1;
    }
    let yaw = crate::road::heading(f);
    g.car = Car::on_surface_model(&g.world, pos, yaw, s.model);
    g.world.wet = s.wet;
    g.climate.preset(s.weather as usize);
    g.world.city_wet = g.climate.film;
    g.world.traffic = Default::default();
    g.clock = 0.;
    g.keys = 0;
    g.touches.clear();
    g.input = Default::default();
    g.acc = 0.;
    g.motion = Default::default();
    g.view_yaw = yaw;
    g.view_pitch = g.car.ride.pitch.atan();
    g.orbit = 0.;
    g.look_up = 0.;
    g.camera = s.camera;
    g.paused = false;
    g.drift = false;
    for _ in 0..180 {
        g.advance(crate::physics::DT);
    }
    if s.ticks > 0 {
        g.key(0, true);
        for _ in 0..s.ticks {
            g.advance(crate::physics::DT);
        }
        g.key(0, false);
    }
}
pub(super) fn snapshot(
    g: &crate::Game,
    name: &'static str,
    f: Family,
    weather: u8,
    parked: &[Visible],
) -> (View, ActorSnapshot) {
    let (eye, dir, vp, body, fov) =
        crate::render::engine2_vehicle_camera(g, WIDTH as f32 / HEIGHT as f32);
    let view = View {
        family: f,
        name,
        eye,
        dir,
        vp,
        wet: g.world.wet,
        climate: weather,
        clock: g.clock,
        fov,
        aspect: WIDTH as f32 / HEIGHT as f32,
        live_climate: None,
    };
    let mut snapshot=ActorSnapshot::from_game(g,body,parked);
    #[cfg(feature="npc-test")]
    {snapshot.pedestrians=g.crowd.visible(&g.world,g.car.pos,view.eye,&Frustum::from_matrix(view.vp),g.clock);}
    (view,snapshot)
}
pub(super) fn live_snapshot(
    game: &crate::Game, family: Family, width: u32, height: u32, parked: &[Visible],
) -> (View, ActorSnapshot) {
    let aspect = width as f32 / height as f32;
    let (eye, dir, vp, body, fov) = crate::render::engine2_vehicle_camera(game, aspect);
    let view=View { family, name:"live-game",eye,dir,vp,wet:game.world.wet,
        climate:game.climate.mode as u8,clock:game.clock,fov,aspect,live_climate:Some(game.climate) };
    let mut snapshot=ActorSnapshot::from_game(game,body,parked);
    #[cfg(feature="npc-test")]
    {snapshot.pedestrians=game.crowd.visible(&game.world,game.car.pos,eye,&Frustum::from_matrix(vp),game.clock);}
    (view,snapshot)
}
#[cfg(target_os = "linux")]
fn motion_sequence<'a>(
    game: &mut crate::Game,
    view: View,
    initial: &ActorSnapshot,
    prepared: &indexed::PreparedWorld,
    surfaces: &SurfaceGeometry,
    geometry: &ActorGeometry,
    parked: &[Visible],
    candidates: &[Candidate],
    distances: &[f32],
    shadows: &[Candidate],
    vk: &mut gpu::MaterialRenderer<'a>,
    gl: &mut gles::Reference,
    mesh: &gpu::GpuMesh<'a>,
    reference: &gles::Mesh,
    before: &[u8],
    before_no_shadow: &[u8],
    output: &std::path::Path,
) -> LabResult<()> {
    let mask = |a: &[u8], b: &[u8]| {
        a.chunks_exact(4)
            .zip(b.chunks_exact(4))
            .map(|(x, y)| x[..3] != y[..3])
            .collect::<Vec<_>>()
    };
    let mut last_mask = mask(before, before_no_shadow);
    let mut changed = 0usize;
    let mut removed = 0usize;
    let mut worst = 0f64;
    let mut min8 = 100f64;
    let mut min32 = 100f64;
    let mut caches = 0;
    let mut last_pixels = before.to_vec();
    let mut max_wheel_delta = 0f32;
    let mut traffic_motion = false;
    let mut prev = initial.clone();
    for i in 0..4 {
        game.key(0, true);
        for _ in 0..12 {
            game.advance(crate::physics::DT);
        }
        game.key(0, false);
        let (_, s) = snapshot(game, view.name, view.family, view.climate, parked);
        let fixed = View {
            clock: game.clock,
            ..view
        }; // keep the light projection identical
        let plan = FramePlan::for_car(
            &game.world,
            prepared,
            surfaces,
            fixed,
            candidates,
            distances,
            Some(&s.car),
        );
        let passes = ActorPasses::new(&plan, &s, geometry);
        let a = gl.render_actor_frame(reference, candidates, shadows, &plan, &passes, true)?;
        let b = vk.render_actor_frame(mesh, candidates, shadows, &plan, &passes, true)?;
        if vk.last_shadow_cache_hit() {
            caches += 1;
        } else {
            return Err("fixed camera static depth unexpectedly rebuilt".into());
        }
        let off = vk.render_actor_frame(mesh, candidates, shadows, &plan, &passes, false)?;
        let current_mask = mask(&b, &off);
        changed += last_mask
            .iter()
            .zip(&current_mask)
            .filter(|(x, y)| x != y)
            .count();
        removed += last_mask
            .iter()
            .zip(&current_mask)
            .filter(|(x, y)| **x && !**y)
            .count();
        last_mask = current_mask;
        let mut sum = 0u64;
        let mut good8 = 0;
        let mut good32 = 0;
        for (x, y) in a.chunks_exact(4).zip(b.chunks_exact(4)) {
            let d = [
                x[0].abs_diff(y[0]),
                x[1].abs_diff(y[1]),
                x[2].abs_diff(y[2]),
            ];
            sum += d.iter().map(|&x| x as u64).sum::<u64>();
            if d.iter().all(|&x| x <= 8) {
                good8 += 1
            }
            if d.iter().all(|&x| x <= 32) {
                good32 += 1
            }
        }
        let n = (WIDTH * HEIGHT) as f64;
        worst = worst.max(sum as f64 / (n * 3.));
        min8 = min8.min(good8 as f64 * 100. / n);
        min32 = min32.min(good32 as f64 * 100. / n);
        max_wheel_delta = max_wheel_delta.max(
            s.car
                .wheels
                .iter()
                .zip(&prev.car.wheels)
                .map(|(x, y)| (x.angle - y.angle).abs())
                .fold(0., f32::max),
        );
        traffic_motion |= s
            .moving
            .iter()
            .zip(&prev.moving)
            .any(|(x, y)| x.pos.distance(y.pos) > 0.05 && (x.angle - y.angle).abs() > 0.001);
        prev = s;
        last_pixels = b;
        write_ppm(
            &output.join(format!("{}-motion-{}-vulkan.ppm", view.name, i)),
            &last_pixels,
        )?;
    }
    println!("MOTION {} samples=4 static_cache_hits={} wheel_delta={:.5} traffic_motion={} shadow_mask_changed={} shadow_mask_cleared={} mean_max={:.6} min8={:.6} min32={:.6}",view.name,caches,max_wheel_delta,traffic_motion,changed,removed,worst,min8,min32);
    if max_wheel_delta < 0.05
        || changed < 100
        || removed < 50
        || last_pixels == before
        || worst > 1.5
        || min8 < 95.
        || min32 < 99.5
        || (view.family == Family::City && !traffic_motion)
    {
        return Err(format!(
            "{} moving actor / stale-shadow parity failed",
            view.name
        ));
    }
    Ok(())
}
#[cfg(target_os = "linux")]
#[derive(Debug)]
pub struct VehicleEvidence {
    pub scene: &'static str,
    pub main_draws: usize,
    pub actor_parts: usize,
    pub traffic_instances: usize,
    pub moving_visible: usize,
    pub shadow_instances: usize,
    pub offscreen_shadow: usize,
    pub body_changed_pixels: usize,
    pub dynamic_shadow_changed_pixels: usize,
    pub shadow_effect_outside_actor_pixels: usize,
    pub static_cache_reused: bool,
    pub speed_kmh: f32,
    pub mean_abs_rgb: f64,
    pub within_8_pct: f64,
    pub within_32_pct: f64,
    pub exact_pct: f64,
}
#[cfg(target_os = "linux")]
pub fn compare_vehicle_passes(
    output: &std::path::Path,
    only: Option<&str>,
) -> LabResult<Vec<VehicleEvidence>> {
    std::fs::create_dir_all(output).map_err(err)?;
    let ctx = Context::new()?;
    let mut game = crate::Game::new();
    let prepared = indexed::prepare(game.first_map.take().expect("original first map"), false);
    let surfaces = SurfaceGeometry::new();
    let geometry = ActorGeometry::new();
    let parked = crate::meridian::engine2_parked();
    let mut vk = gpu::MaterialRenderer::new(&ctx)?;
    vk.enable_surfaces(&game.world, &surfaces)?;
    vk.enable_actors(&geometry)?;
    let mut gl = gles::Reference::new()?;
    gl.enable_surfaces(&game.world, &surfaces)?;
    gl.enable_actors(&geometry)?;
    let vk_world = vk.mesh(&prepared.geometry)?;
    let gl_world = gles::Mesh::new(&prepared.geometry);
    let mut evidence = vec![];
    for scene in scenes() {
        if only.is_some_and(|s| s != scene.name) {
            continue;
        }
        setup_game(&mut game, scene);
        let (v, s) = snapshot(&game, scene.name, scene.family, scene.weather, &parked);
        let city;
        let (g, candidates, distances) = if v.family == Family::City {
            city = crate::meridian::engine2_opaque_geometry_with_distances(v.eye);
            (&city.0, city.1, city.2)
        } else {
            (
                &prepared.geometry,
                world_candidates(&prepared, v, false),
                vec![],
            )
        };
        let shadows = if v.family == Family::City {
            candidates.clone()
        } else {
            world_candidates(&prepared, v, true)
        };
        let city_gpu;
        let city_gl;
        let (mesh, reference) = if v.family == Family::City {
            city_gpu = vk.mesh(g)?;
            city_gl = gles::Mesh::new(g);
            (&city_gpu, &city_gl)
        } else {
            (&vk_world, &gl_world)
        };
        let plan = FramePlan::for_car(
            &game.world,
            &prepared,
            &surfaces,
            v,
            &candidates,
            &distances,
            Some(&s.car),
        );
        let actors = ActorPasses::new(&plan, &s, &geometry);
        let a = gl.render_actor_frame(reference, &candidates, &shadows, &plan, &actors, true)?;
        let b = vk.render_actor_frame(mesh, &candidates, &shadows, &plan, &actors, true)?;
        let without = vk.render_actor_frame(mesh, &candidates, &shadows, &plan, &actors, false)?;
        let cached = vk.last_shadow_cache_hit();
        let no_actors = vk.render_surface_frame(mesh, &candidates, &shadows, &plan, true, true)?;
        let repeated = vk.render_actor_frame(mesh, &candidates, &shadows, &plan, &actors, true)?;
        if repeated != b || !cached || !vk.last_shadow_cache_hit() {
            return Err(format!(
                "{} static shadow cache or actor scene round trip changed",
                v.name
            ));
        }
        let mut sum = 0u64;
        let mut good8 = 0;
        let mut good32 = 0;
        let mut exact = 0;
        let mut body = 0;
        let mut shadow = 0;
        let mut outside = 0;
        for (((x, y), z), blank) in a
            .chunks_exact(4)
            .zip(b.chunks_exact(4))
            .zip(without.chunks_exact(4))
            .zip(no_actors.chunks_exact(4))
        {
            let diff = [
                x[0].abs_diff(y[0]),
                x[1].abs_diff(y[1]),
                x[2].abs_diff(y[2]),
            ];
            sum += diff.iter().map(|&v| v as u64).sum::<u64>();
            if diff.iter().all(|&v| v <= 8) {
                good8 += 1
            }
            if diff.iter().all(|&v| v <= 32) {
                good32 += 1
            }
            if diff == [0, 0, 0] {
                exact += 1
            }
            let actor = z[..3] != blank[..3];
            let ds = y[..3] != z[..3];
            if actor {
                body += 1
            }
            if ds {
                shadow += 1
            }
            if ds && !actor {
                outside += 1
            }
        }
        let n = (WIDTH * HEIGHT) as f64;
        let e = VehicleEvidence {
            scene: v.name,
            main_draws: actors.main.len(),
            actor_parts: actors.player_parts,
            traffic_instances: actors.traffic_instances,
            moving_visible: actors.moving_visible,
            shadow_instances: actors.shadow_instances,
            offscreen_shadow: actors.offscreen_shadow,
            body_changed_pixels: body,
            dynamic_shadow_changed_pixels: shadow,
            shadow_effect_outside_actor_pixels: outside,
            static_cache_reused: cached,
            speed_kmh: s.car.speed() * 3.6,
            mean_abs_rgb: sum as f64 / (n * 3.),
            within_8_pct: good8 as f64 / n * 100.,
            within_32_pct: good32 as f64 / n * 100.,
            exact_pct: exact as f64 / n * 100.,
        };
        println!("VEHICLE {e:?}");
        for (label, pixels) in [
            ("gles", &a),
            ("vulkan", &b),
            ("without-dynamic-shadow", &without),
            ("without-actors", &no_actors),
        ] {
            write_ppm(&output.join(format!("{}-{label}.ppm", v.name)), pixels)?;
        }
        if e.body_changed_pixels < 300
            || e.mean_abs_rgb > 1.5
            || e.within_8_pct < 95.
            || e.within_32_pct < 99.5
        {
            return Err(format!("{} vehicle parity failed {e:?}", v.name));
        }
        evidence.push(e);
        if matches!(v.name, "panther-coast" | "city-day") {
            motion_sequence(
                &mut game,
                v,
                &s,
                &prepared,
                &surfaces,
                &geometry,
                &parked,
                &candidates,
                &distances,
                &shadows,
                &mut vk,
                &mut gl,
                mesh,
                reference,
                &b,
                &without,
                output,
            )?;
        }
    }
    if evidence.is_empty() {
        return Err("no vehicle views selected".into());
    }
    if only.is_none() {
        if !evidence
            .iter()
            .any(|e| e.shadow_effect_outside_actor_pixels > 100 && e.scene.starts_with("panther"))
            || !evidence
                .iter()
                .any(|e| e.shadow_effect_outside_actor_pixels > 100 && e.scene.starts_with("x6"))
            || !evidence
                .iter()
                .any(|e| e.moving_visible > 0 && e.offscreen_shadow > 0)
        {
            return Err("missing moving traffic or real cast shadow".into());
        }
    }
    Ok(evidence)
}
pub fn render_offscreen_vehicle_scene(scene_index: usize) -> LabResult<Vec<u8>> {
    let ctx = Context::new()?;
    let mut game = crate::Game::new();
    let prepared = indexed::prepare(game.first_map.take().ok_or("missing map")?, false);
    let surfaces = SurfaceGeometry::new();
    let geometry = ActorGeometry::new();
    let parked = crate::meridian::engine2_parked();
    let mut vk = gpu::MaterialRenderer::new(&ctx)?;
    vk.enable_surfaces(&game.world, &surfaces)?;
    vk.enable_actors(&geometry)?;
    let scene = *scenes().get(scene_index).ok_or("invalid vehicle scene")?;
    setup_game(&mut game, scene);
    let (v, s) = snapshot(&game, scene.name, scene.family, scene.weather, &parked);
    let city;
    let (g, candidates, distances) = if v.family == Family::City {
        city = crate::meridian::engine2_opaque_geometry_with_distances(v.eye);
        (&city.0, city.1, city.2)
    } else {
        (
            &prepared.geometry,
            world_candidates(&prepared, v, false),
            vec![],
        )
    };
    let shadows = if v.family == Family::City {
        candidates.clone()
    } else {
        world_candidates(&prepared, v, true)
    };
    let plan = FramePlan::for_car(
        &game.world,
        &prepared,
        &surfaces,
        v,
        &candidates,
        &distances,
        Some(&s.car),
    );
    let actors = ActorPasses::new(&plan, &s, &geometry);
    let mesh = vk.mesh(g)?;
    vk.render_actor_frame(&mesh, &candidates, &shadows, &plan, &actors, true)
}
#[cfg(all(target_os = "android", feature = "android-vulkan-material-lab"))]
#[no_mangle]
pub extern "C" fn veyra_vehicle_lab_probe(scene_index: u32) -> i32 {
    match std::panic::catch_unwind(|| render_offscreen_vehicle_scene(scene_index as usize)) {
        Ok(Ok(p)) if p.len() == (WIDTH * HEIGHT * 4) as usize => 0,
        _ => -1,
    }
}

fn botanical_views() -> Vec<Scene> {
    let all = scenes();
    let mut selected = vec![all[0], all[4], all[6], all[8]];
    selected.push(Scene {
        name: "forest-trail",
        model: Vehicle::X6,
        pos: glam::vec2(1658., 160.),
        yaw: 0.,
        family: Family::Summer,
        weather: 2,
        wet: false,
        ticks: 12,
        camera: 0,
    });
    selected.push(Scene {
        name: "forest-rain",
        model: Vehicle::Panther,
        pos: glam::vec2(1658., 160.),
        yaw: 0.,
        family: Family::Summer,
        weather: 5,
        wet: true,
        ticks: 12,
        camera: 0,
    });
    selected.push(Scene {
        name: "village-meadow",
        model: Vehicle::X6,
        pos: glam::vec2(650., 175.),
        yaw: 1.57,
        family: Family::Summer,
        weather: 2,
        wet: false,
        ticks: 0,
        camera: 0,
    });
    let park = crate::meridian::address(8 * 14 + 6).center;
    selected.push(Scene {
        name: "city-park",
        model: Vehicle::Panther,
        pos: park + glam::vec2(-66., -40.),
        yaw: 0.,
        family: Family::City,
        weather: 2,
        wet: false,
        ticks: 14,
        camera: 0,
    });
    selected.push(Scene {
        name: "meadow-detail",
        model: Vehicle::X6,
        pos: glam::vec2(650., 175.),
        yaw: 1.57,
        family: Family::Summer,
        weather: 2,
        wet: false,
        ticks: 0,
        camera: 0,
    });
    selected
}
fn render_botanical_batch(
    enhanced: bool,
    only: Option<usize>,
    mut output: impl FnMut(&str, &str, &[u8]) -> LabResult<()>,
) -> LabResult<Vec<u8>> {
    let ctx = Context::new()?;
    let mut game = crate::Game::new();
    let mut map = game.first_map.take().ok_or("missing map")?;
    let stats = if enhanced {
        vegetation::shape_canopies(&mut map)
    } else {
        Default::default()
    };
    println!(
        "BOTANICAL enhanced={enhanced} cards={} conifer_fans={} extra_triangles={}",
        stats.cards, stats.conifer_fans, stats.extra_triangles
    );
    let prepared = indexed::prepare(map, false);
    let surfaces = SurfaceGeometry::new();
    let geometry = ActorGeometry::new();
    let parked = crate::meridian::engine2_parked();
    let mut vk = gpu::MaterialRenderer::with_botanical(&ctx, enhanced)?;
    vk.enable_surfaces(&game.world, &surfaces)?;
    vk.enable_actors(&geometry)?;
    if enhanced {
        vk.enable_grass()?;
    }
    let grass = GrassScene::new(&prepared.meadow);
    let common = vk.mesh(&prepared.geometry)?;
    let mut last = vec![];
    for (index, scene) in botanical_views().into_iter().enumerate() {
        if only.is_some_and(|i| i != index) {
            continue;
        }
        setup_game(&mut game, scene);
        let (mut v, s) = snapshot(&game, scene.name, scene.family, scene.weather, &parked);
        if scene.name == "city-park" {
            let park = crate::meridian::address(8 * 14 + 6).center;
            let eye = crate::road::lift(park + glam::vec2(-35., -26.), 8.1);
            let look = crate::road::lift(park + glam::vec2(6., 12.), 8.4);
            v = View::new(Family::City, scene.name, eye, look, WIDTH, HEIGHT);
            v.clock = game.clock;
        }
        if scene.name == "meadow-detail" {
            // Actual world-rooted patch, close inspection lens. No generated
            // reference scene: retain physics car, terrain and all materials.
            let root = prepared
                .meadow
                .iter()
                .flat_map(|p| p.seeds.iter())
                .map(|seed| Vec3::from(seed.p))
                .filter(|p| p.xz().distance(s.car.pos) < 22. && p.xz().distance(s.car.pos) > 9.5)
                .min_by(|a, b| {
                    a.xz()
                        .distance_squared(s.car.pos + glam::vec2(-6., -13.))
                        .total_cmp(&b.xz().distance_squared(s.car.pos + glam::vec2(-6., -13.)))
                })
                .ok_or("no meadow inspection roots")?;
            let eye = root + Vec3::new(-2.4, 0.72, -0.7);
            v = View::new(
                Family::Summer,
                scene.name,
                eye,
                root + Vec3::new(1.8, 0.45, 2.2),
                WIDTH,
                HEIGHT,
            );
            v.clock = game.clock;
        }
        let city;
        let (g, candidates, distances) = if v.family == Family::City {
            city = crate::meridian::engine2_opaque_geometry_botanical(v.eye, enhanced);
            (&city.0, city.1, city.2)
        } else {
            (
                &prepared.geometry,
                world_candidates(&prepared, v, false),
                vec![],
            )
        };
        let shadow = if v.family == Family::City {
            candidates.clone()
        } else {
            world_candidates(&prepared, v, true)
        };
        let citymesh;
        let mesh = if v.family == Family::City {
            citymesh = vk.mesh(g)?;
            &citymesh
        } else {
            &common
        };
        let plan = FramePlan::for_car(
            &game.world,
            &prepared,
            &surfaces,
            v,
            &candidates,
            &distances,
            Some(&s.car),
        );
        let actors = ActorPasses::new(&plan, &s, &geometry);
        let frame = grass.frame(&plan);
        if enhanced {
            vk.set_grass(&frame)?;
        }
        let t = std::time::Instant::now();
        let b = vk.render_actor_frame(mesh, &candidates, &shadow, &plan, &actors, true)?;
        let ms = t.elapsed().as_secs_f64() * 1000.;
        println!("BOTANICAL {} enhanced={enhanced} patches={} seeds={} near={} shadow_seeds={} upload_bytes={} triangles={} first_ms={ms:.2}",v.name,frame.examined,frame.seeds.len(),frame.near,frame.casters.len(),(frame.seeds.len()+frame.casters.len())*20,frame.near as usize*72+frame.seeds.len()*4);
        output(v.name, if enhanced { "botanical" } else { "previous" }, &b)?;
        if enhanced {
            let reused = vk.render_actor_frame(mesh, &candidates, &shadow, &plan, &actors, true)?;
            if b != reused {
                return Err(format!("{} repeated botanical frame changed", v.name));
            }
            let mut no_shadow = grass.frame(&plan);
            no_shadow.casters.clear();
            vk.set_grass(&no_shadow)?;
            let unshaded =
                vk.render_actor_frame(mesh, &candidates, &shadow, &plan, &actors, true)?;
            let cast_pixels = b
                .chunks_exact(4)
                .zip(unshaded.chunks_exact(4))
                .filter(|(a, b)| a[..3] != b[..3])
                .count();
            println!("BOTANICAL {} cast_shadow_pixels={cast_pixels}", v.name);
            output(v.name, "without-grass-shadow", &unshaded)?;
            let mut no = grass.frame(&plan);
            no.seeds.clear();
            no.casters.clear();
            no.near = 0;
            vk.set_grass(&no)?;
            let bare = vk.render_actor_frame(mesh, &candidates, &shadow, &plan, &actors, true)?;
            let changed = b
                .chunks_exact(4)
                .zip(bare.chunks_exact(4))
                .filter(|(a, b)| a[..3] != b[..3])
                .count();
            output(v.name, "without-meadow", &bare)?;
            let mut motion = plan.clone();
            motion.view.clock += 0.7;
            let wind = grass.frame(&motion);
            vk.set_grass(&wind)?;
            // Keep the rest of the frame fixed to isolate animated grass.
            let moved = vk.render_actor_frame(mesh, &candidates, &shadow, &plan, &actors, true)?;
            let wind_pixels = b
                .chunks_exact(4)
                .zip(moved.chunks_exact(4))
                .filter(|(a, b)| a[..3] != b[..3])
                .count();
            println!(
                "BOTANICAL {} meadow_pixels={changed} wind_pixels={wind_pixels} cache={}",
                v.name,
                vk.last_shadow_cache_hit()
            );
            if !frame.seeds.is_empty() && changed > 30 && wind_pixels == 0 {
                return Err("grass wind not rendered".into());
            }
        }
        last = b;
    }
    if last.is_empty() {
        return Err("invalid botanical scene".into());
    }
    Ok(last)
}
pub fn render_offscreen_botanical_scene(scene_index: usize) -> LabResult<Vec<u8>> {
    render_botanical_batch(true, Some(scene_index), |_, _, _| Ok(()))
}
#[cfg(target_os = "linux")]
pub fn compare_botanical_scenes(output: &std::path::Path) -> LabResult<usize> {
    std::fs::create_dir_all(output).map_err(err)?;
    for enhanced in [false, true] {
        render_botanical_batch(enhanced, None, |name, kind, pixels| {
            write_ppm(&output.join(format!("{name}-{kind}.ppm")), pixels)
        })?;
    }
    Ok(botanical_views().len())
}
#[cfg(all(target_os = "android", feature = "android-vulkan-material-lab"))]
#[no_mangle]
pub extern "C" fn veyra_botanical_lab_probe(scene_index: u32) -> i32 {
    match std::panic::catch_unwind(|| render_offscreen_botanical_scene(scene_index as usize)) {
        Ok(Ok(p)) if p.len() == (WIDTH * HEIGHT * 4) as usize => 0,
        _ => -1,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EffectDrive {
    Coast,
    Dirt,
    Drift,
    WetDirt,
    Rain,
    ParkedRain,
    Snow,
    Covered,
}
#[derive(Clone, Copy)]
struct EffectScene {
    scene: Scene,
    drive: EffectDrive,
    speed: f32,
    samples: [usize; 4],
}
fn effect_scenes() -> Vec<EffectScene> {
    use glam::vec2;
    let base = scenes();
    let make = |name, model, pos, yaw, family, weather, wet, drive, speed, samples| EffectScene {
        scene: Scene {
            name,
            model,
            pos,
            yaw,
            family,
            weather,
            wet,
            ticks: 0,
            camera: 0,
        },
        drive,
        speed,
        samples,
    };
    vec![
        make(
            "clean-coast",
            Vehicle::Panther,
            base[0].pos,
            0.,
            Family::Summer,
            2,
            false,
            EffectDrive::Coast,
            12.,
            [48, 72, 96, 120],
        ),
        make(
            "forest-dust",
            Vehicle::X6,
            vec2(1658., 160.),
            0.,
            Family::Summer,
            2,
            false,
            EffectDrive::Dirt,
            13.,
            [66, 90, 114, 138],
        ),
        make(
            "quarry-dust",
            Vehicle::X6,
            vec2(1479., 201.),
            1.57,
            Family::Summer,
            2,
            false,
            EffectDrive::Dirt,
            11.,
            [66, 90, 114, 138],
        ),
        make(
            "plaza-drift",
            Vehicle::Panther,
            crate::road::PLAZA + vec2(-20., 19.),
            0.,
            Family::Summer,
            2,
            false,
            EffectDrive::Drift,
            18.,
            [98, 116, 136, 156],
        ),
        make(
            "wet-forest",
            Vehicle::X6,
            vec2(1658., 160.),
            0.,
            Family::Summer,
            5,
            true,
            EffectDrive::WetDirt,
            13.,
            [66, 90, 114, 138],
        ),
        make(
            "city-rain",
            Vehicle::X6,
            vec2(106., -2160.),
            0.,
            Family::City,
            5,
            true,
            EffectDrive::Rain,
            15.,
            [96, 120, 144, 168],
        ),
        make(
            "parked-rain",
            Vehicle::Panther,
            vec2(106., -1894.),
            0.,
            Family::City,
            5,
            true,
            EffectDrive::ParkedRain,
            0.,
            [96, 144, 192, 240],
        ),
        make(
            "winter-powder",
            Vehicle::X6,
            vec2(3230., 1152.),
            1.57,
            Family::Winter,
            2,
            true,
            EffectDrive::Snow,
            11.,
            [66, 90, 114, 138],
        ),
        make(
            "covered-garage",
            Vehicle::Panther,
            crate::garage::vehicle_slot(Vehicle::Panther),
            1.57,
            Family::Summer,
            2,
            true,
            EffectDrive::Covered,
            0.,
            [48, 72, 96, 120],
        ),
    ]
}
fn setup_effect_drive(game: &mut crate::Game, case: EffectScene) {
    setup_game(game, case.scene);
    if matches!(case.drive, EffectDrive::Drift | EffectDrive::Covered) {
        game.car = Car::on_surface_model(
            &game.world,
            case.scene.pos,
            case.scene.yaw,
            case.scene.model,
        );
        game.view_yaw = case.scene.yaw;
        for _ in 0..120 {
            game.advance(crate::physics::DT);
        }
    }
    // Controlled rolling initial condition as in the existing handling
    // regressions. From here the actual Game::advance and normal key inputs
    // drive every wheel, body pose, rain film and camera.
    let dir = crate::road::forward(game.car.yaw);
    game.car.vel = dir * case.speed;
    game.car.gear = if case.speed > 16. {
        2
    } else if case.speed > 10. {
        1
    } else {
        0
    };
    game.car.rpm = if case.speed > 16. { 3400. } else { 2200. };
    for (i, w) in game.car.wheels.iter_mut().enumerate() {
        w.omega = case.speed / game.car.model.rolling_radius(i);
    }
    if case.drive == EffectDrive::Drift {
        game.drift = true;
        game.orbit = 0.78;
    } else if matches!(
        case.drive,
        EffectDrive::Dirt | EffectDrive::WetDirt | EffectDrive::Rain | EffectDrive::Snow
    ) {
        game.orbit = 0.53;
    }
    if case.drive == EffectDrive::Covered {
        game.world.garage_open = 1.;
    }
}
fn effect_controls(game: &mut crate::Game, drive: EffectDrive, tick: usize) {
    let gas = match drive {
        EffectDrive::Dirt | EffectDrive::WetDirt | EffectDrive::Rain | EffectDrive::Snow => {
            tick < 112
        }
        EffectDrive::Drift => tick < 138,
        _ => false,
    };
    game.key(0, gas);
    if drive == EffectDrive::Drift {
        game.key(3, (26..103).contains(&tick));
        game.key(2, (103..136).contains(&tick));
        game.key(4, (64..108).contains(&tick));
    }
}
fn render_effect_motion(
    only: Option<usize>,
    clip: bool,
    mut output: impl FnMut(&str, &str, &[u8]) -> LabResult<()>,
) -> LabResult<Vec<u8>> {
    use particles::{Kind, System};
    let ctx = Context::new()?;
    let mut game = crate::Game::new();
    let mut map = game.first_map.take().ok_or("missing map")?;
    let _ = vegetation::shape_canopies(&mut map);
    let prepared = indexed::prepare(map, false);
    let surfaces = SurfaceGeometry::new();
    let geometry = ActorGeometry::new();
    let parked = crate::meridian::engine2_parked();
    let mut vk = gpu::MaterialRenderer::with_botanical(&ctx, true)?;
    vk.enable_surfaces(&game.world, &surfaces)?;
    vk.enable_actors(&geometry)?;
    vk.enable_grass()?;
    vk.enable_particles()?;
    let grass = GrassScene::new(&prepared.meadow);
    let common = vk.mesh(&prepared.geometry)?;
    let mut last = vec![];
    for (index, case) in effect_scenes().into_iter().enumerate() {
        if only.is_some_and(|i| i != index)
            || (clip && only.is_none() && ![1, 3, 5].contains(&index))
        {
            continue;
        }
        setup_effect_drive(&mut game, case);
        let mut fx = System::default();
        let start = game.car.pos;
        let mut last_snapshot = None::<Vec3>;
        let mut pixel_peak = 0;
        let mut peak = 0;
        let mut visible_peak = 0;
        let mut motion = 0f32;
        let mut sim_time = std::time::Duration::ZERO;
        let mut real_ticks = 0;
        let mut captured = 0;
        let end = if clip {
            case.samples[3] + 50
        } else {
            case.samples[3]
        };
        for tick in 0..=end {
            effect_controls(&mut game, case.drive, tick);
            if clip {
                game.orbit = match case.drive {
                    EffectDrive::Drift => 0.90,
                    EffectDrive::Dirt => 0.64,
                    EffectDrive::Rain => 0.48,
                    _ => 0.,
                };
            }
            let before = game.clock;
            game.advance(crate::physics::DT);
            if game.clock > before {
                let time = std::time::Instant::now();
                fx.tick(&game.world, &game.car, game.climate);
                sim_time += time.elapsed();
                real_ticks += 1;
            }
            if if clip {
                tick < 30 || tick % 5 != 0
            } else {
                !case.samples.contains(&tick)
            } {
                continue;
            }
            let (v, s) = snapshot(
                &game,
                case.scene.name,
                case.scene.family,
                case.scene.weather,
                &parked,
            );
            if let Some(prev) = last_snapshot {
                motion += prev.distance(v.eye);
            }
            last_snapshot = Some(v.eye);
            let city;
            let (g, candidates, distances) = if v.family == Family::City {
                city = crate::meridian::engine2_opaque_geometry_botanical(v.eye, true);
                (&city.0, city.1, city.2)
            } else {
                (
                    &prepared.geometry,
                    world_candidates(&prepared, v, false),
                    vec![],
                )
            };
            let shadows = if v.family == Family::City {
                candidates.clone()
            } else {
                world_candidates(&prepared, v, true)
            };
            let city_gpu;
            let mesh = if v.family == Family::City {
                city_gpu = vk.mesh(g)?;
                &city_gpu
            } else {
                &common
            };
            let plan = FramePlan::for_car(
                &game.world,
                &prepared,
                &surfaces,
                v,
                &candidates,
                &distances,
                Some(&s.car),
            );
            let passes = ActorPasses::new(&plan, &s, &geometry);
            vk.set_grass(&grass.frame(&plan))?;
            let frame = fx.frame(&plan);
            let live = fx.live();
            peak = peak.max(live.iter().sum::<usize>());
            visible_peak = visible_peak.max(frame.instances.len());
            vk.set_particles(&frame)?;
            let b = vk.render_actor_frame(mesh, &candidates, &shadows, &plan, &passes, true)?;
            if clip {
                output(v.name, &format!("{captured:04}"), &b)?;
                captured += 1;
                last = b;
                continue;
            }
            // Same frame and same exact particle ordering must repeat.
            let repeat =
                vk.render_actor_frame(mesh, &candidates, &shadows, &plan, &passes, true)?;
            if repeat != b {
                return Err(format!("{} particle repeat changed at {tick}", v.name));
            }
            let mut empty = fx.frame(&plan);
            empty.instances.clear();
            vk.set_particles(&empty)?;
            let no = vk.render_actor_frame(mesh, &candidates, &shadows, &plan, &passes, true)?;
            let changed = b
                .chunks_exact(4)
                .zip(no.chunks_exact(4))
                .filter(|(a, b)| a[..3] != b[..3])
                .count();
            pixel_peak = pixel_peak.max(changed);
            if frame.instances.is_empty() && changed != 0 {
                return Err("empty particle draw changes scene".into());
            }
            output(v.name, &format!("{captured:02}-effects"), &b)?;
            output(v.name, &format!("{captured:02}-without"), &no)?;
            println!("EFFECT {} sample={} tick={tick} speed={:.2} impact={:.3} pos={:.3},{:.3} live={live:?} visible={:?} pixels={changed} upload={}",v.name,captured,s.car.speed()*3.6,s.car.impact,s.car.pos.x,s.car.pos.y,frame.kinds,frame.instances.len()*size_of::<particles::ParticleInstance>());
            captured += 1;
            last = b;
        }
        if clip {
            println!("EFFECT_CLIP {} frames={captured} fps=24 physical_ticks={real_ticks} camera_m={motion:.2}",case.scene.name);
            continue;
        }
        let born = fx.counters.born;
        let expect = match case.drive {
            EffectDrive::Coast | EffectDrive::Covered => None,
            EffectDrive::Dirt => Some(Kind::Dust),
            EffectDrive::Drift => Some(Kind::Smoke),
            EffectDrive::WetDirt => Some(Kind::Spray),
            EffectDrive::Rain | EffectDrive::ParkedRain => Some(Kind::Rain),
            EffectDrive::Snow => Some(Kind::Snow),
        };
        if let Some(kind) = expect {
            if born[kind as usize] == 0 || pixel_peak < 5 {
                return Err(format!(
                    "{} missing visible contact/weather {kind:?}: {born:?} pixels={pixel_peak}",
                    case.scene.name
                ));
            }
        } else if born.iter().sum::<usize>() != 0 || pixel_peak != 0 {
            return Err(format!(
                "{} unwanted particles: {born:?} pixels={pixel_peak}",
                case.scene.name
            ));
        }
        if matches!(
            case.drive,
            EffectDrive::WetDirt | EffectDrive::Rain | EffectDrive::ParkedRain
        ) && born[Kind::Dust as usize] != 0
        {
            return Err("wet scene emitted dry dust".into());
        }
        if case.drive == EffectDrive::ParkedRain
            && (born[Kind::Mist as usize] != fx.counters.traffic_mist
                || born[Kind::Spray as usize] != fx.counters.traffic_spray)
        {
            return Err("stationary car emitted tire spray".into());
        }
        if captured != 4 {
            return Err("missing motion samples".into());
        }
        println!("EFFECT_SUMMARY {} samples={captured} moving_camera_m={motion:.3} distance_m={:.3} born={born:?} max_live={} visible_peak={visible_peak} max_pixels={pixel_peak} body_hits={} ground_hits={} traffic_mist={} traffic_spray={} dropped={} ticks={real_ticks} sim_us_per_tick={:.2}",case.scene.name,start.distance(game.car.pos),fx.counters.max_live.max(peak),fx.counters.body_hits,fx.counters.ground_hits,fx.counters.traffic_mist,fx.counters.traffic_spray,fx.counters.dropped,sim_time.as_secs_f64()*1e6/(real_ticks.max(1)as f64));
    }
    if last.is_empty() {
        return Err("invalid effects scene".into());
    }
    Ok(last)
}
pub fn render_offscreen_effect_scene(index: usize) -> LabResult<Vec<u8>> {
    render_effect_motion(Some(index), false, |_, _, _| Ok(()))
}
#[cfg(target_os = "linux")]
pub fn compare_effect_scenes(output: &std::path::Path, only: Option<usize>) -> LabResult<usize> {
    std::fs::create_dir_all(output).map_err(err)?;
    render_effect_motion(only, false, |n, k, pixels| {
        write_ppm(&output.join(format!("{n}-{k}.ppm")), pixels)
    })?;
    Ok(if only.is_some() {
        1
    } else {
        effect_scenes().len()
    })
}
#[cfg(target_os = "linux")]
pub fn capture_effect_clips(output: &std::path::Path, only: Option<usize>) -> LabResult<()> {
    std::fs::create_dir_all(output).map_err(err)?;
    render_effect_motion(only, true, |n, k, pixels| {
        write_ppm(&output.join(format!("{n}-{k}.ppm")), pixels)
    })?;
    Ok(())
}
#[cfg(all(target_os = "android", feature = "android-vulkan-material-lab"))]
#[no_mangle]
pub extern "C" fn veyra_effect_lab_probe(scene_index: u32) -> i32 {
    match std::panic::catch_unwind(|| render_offscreen_effect_scene(scene_index as usize)) {
        Ok(Ok(p)) if p.len() == (WIDTH * HEIGHT * 4) as usize => 0,
        _ => -1,
    }
}

fn render_final_batch(
    only: Option<usize>,
    mut output: impl FnMut(&str, &str, &[u8]) -> LabResult<()>,
) -> LabResult<Vec<u8>> {
    use particles::System;
    let ctx = Context::new()?;
    let mut game = crate::Game::new();
    let mut map = game.first_map.take().ok_or("missing map")?;
    let _ = vegetation::shape_canopies(&mut map);
    let prepared = indexed::prepare(map, false);
    let surfaces = SurfaceGeometry::new();
    let geometry = ActorGeometry::new();
    let parked = crate::meridian::engine2_parked();
    let mut vk = gpu::MaterialRenderer::with_final(&ctx)?;
    vk.enable_surfaces(&game.world, &surfaces)?;
    vk.enable_actors(&geometry)?;
    vk.enable_grass()?;
    vk.enable_particles()?;
    vk.enable_decals()?;
    let grass = GrassScene::new(&prepared.meadow);
    let common = vk.mesh(&prepared.geometry)?;
    #[cfg(target_os = "linux")]
    let mut reference = if only.is_none() || std::env::var_os("VEYRA_FINAL_REFERENCE").is_some() {
        Some(gles::FinalReference::new()?)
    } else {
        None
    };
    let mut last = vec![];
    for (index, case) in effect_scenes().into_iter().enumerate() {
        if only.is_some_and(|i| i != index) {
            continue;
        }
        setup_effect_drive(&mut game, case);
        game.quality = if index == 4 || index == 6 {
            0
        } else if index == 2 {
            1
        } else {
            2
        };
        // Exact Android layout normalization, source HUD and touch targets.
        game.unit = (HEIGHT as f32 / 720.).min(WIDTH as f32 / 1040.);
        game.layout = glam::vec2(WIDTH as f32, HEIGHT as f32) / game.unit;
        game.stats = false;
        let mut fx = System::default();
        for tick in 0..=case.samples[3] {
            effect_controls(&mut game, case.drive, tick);
            let before = game.clock;
            game.advance(crate::physics::DT);
            if game.clock > before {
                fx.tick(&game.world, &game.car, game.climate);
            }
        }
        let (v, s) = snapshot(
            &game,
            case.scene.name,
            case.scene.family,
            case.scene.weather,
            &parked,
        );
        let city;
        let (g, candidates, distances) = if v.family == Family::City {
            city = crate::meridian::engine2_opaque_geometry_botanical(v.eye, true);
            (&city.0, city.1, city.2)
        } else {
            (
                &prepared.geometry,
                world_candidates(&prepared, v, false),
                vec![],
            )
        };
        let shadows = if v.family == Family::City {
            candidates.clone()
        } else {
            world_candidates(&prepared, v, true)
        };
        let city_gpu;
        let mesh = if v.family == Family::City {
            city_gpu = vk.mesh(g)?;
            &city_gpu
        } else {
            &common
        };
        let plan = FramePlan::for_car(
            &game.world,
            &prepared,
            &surfaces,
            v,
            &candidates,
            &distances,
            Some(&s.car),
        );
        let passes = ActorPasses::new(&plan, &s, &geometry);
        vk.set_grass(&grass.frame(&plan))?;
        vk.set_particles(&fx.frame(&plan))?;
        let decals = DecalFrame::from_game(&game, &plan);
        let mut no_decals = DecalFrame::from_game(&game, &plan);
        no_decals.vertices.clear();
        vk.set_decals(&no_decals)?;
        vk.set_final(&FinalFrame::from_game(
            &game, &plan, WIDTH, HEIGHT, false, false,
        ))?;
        let raw_without =
            vk.render_actor_frame(mesh, &candidates, &shadows, &plan, &passes, true)?;
        output(v.name, "raw-no-decals", &raw_without)?;
        vk.set_decals(&decals)?;
        let raw = vk.render_actor_frame(mesh, &candidates, &shadows, &plan, &passes, true)?;
        output(v.name, "raw", &raw)?;
        let decal_changed = raw
            .chunks_exact(4)
            .zip(raw_without.chunks_exact(4))
            .filter(|(a, b)| a[..3] != b[..3])
            .count();
        #[cfg(target_os = "linux")]
        let depth = if reference.is_some() {
            vk.read_final_depth()?
        } else {
            vec![]
        };
        #[cfg(target_os = "linux")]
        if !depth.is_empty() {
            println!(
                "FINAL_DEPTH {} min={} max={} far={}",
                v.name,
                depth.iter().copied().fold(1., f32::min),
                depth.iter().copied().fold(0., f32::max),
                depth.iter().filter(|&&x| x > 0.99999).count()
            );
        }
        let mut post = FinalFrame::from_game(&game, &plan, WIDTH, HEIGHT, true, false);
        vk.set_final(&post)?;
        let graded = vk.render_actor_frame(mesh, &candidates, &shadows, &plan, &passes, true)?;
        output(v.name, "post", &graded)?;
        #[cfg(target_os = "linux")]
        if let Some(gl) = reference.as_mut() {
            let a = gl.compose(&raw, &depth, &post)?;
            output(v.name, "post-reference", &a)?;
            final_compare(v.name, "post", &a, &graded)?;
        }
        let ui = FinalFrame::from_game(&game, &plan, WIDTH, HEIGHT, true, true);
        vk.set_final(&ui)?;
        let final_pixels =
            vk.render_actor_frame(mesh, &candidates, &shadows, &plan, &passes, true)?;
        let repeated = vk.render_actor_frame(mesh, &candidates, &shadows, &plan, &passes, true)?;
        if final_pixels != repeated {
            return Err(format!("{} non-deterministic final frame", v.name));
        }
        output(v.name, "gameplay", &final_pixels)?;
        let hud_changed = final_pixels
            .chunks_exact(4)
            .zip(graded.chunks_exact(4))
            .filter(|(a, b)| a[..3] != b[..3])
            .count();
        let post_changed = graded
            .chunks_exact(4)
            .zip(raw.chunks_exact(4))
            .filter(|(a, b)| a[..3] != b[..3])
            .count();
        println!("FINAL {} quality={} ao={} hud_vertices={} hud_changed={} post_changed={} decal_vertices={} decal_changed={}",v.name,game.quality,ui.use_ao,ui.vertices.len(),hud_changed,post_changed,decals.vertices.len(),decal_changed);
        if hud_changed < 1000 || post_changed < 1000 || ui.vertices.is_empty() {
            return Err("missing final effects or HUD".into());
        }
        #[cfg(target_os = "linux")]
        if let Some(gl) = reference.as_mut() {
            let a = gl.compose(&raw, &depth, &ui)?;
            final_compare(v.name, "gameplay", &a, &final_pixels)?;
            output(v.name, "gameplay-reference", &a)?;
        }
        // All original player-facing screens that share the HUD draws, with
        // no new layout or interaction implementation.
        let pages: &[&str] = match index {
            0 => &["pause", "controls", "map", "arrows"],
            8 => &["garage"],
            _ => &[],
        };
        for &page in pages {
            game.paused =
                page == "pause" || page == "controls" || page == "map" || page == "garage";
            game.map_open = page == "map";
            game.controls_open = page == "controls";
            game.garage_menu = page == "garage";
            game.wheel_controls = page != "arrows";
            post = FinalFrame::from_game(&game, &plan, WIDTH, HEIGHT, true, true);
            vk.set_final(&post)?;
            let pixels =
                vk.render_actor_frame(mesh, &candidates, &shadows, &plan, &passes, true)?;
            output(v.name, page, &pixels)?;
            #[cfg(target_os = "linux")]
            if let Some(gl) = reference.as_mut() {
                let a = gl.compose(&raw, &depth, &post)?;
                final_compare(v.name, page, &a, &pixels)?;
                output(v.name, &format!("{page}-reference"), &a)?;
            }
            println!("FINAL_UI {page} vertices={}", post.vertices.len());
        }
        game.paused = false;
        game.map_open = false;
        game.controls_open = false;
        game.garage_menu = false;
        game.wheel_controls = true;
        last = final_pixels;
    }
    if last.is_empty() {
        return Err("invalid final scene".into());
    }
    Ok(last)
}
#[cfg(target_os = "linux")]
fn final_compare(scene: &str, pass: &str, a: &[u8], b: &[u8]) -> LabResult<()> {
    let mut sum = 0u64;
    let (mut good8, mut good32) = (0usize, 0usize);
    for (x, y) in a.chunks_exact(4).zip(b.chunks_exact(4)) {
        let d = [
            x[0].abs_diff(y[0]),
            x[1].abs_diff(y[1]),
            x[2].abs_diff(y[2]),
        ];
        sum += d.iter().map(|&v| v as u64).sum::<u64>();
        good8 += usize::from(d.iter().all(|&v| v <= 8));
        good32 += usize::from(d.iter().all(|&v| v <= 32));
    }
    let n = (WIDTH * HEIGHT) as f64;
    let mean = sum as f64 / (n * 3.);
    let p8 = 100. * good8 as f64 / n;
    let p32 = 100. * good32 as f64 / n;
    println!("FINAL_PARITY {scene} {pass} mean={mean:.6} within8={p8:.6} within32={p32:.6}");
    if mean > 1.25 || p8 < 97. || p32 < 99.5 {
        return Err(format!("{scene} {pass} final parity outside tolerance"));
    }
    Ok(())
}
pub fn render_offscreen_final_scene(index: usize) -> LabResult<Vec<u8>> {
    render_final_batch(Some(index), |_, _, _| Ok(()))
}
#[cfg(target_os = "linux")]
pub fn compare_final_scenes(output: &std::path::Path, only: Option<usize>) -> LabResult<usize> {
    std::fs::create_dir_all(output).map_err(err)?;
    render_final_batch(only, |name, kind, pixels| {
        write_ppm(&output.join(format!("{name}-{kind}.ppm")), pixels)
    })?;
    Ok(if only.is_some() {
        1
    } else {
        effect_scenes().len()
    })
}
#[cfg(all(target_os = "android", feature = "android-vulkan-material-lab"))]
#[no_mangle]
pub extern "C" fn veyra_final_lab_probe(scene_index: u32) -> i32 {
    match std::panic::catch_unwind(|| render_offscreen_final_scene(scene_index as usize)) {
        Ok(Ok(p)) if p.len() == (WIDTH * HEIGHT * 4) as usize => 0,
        _ => -1,
    }
}

/// Actual acquired swapchain presentation from the same game state, with the
/// world, reflections, shadows, vehicles, botanical, particles, marks,
/// postprocess and source HUD in one graphics submission. No CPU readback.
fn run_composited_present(
    ctx: &Context,
    requested: vk::Extent2D,
    scenes_to_visit: &[usize],
    frames_per_scene: usize,
) -> LabResult<super::super::wsi::PresentStats> {
    use super::super::wsi::{FrameOutcome, Presenter};
    let mut game = crate::Game::new();
    let mut map = game.first_map.take().ok_or("missing map")?;
    vegetation::shape_canopies(&mut map);
    let prepared = indexed::prepare(map, false);
    let surfaces = SurfaceGeometry::new();
    let geometry = ActorGeometry::new();
    let parked = crate::meridian::engine2_parked();
    let mut vk = gpu::MaterialRenderer::with_final(ctx)?;
    vk.enable_surfaces(&game.world, &surfaces)?;
    vk.enable_actors(&geometry)?;
    vk.enable_grass()?;
    vk.enable_particles()?;
    vk.enable_decals()?;
    let grass = GrassScene::new(&prepared.meadow);
    let common = vk.mesh(&prepared.geometry)?;
    let mut retained_city = Vec::new();
    let mut display = vk.display()?;
    let mut presenter = Presenter::for_renderer(ctx)?;
    let settle = |p: &mut Presenter<'_>| -> LabResult<()> {
        for _ in 0..300 {
            if p.wait_renderer_ready()? {
                return Ok(());
            }
        }
        Err("renderer fence did not complete".into())
    };
    let result = (|| -> LabResult<super::super::wsi::PresentStats> {
        for (i, &index) in scenes_to_visit.iter().enumerate() {
            settle(&mut presenter)?;
            let case = *effect_scenes().get(index).ok_or("invalid live scene")?;
            setup_effect_drive(&mut game, case);
            game.quality = 2;
            game.unit = (HEIGHT as f32 / 720.).min(WIDTH as f32 / 1040.);
            game.layout = glam::vec2(WIDTH as f32, HEIGHT as f32) / game.unit;
            let mut effects = particles::System::default();
            for tick in 0..60 {
                effect_controls(&mut game, case.drive, tick);
                game.advance(crate::physics::DT);
                effects.tick(&game.world, &game.car, game.climate);
            }
            let (v, _) = snapshot(
                &game,
                case.scene.name,
                case.scene.family,
                case.scene.weather,
                &parked,
            );
            let city;
            let (mesh, city_ranges, distances) = if v.family == Family::City {
                city = crate::meridian::engine2_opaque_geometry_botanical(v.eye, true);
                retained_city.push(vk.mesh(&city.0)?);
                (retained_city.last().unwrap(), city.1, city.2)
            } else {
                (&common, vec![], vec![])
            };
            let prior = presenter.stats.presented;
            for frame in 0..frames_per_scene {
                settle(&mut presenter)?;
                for t in 0..4 {
                    let tick = 60 + frame * 4 + t;
                    effect_controls(&mut game, case.drive, tick);
                    game.advance(crate::physics::DT);
                    effects.tick(&game.world, &game.car, game.climate);
                }
                let (v, s) = snapshot(
                    &game,
                    case.scene.name,
                    case.scene.family,
                    case.scene.weather,
                    &parked,
                );
                let candidates = if v.family == Family::City {
                    city_ranges.clone()
                } else {
                    world_candidates(&prepared, v, false)
                };
                let shadows = if v.family == Family::City {
                    candidates.clone()
                } else {
                    world_candidates(&prepared, v, true)
                };
                let plan = FramePlan::for_car(
                    &game.world,
                    &prepared,
                    &surfaces,
                    v,
                    &candidates,
                    &distances,
                    Some(&s.car),
                );
                let actors = ActorPasses::new(&plan, &s, &geometry);
                vk.set_grass(&grass.frame(&plan))?;
                vk.set_particles(&effects.frame(&plan))?;
                vk.set_decals(&DecalFrame::from_game(&game, &plan))?;
                // Source menu appears and disappears in the same live
                // presentation path, preserving all world/render state.
                game.paused = frame == frames_per_scene.saturating_sub(2);
                vk.set_final(&FinalFrame::from_game(
                    &game, &plan, WIDTH, HEIGHT, true, true,
                ))?;
                game.paused = false;
                let mut submitted = false;
                for _ in 0..5 {
                    let outcome = vk.present_actor_frame(
                        mesh,
                        &candidates,
                        &shadows,
                        &plan,
                        &actors,
                        &mut presenter,
                        &mut display,
                        requested,
                    )?;
                    match outcome {
                        FrameOutcome::Presented { .. } => {
                            submitted = true;
                            break;
                        }
                        FrameOutcome::Rebuild | FrameOutcome::Deferred => {
                            settle(&mut presenter)?;
                        }
                    }
                }
                if !submitted {
                    return Err("could not present composed world frame".into());
                }
            }
            settle(&mut presenter)?;
            // Recreation and suspend/resume are actual WSI operations
            // rather than a mock to assert resource lifetime separation.
            if i + 1 < scenes_to_visit.len() {
                presenter.suspend()?;
                presenter.resume();
            }
            println!(
                "FINAL_WSI {} presents={} total={}",
                case.scene.name,
                presenter.stats.presented - prior,
                presenter.stats.presented
            );
        }
        Ok(presenter.stats)
    })();
    drop(presenter); // retire all in-flight GPU work before borrowed assets
    result
}
#[cfg(target_os = "linux")]
pub fn verify_composited_present() -> LabResult<super::super::wsi::PresentStats> {
    let ctx = Context::headless_present()?;
    run_composited_present(
        &ctx,
        vk::Extent2D {
            width: 960,
            height: 540,
        },
        &[0, 3, 5, 7],
        4,
    )
}
#[cfg(all(target_os = "android", feature = "android-vulkan-material-lab"))]
#[no_mangle]
pub unsafe extern "C" fn veyra_composited_wsi_lab_probe(
    window: *mut std::ffi::c_void,
    w: u32,
    h: u32,
) -> i32 {
    match std::panic::catch_unwind(|| {
        let ctx = Context::android_present(window)?;
        run_composited_present(
            &ctx,
            vk::Extent2D {
                width: w,
                height: h,
            },
            &[0, 3, 5, 7],
            4,
        )
    }) {
        Ok(Ok(stats)) if stats.presented == 16 => 0,
        _ => -1,
    }
}
