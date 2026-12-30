// Four contact patches, planar chassis, SI units. Tire forces respond to wheel speed,
// local lateral slip and load. Residual grip is shared by longitudinal/lateral forces.
use crate::{road::*, suspension::Suspension};
use glam::{vec2, Vec2};
#[path = "contact.rs"]
mod contact;
pub const DT: f32 = 1. / 120.;
pub(crate) const MASS: f32 = 1530.;
const IZ: f32 = 2420.;
pub(crate) const FRONT: f32 = 1.48;
pub(crate) const REAR: f32 = 1.24;
pub const RADIUS: f32 = 0.353;
pub const AXLES: [(f32, f32); 4] = [
    (-0.833, FRONT),
    (0.833, FRONT),
    (-0.844, -REAR),
    (0.844, -REAR),
];
const RATIOS: [f32; 7] = [3.11, 2.16, 1.58, 1.23, 1.0, 0.83, 0.68];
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
}
#[derive(Clone)]
pub struct Car {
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
    pub shift_pulse: f32,
    pub brake: f32,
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
    pub fn new(pos: Vec2, yaw: f32) -> Self {
        Self {
            ride: Suspension::default(),
            pos,
            yaw,
            vel: Vec2::ZERO,
            spin: 0.,
            steer: 0.,
            rpm: 930.,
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
            shift_pulse: 0.,
            brake: 0.,
            distance: 0.,
            impact: 0.,
            hit_kind: Material::Post,
            shift: 0.,
            back_timer: 0.,
        }
    }
    pub fn on_surface(world: &World, pos: Vec2, yaw: f32) -> Self {
        let mut c = Self::new(pos, yaw);
        let f = forward(yaw);
        c.ride.initialize(AXLES.map(|(x, y)| {
            let p = pos + right(f) * x + f * y;
            let d = world.road_distance(p);
            world.terrain_at(p, d) + world.micro_surface(p, d)
        }));
        c
    }
    pub fn wheel_steer(&self, i: usize) -> f32 {
        if i >= 2 {
            return 0.;
        }
        let t = self.steer.tan();
        t.atan2(1. - AXLES[i].0 * t / (FRONT + REAR))
    }
    pub fn speed(&self) -> f32 {
        self.vel.length()
    }
    pub fn step(&mut self, world: &World, cmd: Input) {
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
            if gas > 0. { 5.5 } else { 12. },
        );
        self.brake = brake.clamp(0., 1.);
        let grip = if cmd.drift { 0.947 } else { 1.0 };
        let sideslip = v.atan2(u.abs().max(3.));
        let assist = if cmd.drift { 0.65 } else { 0.79 };
        // Increased steering travel at parking speeds, with a progressive
        // reduction as speed rises. Preserve fine control around centre.
        let max_lock = 0.09 + 0.69 / (1. + (speed / 11.8).powi(2));
        let counter = if u > 1. {
            smooth((u - 3.) / 6.) * (sideslip * assist - self.spin * 0.052)
        } else {
            0.
        };
        let stick = cmd.steer.clamp(-1., 1.);
        let steering = stick * (0.76 + 0.24 * stick.abs());
        let desired = (steering * max_lock + counter).clamp(-0.78, 0.78);
        let centering = (self.steer - desired) * self.steer > 0.;
        let rate = ((2.9 - speed * 0.054).max(0.85) + 0.74 * (1. - smooth(speed / 15.)))
            * if centering { 1.15 } else { 1. };
        self.steer = approach(
            self.steer,
            desired,
            rate.min(3.68).min((desired - self.steer).abs() * 20.),
        );
        let avg = (self.wheels[2].omega + self.wheels[3].omega) * 0.5;
        let get_rpm = |g: usize| avg.abs() * RATIOS[g] * 3.66 * 9.5493;
        let previous_gear = self.gear;
        self.shift = (self.shift - DT).max(0.);
        if self.shift <= 0. && !self.reverse {
            if self.gear < 6 && get_rpm(self.gear) > 7550. && u * RATIOS[self.gear] > 62. {
                self.gear += 1;
                self.shift = 0.12;
            } else if self.gear > 0 && get_rpm(self.gear) < 3450. {
                self.gear -= 1;
                self.shift = 0.12;
            }
        }
        self.shift_pulse = if previous_gear != self.gear {
            1.
        } else {
            (self.shift_pulse - DT * 7.).max(0.)
        };
        self.rpm = approach(
            self.rpm,
            get_rpm(self.gear)
                .max(930. + self.throttle * 2100.)
                .min(8320.),
            28000.,
        );
        let nm = 650. - (self.rpm - 4900.).powi(2) * 0.000014;
        let excess = (avg * RADIUS - u).abs();
        let tcs = if cmd.drift {
            (1.2 - (excess - 3.).max(0.) * 0.064).max(0.24)
        } else {
            (1.1 - (excess - 1.).max(0.) * 0.093).max(0.16)
        };
        let limit = if self.shift > 0.07 || self.rpm >= 8200. || (self.reverse && u < -13.) {
            0.
        } else {
            tcs
        };
        let torque = nm
            * RATIOS[self.gear]
            * 3.66
            * 0.91
            * self.throttle
            * limit
            * if self.reverse { -0.52 } else { 1. };
        let torque = if cmd.drift {
            torque
        } else {
            // Ramp the available launch torque in Sport rather than spinning
            // both rear wheels as soon as the driver touches the pedal.
            let cap = 2580. + 4800. * smooth(speed / 9.);
            torque.clamp(-cap, cap)
        };
        // Effective shaft torque after traction control, limiter and shift
        // cut. A lightly loaded engine sounds different at the same rpm.
        let shaft = (torque.abs() / (RATIOS[self.gear] * 3.66 * 0.91 * 650.)).min(1.);
        self.engine_load +=
            (shaft - self.engine_load) * if shaft > self.engine_load { 0.19 } else { 0.32 };
        // Allow the rear wheels to trace different arcs at parking lock.
        let coupling = 7. + 22. * smooth(speed / 10.);
        let diff = ((self.wheels[2].omega - self.wheels[3].omega) * coupling).clamp(-620., 620.);
        let patches = AXLES.map(|(x, y)| {
            let p = self.pos + r * x + f * y;
            let d = world.road_distance(p);
            let micro = world.micro_surface(p, d);
            (
                world.terrain_at(p, d) + micro,
                smooth((d - WIDTH) / 1.7),
                micro,
            )
        });
        let ground = patches.map(|p| p.0);
        self.ride.step(ground, self.accel, speed);
        let mut level = 0.;
        let mut dirt = 0.;
        for (i, patch) in patches.iter().enumerate() {
            let weight = 0.25 * smooth(self.ride.loads[i] / 1600.);
            dirt += patch.1 * weight;
            level += weight * (patch.2.abs() * 92. + 0.085 + 0.32 * patch.1);
        }
        self.roughness += (dirt - self.roughness) * 0.13;
        self.road_noise += (level.min(1.) * smooth(speed / 8.) - self.road_noise) * 0.23;
        let mut forces = vec2(-v.abs() * v * 0.8, -u.abs() * u * 0.405);
        let mut moment = 0.;
        let mut skid: f32 = 0.;
        let angles = [self.wheel_steer(0), self.wheel_steer(1), 0., 0.];
        for (i, w) in self.wheels.iter_mut().enumerate() {
            let (x, y) = AXLES[i];
            let front = i < 2;
            let dirt = patches[i].1;
            let load = self.ride.loads[i];
            let rain = if world.wet {
                0.82 - 0.08 * smooth(speed / 42.)
            } else {
                1.
            };
            let mu = (1.19 - 0.54 * dirt)
                * (1. - 0.07 * (load / 3750. - 1.))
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
            let wheel_slip = (w.omega * RADIUS - longitudinal) / longitudinal.abs().max(3.2);
            let drive = if front {
                0.
            } else {
                torque * 0.5 + if i == 2 { -diff } else { diff }
            };
            let hand = cmd.hand && !front;
            let braking = self.brake * if front { 2690. } else { 1530. };
            let drag = load * (0.014 + 0.114 * dirt) * longitudinal.clamp(-1., 1.);
            // A time-step dependent stiffness bound avoids stationary wheel chatter.
            let inertia = if front { 1.58 } else { 2.55 };
            let stiffness = (cap * 11.0 / longitudinal.abs().max(3.2))
                .min(inertia / (RADIUS * RADIUS * DT) * 0.9);
            let mut fx = stiffness * (w.omega * RADIUS - longitudinal);
            if hand {
                fx = -longitudinal.clamp(-1., 1.) * cap;
            }
            let fy = -cap * (1.46 * (9.8 * slip_angle).atan()).sin();
            // Force ellipse. Saturation trades steering authority for drive force.
            let limit = (cap / vec2(fx, fy).length().max(1.)).min(1.);
            fx *= limit;
            let fy = fy * limit;
            let free = w.omega + DT * (drive - fx * RADIUS) / inertia;
            // Limit brake torque before the wheel would lock. Estimate target
            // wheel speed from the available friction and discrete tire stiffness.
            let usable_brake = if braking > 0. && longitudinal.abs() > 2. && !hand && cap > 1. {
                let slip_speed = (0.97 * cap / stiffness).max(0.12 * longitudinal.abs());
                let target = (longitudinal.abs() - slip_speed).max(0.) / RADIUS;
                let max_torque = (free * longitudinal.signum() - target) * inertia / DT;
                braking.min(max_torque.max(0.))
            } else {
                braking
            };
            w.omega = if hand {
                0.
            } else {
                approach(free, 0., usable_brake / inertia).clamp(-120., 310.)
            };
            w.angle = wrap(w.angle + w.omega * DT);
            w.slip = wheel_slip;
            w.load = load;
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
        let plane = Suspension::plane(ground);
        let resultant = self.ride.loads.iter().sum::<f32>();
        forces -= resultant * vec2(plane.z, plane.y).clamp_length_max(0.42);
        if speed < 0.65 && gas < 0.02 && resultant > 100. {
            forces -= self.vel_to_local() * MASS * 11.;
        }
        self.accel = self
            .accel
            .lerp((forces / MASS).clamp_length_max(17.), 0.102);
        let esc = if cmd.hand {
            0.52
        } else if cmd.drift {
            0.97 + smooth((sideslip.abs() - 0.26) / 0.35) * 2.0
        } else {
            1.9
        };
        let damper = (0.36 + smooth(speed / 5.) * esc) * self.spin
            - if u > 2. && !cmd.hand {
                smooth((sideslip.abs() - 0.27) / 0.40) * sideslip.signum() * 3.2
            } else {
                0.
            };
        self.spin = (self.spin + (moment / IZ - damper) * DT).clamp(-3.9, 3.9);
        self.vel += (r * forces.x + f * forces.y) * (DT / MASS);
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
            let k = self.steer.tan() / (FRONT + REAR);
            let side = k * REAR;
            let weight = IZ / MASS;
            let rolling = (self.vel.dot(f + r * side) + self.spin * weight * k)
                / (1. + side * side + weight * k * k);
            let grip = self.ride.loads.iter().copied().fold(f32::MAX, f32::min);
            let blend = (1. - smooth((speed - 2.5) / 4.5)) * smooth(grip / 1700.) * 0.36;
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
