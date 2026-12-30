//! Deterministic empty-track inputs, shared by the handling tests and example.
//! No trajectory correction or velocity editing after the controlled rolling start.
use glam::Vec2;
use veyra::{
    physics::{wheel_radius, Car, Input, DT},
    road::World,
};

const G: f32 = 9.81;
const KPH: f32 = 3.6;

pub fn rolling(w: &World, speed_kph: f32, assisted: bool) -> Car {
    let mut c = Car::on_surface(w, Vec2::ZERO, 0.);
    c.set_steering_assist(assisted);
    for _ in 0..240 {
        c.step(w, Input::default());
    }
    let speed = speed_kph / KPH;
    c.vel = Vec2::NEG_Y * speed;
    c.gear = if speed > 32. {
        3
    } else if speed > 20. {
        2
    } else if speed > 10. {
        1
    } else {
        0
    };
    c.rpm = if speed > 20. {
        4350.
    } else if speed > 10. {
        3400.
    } else {
        1600.
    };
    for (i, wheel) in c.wheels.iter_mut().enumerate() {
        wheel.omega = speed / wheel_radius(i);
    }
    c
}

#[derive(Default, Debug, Clone, Copy)]
pub struct Response {
    pub peak_slip_deg: f32,
    pub peak_yaw_deg_s: f32,
    pub peak_lat_g: f32,
    pub peak_jerk_g_s: f32,
    pub entry_response_s: Option<f32>,
    pub reversal_s: Option<f32>,
    pub settle_s: Option<f32>,
    pub end_yaw_deg: f32,
    pub max_cross_track: f32,
    pub final_speed_kph: f32,
    pub max_roll_deg: f32,
    pub max_steer_deg: f32,
}
impl Response {
    fn step(&mut self, c: &Car, prev_lat: f32) {
        assert!(
            c.pos.is_finite()
                && c.vel.is_finite()
                && c.accel.is_finite()
                && c.spin.is_finite()
                && c.steer.is_finite()
        );
        assert!(c.impact < 0.001, "unexpected fixture collision");
        self.peak_slip_deg = self.peak_slip_deg.max(c.slide.abs().to_degrees());
        self.peak_yaw_deg_s = self.peak_yaw_deg_s.max(c.spin.abs().to_degrees());
        self.peak_lat_g = self.peak_lat_g.max(c.accel.x.abs() / G);
        self.peak_jerk_g_s = self
            .peak_jerk_g_s
            .max((c.accel.x - prev_lat).abs() / (DT * G));
        self.max_cross_track = self.max_cross_track.max(c.pos.x.abs());
        self.max_roll_deg = self.max_roll_deg.max(c.ride.roll.atan().abs().to_degrees());
        self.max_steer_deg = self.max_steer_deg.max(c.steer.abs().to_degrees());
        self.end_yaw_deg = c.yaw.to_degrees();
        self.final_speed_kph = c.speed() * KPH;
    }
}
fn throttle_to(target: f32, c: &Car, trim: &mut f32) -> f32 {
    let error = target - c.speed();
    *trim = (*trim + error * DT * 0.075).clamp(0., 0.42);
    (*trim + error * 0.26).clamp(0., 0.70)
}

/// Open-loop step/reversal: +0.7 steering for 0.65 s, then -0.7 for 0.80 s,
/// then release. Throttle PI is only used to hold approximately entry speed.
/// This is not an ISO lane-change course (no lane target).
pub fn reversal(wet: bool, speed_kph: f32, assisted: bool) -> Response {
    let w = World::flat_test_track(wet);
    let mut c = rolling(&w, speed_kph, assisted);
    let mut r = Response::default();
    let mut trim = 0.;
    let mut settled = 0usize;
    const START: usize = 60;
    const REV: usize = 138;
    const RELEASE: usize = 234;
    for i in 0..(6 * 120) {
        let steer = if i < START {
            0.
        } else if i < REV {
            0.70
        } else if i < RELEASE {
            -0.70
        } else {
            0.
        };
        let gas = throttle_to(speed_kph / KPH, &c, &mut trim);
        let prev = c.accel.x;
        c.step(
            &w,
            Input {
                steer,
                gas,
                ..Input::default()
            },
        );
        r.step(&c, prev);
        if i >= START && i < REV && r.entry_response_s.is_none() && c.spin > 0.15 {
            r.entry_response_s = Some((i - START + 1) as f32 * DT);
        }
        if i >= REV && i < RELEASE && r.reversal_s.is_none() && c.spin < -0.05 {
            r.reversal_s = Some((i - REV + 1) as f32 * DT);
        }
        if i >= RELEASE {
            if c.spin.abs() < 0.05 && c.slide.abs() < 0.035 {
                settled += 1;
            } else {
                settled = 0;
            }
            if settled == 30 && r.settle_s.is_none() {
                r.settle_s = Some((i - RELEASE + 1 - 30) as f32 * DT);
            }
        }
    }
    r
}

