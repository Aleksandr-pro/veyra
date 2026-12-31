// A single 120 Hz response for the camera and haptic events. Integrating here
// keeps the motion independent of GPU frame rate, including while paused.
use crate::{
    physics::{Car, DT},
    road::{forward, lift, right, smooth, Material, World},
};
use glam::{vec2, Vec2, Vec3, Vec3Swizzles};
#[derive(Default)]
pub(crate) struct Motion {
    pub accel: Vec2,
    pub speed: f32,
    pub lean: f32,
    pub shake: Vec2,
    pub shift: f32,
    /// Look-ahead follows steering/yaw smoothly instead of snapping with a
    /// touch input. Both chase and in-car view use this at different weights.
    pub turn: f32,
    chase_height: Option<f32>,
    boom_trim: f32,
    boom_target: f32,
    boom_tick: u8,
    pub pulse: u8,
    velocity: Vec2,
    last_impact: f32,
    last_rough: f32,
    last_shift: f32,
    traction_edge: bool,
    grip_cooldown: f32,
    cooldown: f32,
    phase: f32,
}
impl Motion {
    pub fn step(&mut self, c: &Car, clock: f32, enabled: bool) {
        let target = (c.accel / 10.).clamp_length_max(1.);
        self.velocity += ((target - self.accel) * 112. - self.velocity * 17.) * DT;
        self.accel += self.velocity * DT;
        self.speed += (smooth((c.speed() - 3.) / 53.) - self.speed) * 0.045;
        self.lean += (c.spin.clamp(-1.4, 1.4) * smooth(c.speed() / 6.) - self.lean) * 0.063;
        let moving = smooth(c.speed() / 5.);
        let turn = ((c.steer * (0.30 + self.speed * 0.46) + c.spin * 0.11 + c.slide * 0.08)
            * moving)
            .clamp(-0.22, 0.22);
        self.turn += (turn - self.turn) * (1. - (-DT * 8.).exp());
        let raw_height = c.ride.height + 0.028;
        let height = self.chase_height.get_or_insert(raw_height);
        *height += (raw_height - *height) * (1. - (-DT * 13.).exp());
        let cut = c.shift_pulse > self.last_shift;
        let impact = c.impact > self.last_impact + 0.09;
        let verge = c.roughness > 0.34 && self.last_rough <= 0.34 && c.speed() > 6.;
        self.cooldown = (self.cooldown - DT).max(0.);
        self.grip_cooldown = (self.grip_cooldown - DT).max(0.);
        // Phone haptics are brief cues, not continuous motor rumble. Detect
        // genuine tire slip or ABS cycling from the physical wheel state.
        let sliding = c.speed() > 5. && (c.skid > 0.34 || c.slide.abs() > 0.15);
        let abs = c.speed() > 5.
            && c.brake > 0.45
            && c.wheels
                .iter()
                .any(|w| w.load > 650. && w.slip.abs() > 0.08);
        let grip_event = sliding || abs;
        if !enabled {
            self.pulse = 0;
            self.grip_cooldown = 0.;
        } else {
            if self.cooldown == 0. && (cut || impact || verge) {
                let amp = if impact {
                    (58. + c.impact * 82.) as u8
                } else if cut {
                    49
                } else {
                    34
                };
                self.pulse = self.pulse.max(amp);
                self.cooldown = 0.19;
            }
            if grip_event && (!self.traction_edge || self.grip_cooldown == 0.) {
                let amp = if abs {
                    37
                } else {
                    (34. + c.skid * 18.).clamp(34., 52.) as u8
                };
                self.pulse = self.pulse.max(amp);
                self.grip_cooldown = if abs { 0.15 } else { 0.23 };
            }
        }
        self.traction_edge = grip_event;
        self.last_impact = c.impact;
        self.last_shift = c.shift_pulse;
        self.last_rough = c.roughness;
        self.shift += (c.shift_pulse - self.shift) * 0.29;
        self.phase = (self.phase + DT * (31. + c.rpm * 0.004)) % std::f32::consts::TAU;
        // The body follows actual suspension travel. Only the small residual
        // vibration from tyres, engine and hard contacts is added here.
        let rough = c.road_noise * 0.014;
        let hit = c.impact * c.impact * 0.038;
        self.shake = if enabled {
            vec2(
                rough * (c.distance * 1.18).sin() * 0.62 + hit * (clock * 51.).sin(),
                rough * (c.distance * 1.67).sin()
                    + hit * (clock * 67.).sin()
                    + self.phase.sin() * (0.00033 + c.engine_load * 0.0016),
            )
        } else {
            Vec2::ZERO
        };
    }

