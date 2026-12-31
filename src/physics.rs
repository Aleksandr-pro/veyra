// Four contact patches, planar chassis, SI units. Tire forces respond to wheel speed,
// local lateral slip and load. Residual grip is shared by longitudinal/lateral forces.
use crate::{road::*, suspension::Suspension, terrain::Surface};
use glam::{vec2, Vec2};
#[path = "contact.rs"]
mod contact;
#[path = "handling.rs"]
mod handling;
pub const DT: f32 = 1. / 120.;
// Estimated running masses, not the author's measured concept. The 2.72 m
// imported mesh wheelbase is retained; the CG is moved 0.10 m rearward to
// reproduce the LP610-4's 42:58 static axle load.
pub const BLACK_PANTHER_MASS: f32 = 1660.;
pub(crate) const MASS: f32 = BLACK_PANTHER_MASS;
const STOCK_MASS: f32 = 1628.; // 1553 kg instrumented curb reference + ~75 kg driver
const IZ: f32 = 2710.;
pub(crate) const FRONT: f32 = 1.58;
pub(crate) const REAR: f32 = 1.14;
pub(crate) const BODY_CG_SHIFT: f32 = 0.10;
pub const RADIUS: f32 = 0.353; // visual imported tire radius
pub const AXLES: [(f32, f32); 4] = [
    (-0.833, FRONT),
    (0.833, FRONT),
    (-0.844, -REAR),
    (0.844, -REAR),
];
// Effective rolling radii approximate the stock 245/30R20 and 305/30R20 tyres.
// The model's mesh radius remains independent so its wheels touch the ground.
pub fn wheel_radius(i: usize) -> f32 {
    if i < 2 {
        0.3275
    } else {
        0.3455
    }
}
// Combined ratios of the two LDF output shafts; effective published secondary
// gearing consistent with the 3.94 EPA axle ratio. Not a measured SDC gearbox.
/// The garage owns independent vehicles; all settings of the original
/// Panther remain the exact defaults. X6 is a F96-inspired simulation,
/// based on BMW's 10/2019 Competition specification, not a factory scan.
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub enum Vehicle {
    #[default] Panther,
    X6,
}
impl Vehicle {
    pub fn is_x6(self)->bool{self==Self::X6}
    pub fn label(self)->&'static str{if self.is_x6(){"X6 M COMPETITION / AWD / 625 CV"}else{"BLACK PANTHER / AWD / 1001 CV"}}
    pub fn axles(self)->[(f32,f32);4]{
        if self.is_x6(){[(-0.8495,1.44),(0.8495,1.44),(-0.844,-1.532),(0.844,-1.532)]}else{AXLES}
    }
    pub fn front(self)->f32{if self.is_x6(){1.44}else{FRONT}}
    pub fn rear(self)->f32{if self.is_x6(){1.532}else{REAR}}
    pub fn wheelbase(self)->f32{self.front()+self.rear()}
    pub fn rolling_radius(self,i:usize)->f32{if self.is_x6(){if i<2{0.365}else{0.369}}else{wheel_radius(i)}}
    pub fn visual_radius(self,i:usize)->f32{if self.is_x6(){if i<2{0.370}else{0.374}}else{RADIUS}}
    pub fn body_offset(self)->f32{if self.is_x6(){0.}else{BODY_CG_SHIFT}}
    pub fn mass(self)->f32{if self.is_x6(){2370.}else{MASS}}
    pub fn redline(self)->f32{if self.is_x6(){7200.}else{REDLINE}}
    pub fn steer_lock(self)->f32{if self.is_x6(){0.49}else{STEERING_LOCK}}
    pub fn dry_mu(self)->f32{if self.is_x6(){1.12}else{1.22}}
    pub fn roof(self)->f32{if self.is_x6(){1.693}else{1.15}}
}
const SUV_RATIOS:[f32;8]=[5.0*3.154,3.2*3.154,2.143*3.154,1.72*3.154,1.313*3.154,3.154,0.823*3.154,0.640*3.154];
/// Rated 750 Nm plateau and 460 kW peak; smooth estimated ends.
pub fn x6_torque_nm(rpm:f32)->f32{
    const R:[f32;8]=[800.,1500.,1800.,5800.,6000.,6500.,7000.,7200.];
    const T:[f32;8]=[340.,640.,750.,750.,732.,660.,560.,480.];
    let i=R.partition_point(|&x|x<rpm).clamp(1,R.len()-1);
    T[i-1]+(T[i]-T[i-1])*((rpm-R[i-1])/(R[i]-R[i-1])).clamp(0.,1.)
}
const RATIOS: [f32; 7] = [15.3057, 10.2046, 7.7224, 6.0636, 4.7922, 3.8612, 3.3096];
const TUNED_SEVENTH: f32 = 2.95; // assumed longer top gear in twin-turbo build
const REV_RATIO: f32 = 11.9;
const EFFICIENCY: f32 = 0.84;
const REDLINE: f32 = 8500.;
pub const STEERING_LOCK: f32 = 0.59;
const RPMS: [f32; 10] = [
    1000., 1500., 2500., 3500., 4500., 5500., 6500., 7500., 8250., 8500.,
];
const NA_TORQUE: [f32; 10] = [300., 390., 445., 490., 520., 545., 560., 545., 520., 480.];
const BOOSTED_TORQUE: [f32; 10] = [300., 390., 500., 650., 870., 980., 1000., 925., 852.2, 800.];
fn torque_curve(rpm: f32, table: &[f32; 10]) -> f32 {
    let j = RPMS.partition_point(|&x| x < rpm).clamp(1, RPMS.len() - 1);
    let f = ((rpm - RPMS[j - 1]) / (RPMS[j] - RPMS[j - 1])).clamp(0., 1.);
    table[j - 1] + (table[j] - table[j - 1]) * f
}
/// Estimated full-boost crankshaft output; reference mode uses LP610-4 data.
pub fn engine_torque_nm(rpm: f32, boost: f32) -> f32 {
    let na = torque_curve(rpm, &NA_TORQUE);
    na + (torque_curve(rpm, &BOOSTED_TORQUE) - na) * boost.clamp(0., 1.)
}
#[derive(Default, Clone, Copy, Debug)]
pub struct Input {
    pub steer: f32,
    pub gas: f32,
    pub brake: f32,
    pub hand: bool,
    pub drift: bool,
}
#[derive(Clone, Copy, Default)]
pub struct Wheel {
    pub omega: f32,
    pub angle: f32,
    pub slip: f32,
    pub load: f32,
    pub rubber: f32,
    pub surface:Surface,
    pub coating:f32,
    pub sinkage:f32,
}
#[derive(Clone)]
pub struct Car {
    pub model:Vehicle,
    pub(crate) garage_fleet:bool,
    pub ride: Suspension,
    pub pos: Vec2,
    pub vel: Vec2,
    pub yaw: f32,
    pub spin: f32,
    pub steer: f32,
    pub rpm: f32,
    pub gear: usize,
    pub reverse: bool,
    pub wheels: [Wheel; 4],
    pub accel: Vec2,
    pub slide: f32,
    pub skid: f32,
    pub throttle: f32,
    pub engine_load: f32,
    pub road_noise: f32,
    pub roughness: f32,
    pub soil_mix:f32,
    pub stone_mix:f32,
    pub mud_mix:f32,
    pub water_mix:f32,
    pub snow_mix:f32, pub ice_mix:f32,
    pub grime:[f32;4],pub snow_coating:[f32;4],
    pub shift_pulse: f32,
    pub brake: f32,
    /// Normalized extra boost (not a claim of measured pressure).
    pub boost: f32,
    /// Requested centre-clutch front torque share, 0..0.5.
    pub front_share: f32,
    pub(crate) mass: f32,
    stock_reference: bool,
    steering_assist: bool,
    pub distance: f32,
    pub impact: f32,
    pub hit_kind: Material,
    shift: f32,
    back_timer: f32,
}
fn approach(x: f32, y: f32, rate: f32) -> f32 {
    x + (y - x).clamp(-rate * DT, rate * DT)
}
impl Car {
    pub fn new(pos: Vec2, yaw: f32) -> Self {Self::new_model(pos,yaw,Vehicle::Panther)}
    pub fn new_model(pos:Vec2,yaw:f32,model:Vehicle)->Self{
        Self {
            model,garage_fleet:false,
            ride: Suspension::for_vehicle(model),
            pos,
            yaw,
            vel: Vec2::ZERO,
            spin: 0.,
            steer: 0.,
            rpm: if model.is_x6(){780.}else{930.},
            gear: 0,
            reverse: false,
            wheels: [Wheel::default(); 4],
            accel: Vec2::ZERO,
            slide: 0.,
            skid: 0.,
            throttle: 0.,
            engine_load: 0.,
            road_noise: 0.,
            roughness: 0.,
            soil_mix:0.,stone_mix:0.,mud_mix:0.,water_mix:0.,snow_mix:0.,ice_mix:0.,grime:[0.;4],snow_coating:[0.;4],
            shift_pulse: 0.,
            brake: 0.,
            boost: 0.,
            front_share: if model.is_x6(){0.39}else{0.30},
            mass: model.mass(),
            stock_reference: false,
            steering_assist: true,
            distance: 0.,
            impact: 0.,
            hit_kind: Material::Post,
            shift: 0.,
            back_timer: 0.,
        }
    }
    pub fn on_surface(world: &World, pos: Vec2, yaw: f32) -> Self {
        Self::on_surface_model(world,pos,yaw,Vehicle::Panther)
    }
    pub fn on_surface_model(world:&World,pos:Vec2,yaw:f32,model:Vehicle)->Self{
        let mut c=Self::new_model(pos,yaw,model);
        let f=forward(yaw);let axles=model.axles();
        let surface_heights=std::array::from_fn(|i|{
            let(x,y)=axles[i];let p=pos+right(f)*x+f*y;let d=world.road_distance(p);
            let surface=world.surface_at(p,d);let sink=surface.sinkage(if model.is_x6(){model.mass()*9.81/4.}else{3750.});
            c.wheels[i].surface=surface;c.wheels[i].sinkage=sink;
            world.terrain_at(p,d)+world.micro_surface(p,d)-sink
        });
        c.ride.initialize(surface_heights);
        c
    }
    /// Bench-only naturally aspirated reference for comparison on the same track.
    #[doc(hidden)]
    pub fn set_stock_reference(&mut self, stock: bool) {
        if self.model.is_x6(){return;}
        self.stock_reference = stock;
        self.mass = if stock { STOCK_MASS } else { MASS };
        self.ride.set_mass(self.mass);
        self.boost = 0.;
    }
    /// Normal adds driver-input steering/yaw stabilization. Simulation keeps
    /// speed-bounded direct steering and all factory tire/ABS/TCS dynamics.
    pub fn set_steering_assist(&mut self, enabled: bool) {
        self.steering_assist = enabled;
    }
    pub(super) fn yaw_inertia(&self) -> f32 {
        if self.model.is_x6(){4450.*self.mass/2370.}else{IZ * self.mass / MASS}
    }
    pub fn wheel_steer(&self, i: usize) -> f32 {
        if i >= 2 {
            return 0.;
        }
        let t = self.steer.tan();
        t.atan2(1. - self.model.axles()[i].0 * t / self.model.wheelbase())
    }
    pub fn speed(&self) -> f32 {
        self.vel.length()
    }
    /// Rear contact-line angle excludes the natural lateral motion of the
    /// center of mass when rolling around the rear axle at parking speed.
    pub fn rear_slip_angle(&self) -> f32 {
        let f = forward(self.yaw);
        (self.vel.dot(right(f)) - self.spin * self.model.rear()).atan2(self.vel.dot(f).abs().max(3.))
    }
    pub fn step(&mut self, world: &World, cmd: Input) {
        let model=self.model;let suv=model.is_x6();let axles=model.axles();
        let radius_at=|i|model.rolling_radius(i);
        let redline=model.redline();
        let rear=model.rear();
        let f = forward(self.yaw);
        let r = right(f);
        let u = self.vel.dot(f);
        let v = self.vel.dot(r);
        let speed = self.speed();
        if cmd.gas > 0.1 && u > -0.6 {
            self.reverse = false;
            self.back_timer = 0.;
        }
        if cmd.brake > 0.1 && cmd.gas < 0.1 && speed < 0.65 {
            self.back_timer += DT;
            if self.back_timer > 0.34 {
                self.reverse = true;
                self.gear = 0;
            }
        } else {
            self.back_timer = 0.;
        }
        let (gas, brake) = if self.reverse {
            (cmd.brake, cmd.gas)
        } else {
            (cmd.gas, cmd.brake)
        };
        self.throttle = approach(
            self.throttle,
            gas.clamp(0., 1.),
            if gas > 0. { 5.8 } else { 12. },
        );
        self.brake = brake.clamp(0., 1.);
        let grip = if cmd.drift { 0.94 } else { 1.0 };
        let sideslip = v.atan2(u.abs().max(3.));
        let steering = handling::Steering::plan(
            self,
            &cmd,
            u,
            speed,
            sideslip,
            world.wetness(self.pos)>0.2 && !crate::garage::inside(self.pos),
            self.steering_assist,
        );
        self.steer = approach(
            self.steer,
            steering.angle,
            steering
                .slew
                .min((steering.angle - self.steer).abs() * steering.response),
        );
        // The centre clutch joins two different tire radii. Use average
        // peripheral speed, referred to the rear final drive; wheelspin cannot
        // make the automatic shift while the car is nearly stationary.
        let wheel_mps: [f32; 4] = core::array::from_fn(|i| self.wheels[i].omega * radius_at(i));
        let front_mps = (wheel_mps[0] + wheel_mps[1]) * 0.5;
        let rear_mps = (wheel_mps[2] + wheel_mps[3]) * 0.5;
        let shaft_speed = ((front_mps * self.front_share + rear_mps * (1. - self.front_share))
            .abs())
        .min(u.abs() * 1.14 + 1.5);
        let stock = self.stock_reference;
        let gear_ratio = |g: usize| {
            if suv {SUV_RATIOS[g.min(7)]} else if g == 6 && !stock {
                TUNED_SEVENTH
            } else {
                RATIOS[g]
            }
        };
        let get_rpm = |g: usize| shaft_speed / radius_at(2) * gear_ratio(g) * 9.5493;
        let previous_gear = self.gear;
        self.shift = (self.shift - DT).max(0.);
        if self.shift <= 0. && !self.reverse {
            let up = if suv {if self.throttle>0.72{6900.}else{2800.+self.throttle*3400.}} else if self.throttle > 0.72 {
                8250.
            } else {
                5100. + self.throttle * 3000.
            };
            let down = if suv {if self.throttle>0.72{3900.}else{1400.+self.throttle*1300.}}else if self.throttle > 0.72 {
                4600.
            } else {
                2050. + self.throttle * 1900.
            };
            if self.gear < if suv{7}else{6} && get_rpm(self.gear) > up && u.abs() > 6. {
                self.gear += 1;
                self.shift = if suv{0.15}else{0.09};
            } else if self.gear > 0 && get_rpm(self.gear) < down && get_rpm(self.gear - 1) < if suv{6600.}else{7900.} {
                self.gear -= 1;
                self.shift = if suv{0.15}else{0.09};
            }
        }
        self.shift_pulse = if previous_gear != self.gear {
            1.
        } else {
            (self.shift_pulse - DT * 7.).max(0.)
        };
        let ratio = if self.reverse {
            if suv{3.478*3.154}else{REV_RATIO}
        } else {
            gear_ratio(self.gear)
        };
        // Launch clutch allows the engine to reach torque before wheel speed
        // catches up; the clutch progressively locks as the car accelerates.
        let launch_rpm = if suv{780.+self.throttle*if self.reverse{1550.}else{2300.}}else{930. + self.throttle * if self.reverse { 1800. } else { 3100. }};
        let coupled = if self.reverse {
            shaft_speed / radius_at(2) * ratio * 9.5493
        } else {
            get_rpm(self.gear)
        };
        self.rpm = approach(self.rpm, coupled.max(launch_rpm).min(redline), if suv{19500.}else{27500.});
        let filling = if self.stock_reference || self.reverse {
            0.
        } else {
            self.throttle * if suv{smooth((self.rpm-1000.)/800.)}else{smooth((self.rpm - 1800.) / 2600.)}
        };
        let tau = if suv{if filling>self.boost{0.28}else{0.18}}else if filling > self.boost { 0.43 } else { 0.22 };
        self.boost += (filling - self.boost) * (1. - (-DT / tau).exp());
        let nm = if suv{x6_torque_nm(self.rpm)*(0.70+0.30*self.boost)}else{engine_torque_nm(self.rpm, self.boost)};
        let torque_cut = if self.shift > 0.048 {
            0.13
        } else {
            1. - 0.87 * smooth(self.shift / 0.048)
        };
        let limiter = if suv{(1.-smooth((self.rpm-7070.)/125.))*(1.-smooth((u-79.)/1.6))}else{1. - smooth((self.rpm - 8380.) / 115.)};
        let rev_limit = if self.reverse {
            1. - smooth((-u - 10.5) / 2.7)
        } else {
            1.
        };
        let clutch = if self.gear == 0 && !self.reverse {
            if suv{0.84+0.16*smooth(speed/4.)}else{0.70 + 0.30 * smooth(speed / 5.)}
        } else {
            1.
        };
        let mut torque =
            nm * ratio * if suv{0.89}else{EFFICIENCY} * self.throttle * torque_cut * limiter * rev_limit * clutch;
        if self.reverse {
            torque *= -0.56;
        }
        // Overrun engine braking is carried by the driven wheels; negligible
        // at crawling speed to keep parking smooth and reverse intuitive.
        if !self.reverse && u > 6. && self.throttle < 0.08 {
            torque -= (45. + self.rpm * 0.010)
                * ratio
                * EFFICIENCY
                * smooth((u - 6.) / 6.)
                * (1. - self.throttle / 0.08);
        }
        // Electrohydraulic AWD: normally 30:70, moves toward the axle
        // with grip. In DRIFT, retain rear bias and allow larger slip.
        // Sport uses local rolling speeds. Normal geometry must not look
        // like a spinning tire or a locked differential on a tight turn.
        // Drift and handbrake retain the original driveline behavior.
        let sport = !cmd.drift && !cmd.hand && !self.reverse;
        let angles = [self.wheel_steer(0), self.wheel_steer(1), 0., 0.];
        let local_mps: [f32; 4] = std::array::from_fn(|i| {
            let (x, y) = axles[i];
            let (s, c) = angles[i].sin_cos();
            (u - self.spin * x) * c + (v + self.spin * y) * s
        });
        let front_slip = if sport {
            ((wheel_mps[0] - local_mps[0]).abs() + (wheel_mps[1] - local_mps[1]).abs()) * 0.5
        } else { (front_mps - u).abs() };
        let rear_slip = if sport {
            ((wheel_mps[2] - local_mps[2]).abs() + (wheel_mps[3] - local_mps[3]).abs()) * 0.5
        } else { (rear_mps - u).abs() };
        let rear_angle = (v - self.spin * rear).atan2(u.abs().max(3.));
        let turn = if sport {
            smooth((speed - 4.) / 5.) * smooth((cmd.steer.abs().max(self.steer.abs() * 3.) - 0.12) / 0.75)
        } else { 0. };
        let nominal = if suv{if cmd.drift{0.16}else{0.39+0.07*turn*self.throttle}}else if cmd.drift { 0.12 } else { 0.30 + 0.10 * turn * self.throttle };
        let total_load = self.ride.loads.iter().sum::<f32>();
        let load_bias = if total_load > 100. {
            ((self.ride.loads[0] + self.ride.loads[1]) / total_load - if suv{0.515}else{0.42}) * 0.22
        } else {
            0.
        };
        let share_target = (nominal + load_bias + (rear_slip - front_slip) * 0.035).clamp(
            if cmd.drift { 0.08 } else { 0.15 },
            if cmd.drift { 0.34 } else { 0.50 },
        );
        self.front_share += (share_target - self.front_share) * (1. - (-DT * 9.).exp());
        if cmd.hand {
            torque *= 0.12; // disengage torque during the game handbrake maneuver
        }
        // Front axle is near-open. A rear mechanical LSD transfers limited
        // torque between wheels. The coupling dissipates differential speed.
        let coupling = 7. + 22. * smooth(speed / 10.);
        let expected = |a: usize, b: usize| if sport {
            (local_mps[a] / radius_at(a) - local_mps[b] / radius_at(b)) * turn
        } else { 0. };
        let front_diff = ((self.wheels[0].omega - self.wheels[1].omega - expected(0, 1)) * 5.).clamp(-200., 200.);
        let diff = ((self.wheels[2].omega - self.wheels[3].omega - expected(2, 3)) * coupling).clamp(-680., 680.);
        let patches = std::array::from_fn::<_,4,_>(|i| {
            let (x,y)=axles[i];
            let p = self.pos + r * x + f * y;
            let d = world.road_distance(p);
            let micro = world.micro_surface(p, d);
            let surface=world.surface_at(p,d);
            // A soft patch settles over time; no instantaneous load-to-height
            // feedback that could excite the stiff suspension at 120 Hz.
            let sink=self.wheels[i].sinkage+(surface.sinkage(self.ride.loads[i])-self.wheels[i].sinkage)*0.085;
            (world.wheel_height(p,d,self.ride.height)+micro-sink,surface,micro,sink)
        });
        let ground = patches.map(|p| p.0);
        self.ride.step(ground, self.accel, speed);
        let mut level = 0.;
        let mut dirt = 0.;
        let (mut soil,mut stone,mut mud,mut water,mut snow,mut ice)=(0.,0.,0.,0.,0.,0.);
        for (i, patch) in patches.iter().enumerate() {
            let weight = 0.25 * smooth(self.ride.loads[i] / 1600.);
            let surface=patch.1;
            dirt+=surface.roughness*weight;
            soil+=surface.soil*weight;stone+=surface.loose*weight;
            mud+=surface.mud*weight;water+=smooth(surface.water/0.02)*weight;snow+=surface.snow*weight;ice+=surface.ice*weight;
            level += weight * (patch.2.abs() * 92. + 0.085 + 0.32 * surface.roughness+0.22*surface.corrugation);
            let spray=(surface.dust*0.24+surface.mud*0.66+surface.water*8.)*smooth(speed/9.);
            let wash=if world.wetness(self.pos)>0.2 && !crate::garage::inside(self.pos){0.014*(1.-surface.soil)*smooth(speed/20.)}else{0.002};
            self.grime[i]=(self.grime[i]+DT*(spray*(1.-self.grime[i])*0.092-wash*self.grime[i])).clamp(0.,1.);
            let accumulation=surface.snow*smooth(speed/8.)*weight*0.20;
            let melt=0.08*(1.-surface.winter)+0.005;
            self.snow_coating[i]=(self.snow_coating[i]+DT*(accumulation*(1.-self.snow_coating[i])-melt*self.snow_coating[i])).clamp(0.,1.);
        }
        self.roughness += (dirt - self.roughness) * 0.13;
        self.soil_mix+=(soil-self.soil_mix)*0.12;self.stone_mix+=(stone-self.stone_mix)*0.12;
        self.mud_mix+=(mud-self.mud_mix)*0.12;self.water_mix+=(water-self.water_mix)*0.20;self.snow_mix+=(snow-self.snow_mix)*0.18;self.ice_mix+=(ice-self.ice_mix)*0.18;
        self.road_noise += (level.min(1.) * smooth(speed / 8.) - self.road_noise) * 0.23;
        // EPA stock road-load C=0.3653 N/(m/s)^2; the front/rear aero
        // package is an estimate for the widebody, not a measured CFD value.
        let drag_coeff = if suv{0.655}else if self.stock_reference { 0.3653 } else { 0.455 };
        let mut forces = vec2(-v.abs() * v * 0.80, -u.abs() * u * drag_coeff - if suv{4.5}else{3.203} * u);
        let mut delivered = 0f32;
        let mut moment = 0.;
        let mut skid: f32 = 0.;
        for (i, w) in self.wheels.iter_mut().enumerate() {
            let (x, y) = axles[i];
            let front = i < 2;
            let surface=patches[i].1;
            let load = self.ride.loads[i];
            let film=world.wetness(self.pos+r*x+f*y);
            let rain = if film>0. && surface.winter<0.001 && !crate::garage::inside(self.pos+r*x+f*y) {
                if film>=1.{0.82 - 0.08 * smooth(speed / 42.)-surface.rain}else{1.-film*(0.18+0.08*smooth(speed/42.)+surface.rain)}
            } else {
                1.
            };
            let mu = (if suv {model.dry_mu()/1.22*(1.22-surface.mu_loss)}else{(if self.stock_reference { 1.16 } else { 1.22 })-surface.mu_loss})
                * (1. - 0.07 * (load / if suv{model.mass()*9.81/4.}else{3750.} - 1.))
                * if front {
                    1.
                } else if cmd.hand {
                    0.55
                } else {
                    grip
                };
            let cap = rain * load * mu;
            let angle = angles[i];
            let (s, c) = angle.sin_cos();
            let lon = u - self.spin * x;
            let lat = v + self.spin * y;
            let longitudinal = lon * c + lat * s;
            let lateral = lat * c - lon * s;
            let slip_angle = lateral.atan2(longitudinal.abs().max(2.55));
            let radius = radius_at(i);
            let inertia = if suv{if front{3.2}else{3.65}}else if front { 1.58 } else { 2.55 };
            let denom = longitudinal.abs().max(3.2);
            let hand = cmd.hand && !front;
            let braking = self.brake * if suv {if front{3900.}else{2450.}}else if front { 2690. } else { 1530. };
            let drag=load*(surface.rolling+surface.water*0.23*smooth(speed/15.))*longitudinal.clamp(-1.,1.);
            let axle_share = if front {
                self.front_share
            } else {
                1. - self.front_share
            };
            let diff_torque = if front {
                if i == 0 {
                    -front_diff
                } else {
                    front_diff
                }
            } else if i == 2 {
                -diff
            } else {
                diff
            };
            let requested = torque * axle_share * 0.5 + diff_torque;
            // Combined-slip force ellipse. Longitudinal force has a real
            // peak and then falls during excessive slip, rather than an
            // infinite plateau. The wet/dirt/load factors remain per tire.
            let lat_raw = -cap * (1.46 * (surface.lateral * slip_angle).atan()).sin() * (1.-0.42*surface.ice*smooth((slip_angle.abs()-0.065)/0.22));
            let force_at = |slip: f32| {
                let fx = cap * (1.64 * (surface.longitudinal * slip).atan()).sin() * (1.-0.32*surface.ice*smooth((slip.abs()-0.085)/0.32));
                let limit = (cap / vec2(fx, lat_raw).length().max(1.)).min(1.);
                (fx * limit, lat_raw * limit)
            };
            // Predict wheel speed at a target slip before applying torque;
            // torque is limited by the actual road force, not a fake speed cap.
            let direction = if torque.abs() > 1. {
                torque.signum()
            } else {
                longitudinal.signum()
            };
            let allowed = if cmd.drift && !front { 0.50 } else if sport && self.throttle > 0.08 {
                // Reserve lateral capacity before a rear tire spins. Invert
                // the ascending tire-force curve to select a feasible slip
                // rather than scaling chassis velocity or inventing grip.
                let lat_ratio = (lat_raw.abs() / cap.max(1.)).clamp(0., 1.);
                let predicted = turn * (if front { 0.58 } else { 0.82 });
                let lateral_reserve = lat_ratio.max(predicted).min(0.98);
                let fx_fraction = (1. - lateral_reserve * lateral_reserve).sqrt();
                let corner_limit = (fx_fraction.asin() / 1.64).tan() / surface.longitudinal;
                let recovery = if front { 1. } else {
                    1. - 0.72 * smooth((rear_angle.abs() - 0.095) / 0.15)
                };
                let limit = surface.tcs.min(corner_limit) * recovery;
                surface.tcs + (limit - surface.tcs) * turn.max(
                    smooth((speed - 5.) / 5.) * smooth((rear_angle.abs() - 0.095) / 0.15))
            } else { surface.tcs };
            let desired_omega = (longitudinal + direction * denom * allowed) / radius;
            let road_at_target = force_at(direction * allowed).0;
            let drive_limit = ((desired_omega - w.omega) * direction * inertia / DT
                + road_at_target.abs() * radius)
                .max(0.);
            let drive = if self.throttle > 0.08 && requested * direction > 0. {
                direction * requested.abs().min(drive_limit)
            } else {
                requested
            };
            delivered += (drive - diff_torque).abs();
            // ABS predicts slip after the available friction has reacted.
            // Its 11% target is independent of the numerical tire stiffness.
            let free_drive = w.omega + DT * drive / inertia;
            let usable_brake = if braking>0.&&longitudinal.abs()>1.7&&!hand
                &&surface.soil+surface.grass>0.10&&load<650. {
                // Wheel speed is not artificially clamped. Release the ABS
                // hydraulic pressure during lift-off, so the tire can regain
                // contact without a full-lock brake torque while airborne.
                0.
            } else if braking > 0. && longitudinal.abs() > 1.7 && !hand && cap > 1. {
                let sign = longitudinal.signum();
                let goal = (longitudinal.abs() - surface.abs * denom).max(0.) / radius;
                let road = force_at(-sign * surface.abs).0.abs() * radius;
                braking.min(((free_drive * sign - goal) * inertia / DT + road).max(0.))
            } else {
                braking
            };
            let free = approach(free_drive, 0., usable_brake / inertia);
            // Semi-implicit scalar tire solve: force acts back on wheel
            // angular velocity *during* this 120 Hz step. Bisection solves
            // the friction law within a physical bound, avoiding the old
            // stiff explicit tire's large numerical launch/braking slip.
            let reaction = radius * radius * DT / inertia;
            let free_slip = free * radius - longitudinal;
            let (fx, fy) = if hand {
                let lat = lat_raw;
                let lon = -longitudinal.clamp(-1., 1.) * cap;
                let k = (cap / vec2(lon, lat).length().max(1.)).min(1.);
                (lon * k, lat * k)
            } else {
                let sign = free_slip.signum();
                let mut lo = 0.;
                let mut hi = cap.min(free_slip.abs() / reaction);
                // 8 iterations are enough to bound error to <0.4% of grip.
                for _ in 0..8 {
                    let mid = (lo + hi) * 0.5;
                    let residual = (free_slip.abs() - mid * reaction).max(0.) / denom;
                    let target = force_at(sign * residual).0.abs();
                    if mid > target {
                        hi = mid;
                    } else {
                        lo = mid;
                    }
                }
                let fx = sign * (lo + hi) * 0.5;
                let res = (free_slip.abs() - fx.abs() * reaction).max(0.) / denom;
                let fy = force_at(sign * res).1;
                (fx, fy)
            };
            w.omega = if hand {
                0.
            } else {
                (free - DT * fx * radius / inertia).clamp(-130., 335.)
            };
            let wheel_slip = (w.omega * radius - longitudinal) / denom;
            w.angle = wrap(w.angle + w.omega * radius / model.visual_radius(i) * DT);
            w.slip = wheel_slip;
            w.load = load;
            w.surface=surface;
            w.sinkage=patches[i].3;
            w.coating=self.grime[i].max(self.snow_coating[i]*surface.winter);
            w.rubber = ((slip_angle.abs() - 0.092) * 3.1
                + (wheel_slip.abs() - 0.13).max(0.) * 1.25)
                .clamp(0., 1.)
                * smooth(speed / 5.)
                * smooth(load / 1100.);
            skid = skid.max(w.rubber);
            let side = (fx - drag) * s + fy * c;
            let along = (fx - drag) * c - fy * s;
            forces += vec2(side, along);
            moment += side * y - along * x;
        }
        let shaft = if self.throttle > 0.02 {
            (delivered / (ratio * if suv{0.89}else{EFFICIENCY} * nm.max(1.))).min(1.)
        } else {
            0.
        };
        self.engine_load +=
            (shaft - self.engine_load) * if shaft > self.engine_load { 0.19 } else { 0.32 };
        let plane = self.ride.surface_plane(ground);
        let resultant = self.ride.loads.iter().sum::<f32>();
        forces -= resultant * vec2(plane.z, plane.y).clamp_length_max(0.42);
        if speed < 0.65 && gas < 0.02 && resultant > 100. {
            forces -= self.vel_to_local() * self.mass * 11.;
        }
        self.accel = self
            .accel
            .lerp((forces / self.mass).clamp_length_max(17.), 0.102);
        let damper = steering.yaw_drag(self.spin, &cmd, self.impact);
        self.spin = (self.spin + (moment / self.yaw_inertia() - damper) * DT).clamp(-3.9, 3.9);
        self.vel += (r * forces.x + f * forces.y) * (DT / self.mass);
        if speed < 0.15 && gas < 0.02 && resultant > 100. {
            self.vel = Vec2::ZERO;
            self.spin *= 0.7;
            for w in &mut self.wheels {
                w.omega = 0.;
            }
        }
        // At walking speed project toward rolling about the rear axle.
        // The inertia-weighted projection cannot create kinetic energy and
        // fades out with speed, tyre unloading, handbrake or impact.
        if !cmd.hand && speed < 7. && self.impact < 0.05 {
            let k = self.steer.tan() / model.wheelbase();
            let side = k * rear;
            let weight = self.yaw_inertia() / self.mass;
            let rolling = (self.vel.dot(f + r * side) + self.spin * weight * k)
                / (1. + side * side + weight * k * k);
            let grip = self.ride.loads.iter().copied().fold(f32::MAX, f32::min);
            let winter_grip=self.wheels.iter().map(|w|if w.surface.winter>0.{((1.22-w.surface.mu_loss)/1.22).clamp(0.08,1.)}else{1.}).fold(1.,f32::min);
            let blend = (1. - smooth((speed - 2.5) / 4.5)) * smooth(grip / 1700.) * 0.36 * winter_grip;
            self.vel = self.vel.lerp((f + r * side) * rolling, blend);
            self.spin += (k * rolling - self.spin) * blend;
        }
        self.distance += speed * DT;
        self.slide = if u > 2. { sideslip } else { 0. };
        self.skid = skid;
        self.impact = (self.impact - DT * 2.4).max(0.);
        self.bank(world, f);
        self.integrate(world);
    }
    fn vel_to_local(&self) -> Vec2 {
        let f = forward(self.yaw);
        vec2(self.vel.dot(right(f)), self.vel.dot(f))
    }
}