#[derive(Debug, Default)]
pub struct Corner {
    pub response: Response,
    pub mean_lat_g: f32,
    pub mean_speed_kph: f32,
    pub mean_yaw_deg_s: f32,
    pub radius: f32,
}
/// Steady 0.65 steering, speed-hold through actual throttle, 5 second input.
pub fn corner(wet: bool, speed_kph: f32, assisted: bool) -> Corner {
    let w = World::flat_test_track(wet);
    let mut c = rolling(&w, speed_kph, assisted);
    let mut r = Corner::default();
    let mut trim = 0.;
    let mut n = 0_f32;
    for i in 0..(5 * 120) {
        let gas = throttle_to(speed_kph / KPH, &c, &mut trim);
        let prev = c.accel.x;
        c.step(
            &w,
            Input {
                steer: 0.65,
                gas,
                ..Input::default()
            },
        );
        r.response.step(&c, prev);
        if i >= 180 {
            r.mean_lat_g += c.accel.x / G;
            r.mean_speed_kph += c.speed() * KPH;
            r.mean_yaw_deg_s += c.spin.to_degrees();
            n += 1.;
        }
    }
    r.mean_lat_g /= n;
    r.mean_speed_kph /= n;
    r.mean_yaw_deg_s /= n;
    r.radius = r.mean_speed_kph / KPH / r.mean_yaw_deg_s.to_radians().abs().max(0.00001);
    r
}

#[derive(Debug, Default)]
pub struct Drift {
    pub response: Response,
    pub peak_drift_deg: f32,
    pub drift_secs_over_12_deg: f32,
    pub recovery_s: Option<f32>,
    pub recovered_slip_deg: f32,
    pub rear_lock: bool,
    pub front_rolling: bool,
    pub exit_speed_kph: f32,
}
/// Purposeful handbrake entry, counter-steer, then coasting straight recovery.
/// Initial speed 70 km/h, no snap to heading or replayed path.
pub fn drift(wet: bool, assisted: bool) -> Drift {
    let w = World::flat_test_track(wet);
    let mut c = rolling(&w, 70., assisted);
    let mut r = Drift::default();
    let mut settled = 0usize;
    const START: usize = 40;
    const HAND: usize = 74;
    const HAND_RELEASE: usize = 100;
    const RECOVER: usize = 274;
    for i in 0..(7 * 120) {
        let input = if i < START {
            Input {
                gas: 0.35,
                drift: true,
                ..Input::default()
            }
        } else if i < HAND {
            Input {
                steer: 0.84,
                gas: 0.72,
                drift: true,
                ..Input::default()
            }
        } else if i < HAND_RELEASE {
            Input {
                steer: 0.84,
                gas: 0.72,
                hand: true,
                drift: true,
                ..Input::default()
            }
        } else if i < RECOVER {
            Input {
                steer: if i < 154 { -0.32 } else { 0. },
                gas: 0.48,
                drift: true,
                ..Input::default()
            }
        } else {
            Input::default()
        };
        let prev = c.accel.x;
        c.step(&w, input);
        r.response.step(&c, prev);
        if i == HAND_RELEASE - 1 {
            r.rear_lock = c.wheels[2].omega.abs() < 0.001 && c.wheels[3].omega.abs() < 0.001;
            r.front_rolling = c.wheels[0].omega.abs() > 1. && c.wheels[1].omega.abs() > 1.;
        }
        if (HAND_RELEASE..RECOVER).contains(&i) {
            let slip = c.slide.abs().to_degrees();
            r.peak_drift_deg = r.peak_drift_deg.max(slip);
            r.drift_secs_over_12_deg += (slip > 12.) as u8 as f32 * DT;
        }
        if i >= RECOVER {
            if c.slide.abs() < 0.06 && c.spin.abs() < 0.078 {
                settled += 1;
            } else {
                settled = 0;
            }
            if settled == 30 && r.recovery_s.is_none() {
                r.recovery_s = Some((i - RECOVER + 1 - 30) as f32 * DT);
            }
        }
    }
    r.recovered_slip_deg = c.slide.abs().to_degrees();
    r.exit_speed_kph = c.speed() * KPH;
    r
}
