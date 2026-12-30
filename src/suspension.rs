// A small-angle sprung rigid body. The state holds height above sea level,
// forward rise per metre and rightward rise per metre. Springs carry static
// preload at design ride height. Each strut can only push against the road.
use crate::{physics::{AXLES,DT,FRONT,MASS,REAR},vehicle::VehicleId};
use glam::{vec3, Vec2, Vec3};

#[derive(Clone, Default)]
pub struct Suspension {
    pub height: f32,
    pub pitch: f32,
    pub roll: f32,
    pub travel: [f32; 4],
    pub loads: [f32; 4],
    pub ground: [f32; 4],
    pub velocity: Vec3,
    ready: bool,
    mass: f32,
    vehicle:VehicleId,
}
const GRAVITY: f32 = 9.81;
const WHEELBASE: f32 = FRONT + REAR;
const INERTIA: Vec3 = Vec3::new(MASS, 2540., 700.);
impl Suspension {
    pub(crate) fn set_vehicle(&mut self,id:VehicleId){self.vehicle=id;self.mass=id.spec().mass;}
    pub(crate) fn set_mass(&mut self, mass: f32) {
        self.mass = mass;
    }
    pub fn plane(h: [f32; 4]) -> Vec3 {
        let f = (h[0] + h[1]) * 0.5;
        let b = (h[2] + h[3]) * 0.5;
        vec3(
            (f * REAR + b * FRONT) / WHEELBASE,
            (f - b) / WHEELBASE,
            ((h[1] - h[0]) / AXLES[1].0 + (h[3] - h[2]) / AXLES[3].0) * 0.25,
        )
    }
    pub fn plane_for(&self,h:[f32;4])->Vec3{
        if self.vehicle==VehicleId::BlackPanther{return Self::plane(h);}
        let spec=self.vehicle.spec();let f=(h[0]+h[1])*0.5;let b=(h[2]+h[3])*0.5;
        vec3((f*spec.rear+b*spec.front)/spec.wheelbase(),(f-b)/spec.wheelbase(),
            ((h[1]-h[0])/spec.axles[1].0+(h[3]-h[2])/spec.axles[3].0)*0.25)
    }
    pub fn initialize(&mut self, h: [f32; 4]) {
        let state=self.plane_for(h);
        self.height = state.x;
        self.pitch = state.y.clamp(-0.48, 0.48);
        self.roll = state.z.clamp(-0.48, 0.48);
        self.ground = h;
        self.velocity = Vec3::ZERO;
        self.ready = true;
    }
    pub fn wheel_bottom(&self, i: usize) -> f32 {
        let spec=self.vehicle.spec();let (x,y)=spec.axles[i];
        let neutral = self.height + self.pitch * y + self.roll * x;
        self.ground[i].clamp(neutral-spec.droop,neutral+spec.bump+0.035)
    }
    pub fn step(&mut self, surface: [f32; 4], acceleration: Vec2, speed: f32) {
        if !self.ready {
            self.initialize(surface);
        }
        let spec=self.vehicle.spec();let legacy=self.vehicle==VehicleId::BlackPanther;
        let mass=if self.mass>0.{self.mass}else{spec.mass};
        let inertia=if legacy{INERTIA*(mass/MASS)}else{vec3(mass,spec.pitch_inertia,spec.roll_inertia)};
        let stop=spec.bump+0.035;
        // Estimated road-car downforce for the modified kit. No fictional
        // CFD measurement; vertical load rises continuously with speed.
        let mut force = vec3(
            -mass*GRAVITY-speed*speed*spec.downforce,
            acceleration.y*mass*spec.cg_height,
            acceleration.x*mass*spec.cg_height,
        );
        let mut rates = [0.; 4];
        for (i, &(x, y)) in spec.axles.iter().enumerate() {
            self.travel[i] = (surface[i] - (self.height + self.pitch * y + self.roll * x))
                .clamp(-spec.droop-0.001,stop);
            let road_velocity = ((surface[i] - self.ground[i]) / DT).clamp(-7., 7.);
            rates[i] = road_velocity - self.velocity.dot(vec3(1., y, x));
        }
        for (i, &(x, y)) in spec.axles.iter().enumerate() {
            let front = i < 2;
            let preload=mass*GRAVITY*(if front{spec.rear}else{spec.front})/(2.*spec.wheelbase());
            let k=spec.spring[if front{0}else{1}];
            let c=if rates[i]<0.{spec.rebound}else{spec.compression};
            let travel = self.travel[i];
            let compression = (travel-spec.bump).max(0.);
            let spring = preload + k * travel + compression*spec.bump_stop;
            let bar = (travel - self.travel[i ^ 1]) * spec.antiroll[if front{0}else{1}];
            let load = if travel < -spec.droop {
                0.
            } else {
                (spring + bar + rates[i] * c).clamp(0., 26500.)
            };
            self.loads[i] = load;
            force += vec3(1., y, x) * load;
        }
        let grade_rate = (self.plane_for(surface).x-self.plane_for(self.ground).x) / DT;
        self.ground = surface;
        self.velocity += force / inertia * DT;
        self.velocity = self
            .velocity
            .clamp(vec3(-22., -2.8, -2.8), vec3(22., 2.8, 2.8));
        // The road may rise faster than the springs can track. Recover
        // geometry below with a non-elastic stop, never a launch impulse.
        if self.loads.iter().any(|&load| load > 0.) {
            let follow = grade_rate.clamp(0., 3.3);
            self.velocity.x = self.velocity.x.min(follow + 1.05);
        }
        self.height += self.velocity.x * DT;
        self.pitch = (self.pitch + self.velocity.y * DT).clamp(-0.54, 0.54);
        self.roll = (self.roll + self.velocity.z * DT).clamp(-0.54, 0.54);
        // Project the rigid chassis out of travel beyond the compression
        // stops. Correct pose separately from momentum. Landings dissipate
        // downward velocity without reflecting it back into heave.
        let plane=self.plane_for(surface);
        let excess = plane.x - self.height - stop;
        if excess > 0. {
            self.height += excess;
            self.velocity.x = self.velocity.x.max(grade_rate.clamp(-12., 0.));
        }
        for _ in 0..2 {
            for (i, &(x, y)) in spec.axles.iter().enumerate() {
                let pen = surface[i] - self.height - self.pitch * y - self.roll*x-stop;
                if pen <= 0. {
                    continue;
                }
                let inv = vec3(1., y, x) / inertia;
                let delta = inv * (pen / vec3(1., y, x).dot(inv));
                self.height += delta.x;
                self.pitch = (self.pitch + delta.y).clamp(-0.54, 0.54);
                self.roll = (self.roll + delta.z).clamp(-0.54, 0.54);
            }
        }
    }
}