    /// Preferred camera boom. Headroom and distance expand gently at speed;
    /// shifting/acceleration is already damped by the 120 Hz motion state.
    fn chase_requested(
        &self,
        c: &Car,
        view: i32,
        yaw: f32,
        grade: f32,
        orbit: f32,
        look: f32,
    ) -> (Vec3, Vec3, Vec3, f32) {
        let fast = self.speed;
        let (mut back, mut h, mut look_dist, fov) = if view == 1 {
            (
                8.30 + fast * 1.10,
                3.58 + fast * 0.43,
                3.6 + fast * 1.7,
                53. + fast * 10.,
            )
        } else {
            (
                6.16 + fast * 1.12,
                2.24 + fast * 0.32,
                2.9 + fast * 1.6,
                51. + fast * 12.,
            )
        };
        if c.model.is_x6(){back+=1.35;h+=0.75;look_dist-=0.38;}
        // Raise the sightline smoothly to make tall landmarks legible from the road.
        let look=look+0.067*smooth((-c.pos.y-325.)/330.);
        let raw_height = c.ride.height + 0.028;
        let ground_follow = self
            .chase_height
            .map_or(raw_height, |h| h + (raw_height - h) * 0.22);
        let base = lift(c.pos, ground_follow);
        let track = lift(forward(yaw + orbit), 0.);
        let side = lift(right(forward(c.yaw)), 0.);
        let a = self.accel;
        let manual = smooth(orbit.abs() / 0.6);
        let boom = back + a.y * 0.52 - self.shift * 0.07;
        let height = h - back * grade * 0.61 - a.y * 0.09;
        let eye = base - track * boom
            + Vec3::Y * (height + self.shake.y * 0.62)
            + side * (self.shake.x * 0.58 - a.x * 0.18);
        // Aim down the direction of travel with a subtle turn anticipation.
        // Manual orbit remains authoritative; anticipation is reduced when
        // looking sideways, so the car doesn't wander out of frame.
        let lead = (self.turn * (1.55 + fast * 1.0) + self.lean * 0.14) * (1. - manual * 0.80);
        let target = base
            + track * look_dist
            + side * lead
            + Vec3::Y * (grade * 2.0 + (boom + look_dist) * look - a.y * 0.025);
        // A point above the supercar roof is safe even with a retracted boom.
        let anchor = lift(c.pos, raw_height + if c.model.is_x6(){1.99}else{1.46});
        (anchor, eye, target, fov)
    }

    // Trace the boom against the same terrain and circular object reserves
    // that the world uses for placement/camera clearance. Reserves have no
    // vertical extent, so conservative proxy heights avoid intersecting
    // trees/houses without falsely blocking a camera high above a low rail.
    fn clearance(world: &World, anchor: Vec3, eye: Vec3, margin: f32) -> f32 {
        let length = anchor.xz().distance(eye.xz());
        let count = (length / 0.28).ceil().clamp(6., 40.) as usize;
        let delta = eye - anchor;
        for i in 1..=count {
            let t = i as f32 / count as f32;
            let p = anchor + delta * t;
            let flat = p.xz();
            let upper=crate::meridian::upper(flat,anchor.y-1.46);
            let ground=upper.unwrap_or_else(||world.terrain(flat));
            let previous = (i - 1) as f32 / count as f32;
            if crate::garage::inside(flat)&&p.y>crate::garage::floor()+3.55-margin{return previous;}
            if p.y < ground + 0.48 + margin {
                return previous;
            }
            // Physical barrier capsules distinguish tall trunks/lampposts from
            // short rails (their circular scenery reserves alone cannot).
            for b in world.barriers(flat).iter().chain(crate::garage::gate_barrier(world.garage_open,flat).iter()) {
                if b.upper!=upper.is_some(){continue;}
                let top = match b.kind {
                    Material::Wood => 12.,
                    Material::Post => 4.2,
                    Material::Masonry => 7.5,
                    Material::Rail => 1.25,
                    Material::Rock => 1.7,
                };
                if p.y > ground + top + 0.15 {
                    continue;
                }
                let axis = b.b - b.a;
                let d2 = |position: Vec2| {
                    let rel = position - b.a;
                    let t = (rel.dot(axis) / axis.length_squared().max(0.000001)).clamp(0., 1.);
                    (rel - axis * t).length_squared()
                };
                if d2(anchor.xz()) < (b.radius + 0.06).powi(2) {
                    continue;
                }
                let pad = if b.kind == Material::Wood { 0.28 } else { 0.14 };
                if d2(flat) < (b.radius + margin + pad).powi(2) {
                    return previous;
                }
            }
            for o in world.nearby(flat) {
                // Broad scenery proxies can cover the centre of a valid
                // parking location: don't retract against one we're already
                // inside at the start of the boom.
                if anchor.xz().distance_squared(o.center) < (o.radius + 0.06).powi(2) {
                    continue;
                }
                let proxy_top = if o.radius < 0.40 {
                    1.18
                } else if o.radius < 0.70 {
                    2.25
                } else {
                    3.6 + (o.radius - 0.70) * 1.30
                };
                if p.y < ground + proxy_top + 0.15
                    && flat.distance_squared(o.center) < (o.radius + margin + 0.14).powi(2)
                {
                    return previous;
                }
            }
        }
        1.
    }

