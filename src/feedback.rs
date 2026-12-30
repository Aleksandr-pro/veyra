// A single 120 Hz response for the camera and haptic events. Integrating here
// keeps the motion independent of GPU frame rate, including while paused.
use crate::{
    physics::{Car, DT},
    road::smooth,
};
use glam::{vec2, Vec2};
#[derive(Default)]
pub(crate) struct Motion {
    pub accel: Vec2,
    pub speed: f32,
    pub lean: f32,
    pub shake: Vec2,
    pub shift: f32,
    pub pulse: u8,
    velocity: Vec2,
    last_impact: f32,
    last_rough: f32,
    last_shift: f32,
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
        let cut = c.shift_pulse > self.last_shift;
        let impact = c.impact > self.last_impact + 0.09;
        let verge = c.roughness > 0.34 && self.last_rough <= 0.34 && c.speed() > 6.;
        self.cooldown = (self.cooldown - DT).max(0.);
        if !enabled {
            self.pulse = 0;
        } else if self.cooldown == 0. && (cut || impact || verge) {
            self.pulse = if impact {
                (58. + c.impact * 82.) as u8
            } else if cut {
                49
            } else {
                34
            };
            self.cooldown = 0.19;
        }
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{road::PLAZA, Game};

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
    fn four_views_and_vibration_toggle() {
        let mut g = Game::new();
        for expected in [1, 2, 3, 0] {
            g.touch(45, 1276., 67., true);
            g.touch(45, 1276., 67., false);
            assert_eq!(g.camera, expected);
        }
        g.pause();
        g.touch(45, 720., 619., true);
        g.touch(45, 720., 619., false);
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