    /// Update at physics frequency. A generous soft margin starts retracting
    /// before touching a prop; the smaller hard check in chase_view keeps the
    /// visible rig clear while the spring catches up. Slow release makes the
    /// camera return after passing an obstacle without jumping around.
    pub fn camera_step(
        &mut self,
        c: &Car,
        world: &World,
        view: i32,
        yaw: f32,
        grade: f32,
        orbit: f32,
        look: f32,
    ) {
        // A soft probe at 30 Hz plus the exact hard check per rendered
        // frame is sufficient. Interpolation still runs at physics frequency.
        if view > 1 {
            self.boom_target = 0.;
            self.boom_tick = 0;
        } else {
            if self.boom_tick == 0 {
                let (anchor, eye, _, _) = self.chase_requested(c, view, yaw, grade, orbit, look);
                self.boom_target = 1. - Self::clearance(world, anchor, eye, 0.56);
            }
            self.boom_tick = (self.boom_tick + 1) & 3;
        }
        let rate = if self.boom_target > self.boom_trim {
            21.
        } else {
            5.8
        };
        self.boom_trim += (self.boom_target - self.boom_trim) * (1. - (-DT * rate).exp());
    }

    pub fn chase_view(
        &self,
        c: &Car,
        world: &World,
        view: i32,
        yaw: f32,
        grade: f32,
        orbit: f32,
        look: f32,
    ) -> (Vec3, Vec3, f32) {
        let (anchor, eye, target, fov) = self.chase_requested(c, view, yaw, grade, orbit, look);
        let fraction = (1. - self.boom_trim).min(Self::clearance(world, anchor, eye, 0.19));
        let mut pos = anchor.lerp(eye, fraction);
        // Near a wall, lift the shortened boom instead of letting it plunge
        // into the roof. The rise is continuous and vanishes as the boom opens.
        pos.y += (1. - smooth(fraction / 0.55)) * 1.03;
        pos.y = pos.y.max(world.terrain(pos.xz()) + 0.72);
        if crate::garage::inside(pos.xz()) {pos.y=pos.y.min(crate::garage::floor()+3.32);}
        (pos, target, fov)
    }

    pub fn reset_boom(&mut self) {
        self.boom_trim = 0.;
        self.boom_target = 0.;
        self.boom_tick = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{road::PLAZA, Game};

    #[test]
    fn tire_grip_and_abs_haptics_are_throttled_and_optional() {
        let mut m = Motion::default();
        let mut c = Car::new(PLAZA, 0.);
        c.vel.y = 22.;
        c.skid = 0.80;
        c.wheels[0].load = 3800.;
        c.wheels[0].slip = 0.22;
        m.step(&c, 0., true);
        assert!((34..=52).contains(&std::mem::take(&mut m.pulse)));
        for i in 0..15 {
            m.step(&c, i as f32 * DT, true);
            assert_eq!(m.pulse, 0);
        }
        for i in 15..35 {
            m.step(&c, i as f32 * DT, true);
        }
        assert!((34..=52).contains(&std::mem::take(&mut m.pulse)));
        m.step(&c, 0.35, false);
        assert_eq!(m.pulse, 0);
        c.vel = Vec2::ZERO;
        m.step(&c, 0.36, true);
        assert_eq!(m.pulse, 0);
        c.skid = 0.;
        c.vel.y = 22.;
        c.brake = 1.;
        c.wheels[0].slip = -0.11;
        m.step(&c, 0.4, true);
        assert_eq!(m.pulse, 37);
    }
    #[test]
    fn event_pulses_are_bounded_and_optional() {
        let mut m = Motion::default();
        let mut c = Car::new(PLAZA, 0.);
        c.vel.y = 20.;
        c.shift_pulse = 1.;
        m.step(&c, 0., true);
        assert_eq!(std::mem::take(&mut m.pulse), 49);
        for i in 0..60 {
            m.step(&c, i as f32 * DT, true);
            assert_eq!(m.pulse, 0);
        }
        c.impact = 0.9;
        m.step(&c, 0.6, true);
        assert!(m.pulse > 55 && m.shake.length() < 0.065);
        m.step(&c, 0.7, false);
        assert_eq!((m.shake, m.pulse), (Vec2::ZERO, 0));
    }
    #[test]
    fn chase_retracts_before_an_obstacle_and_returns_smoothly() {
        use crate::road::World;
        let mut c = Car::new(PLAZA, 0.);
        let mut world = World::new();
        c.ride.height = world.terrain(PLAZA);
        let mut m = Motion::default();
        let (anchor, wanted, _, _) = m.chase_requested(&c, 0, 0., 0., 0., 0.);
        let normal = m.chase_view(&c, &world, 0, 0., 0., 0., 0.).0;
        assert!((normal - wanted).length() < 0.01);
        world.obstacle(anchor.lerp(wanted, 0.60).xz(), 1.15);
        let clipped = m.chase_view(&c, &world, 0, 0., 0., 0., 0.).0;
        assert!(clipped.xz().distance(anchor.xz()) < normal.xz().distance(anchor.xz()) * 0.48);
        assert!(clipped.y >= world.terrain(clipped.xz()) + 0.72);
        for _ in 0..80 {
            m.camera_step(&c, &world, 0, 0., 0., 0., 0.);
        }
        let trim = m.boom_trim;
        assert!(trim > 0.45);
        // Orbit into free space. It cannot extend in a single step, but
        // eventually returns to the preferred boom.
        for _ in 0..4 {
            m.camera_step(&c, &world, 0, 0., 0., 1.8, 0.);
        }
        assert!(m.boom_trim > trim * 0.65);
        for _ in 0..180 {
            m.camera_step(&c, &world, 0, 0., 0., 1.8, 0.);
        }
        assert!(m.boom_trim < 0.02);
    }

    #[test]
    fn lookahead_speed_and_chase_stabilization_are_damped() {
        let mut m = Motion::default();
        let mut c = Car::new(PLAZA, 0.);
        c.vel.y = -35.;
        c.accel = vec2(4.5, 7.);
        c.steer = 0.29;
        c.spin = 0.75;
        c.ride.height = 9.;
        m.step(&c, 0., true);
        assert!(m.speed > 0. && m.speed < 0.10);
        assert!(m.turn > 0. && m.turn < 0.04);
        for i in 0..180 {
            m.step(&c, i as f32 * DT, true);
        }
        let faster = m.chase_requested(&c, 0, 0., 0., 0., 0.);
        assert!(faster.3 > 55.);
        assert!(m.turn > 0.10 && m.turn <= 0.22);
        c.ride.height += 0.10;
        m.step(&c, 2., true);
        let next = m.chase_requested(&c, 0, 0., 0., 0., 0.);
        assert!((next.1.y - faster.1.y).abs() < 0.05);
    }
    #[test]
    fn four_views_and_vibration_toggle() {
        let mut g = Game::new();
        for expected in [1, 2, 3, 0] {
            g.touch(45, 1276., 67., true);
            g.touch(45, 1276., 67., false);
            assert_eq!(g.camera, expected);
        }
        g.pause();
        g.touch(45, 1278., 459., true);
        g.touch(45, 1278., 459., false);
        assert!(!g.vibration && g.paused);
        g.pause();
        g.key(0, true);
        for _ in 0..120 {
            g.advance(DT);
        }
        assert!(g.motion.speed > 0. && g.motion.accel.y > 0.);
        assert_eq!(g.motion.shake, Vec2::ZERO);
        g.key(7, true);
        assert_eq!(g.motion.accel, Vec2::ZERO);
    }
}
