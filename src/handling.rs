//! Steering assistance lives above the tire model, not in the tire forces.
//! Normal mode uses driver-requested curvature and a speed/grip-limited yaw
//! reference; simulation mode has direct, speed-bounded steering. Both pass
//! the same real front wheel angles to the unchanged Ackermann/force solver.
use super::{Car, Input};
use crate::road::smooth;

pub(super) struct Steering {
    pub angle: f32,
    pub slew: f32,
    pub response: f32,
    yaw_reference: f32,
    assist: f32,
    slip_severity: f32,
}

#[inline]
fn outside_deadband(x: f32, deadband: f32) -> f32 {
    x - x.clamp(-deadband, deadband)
}

impl Steering {
    pub fn plan(
        car: &Car,
        cmd: &Input,
        u: f32,
        speed: f32,
        sideslip: f32,
        wet: bool,
        enabled: bool,
    ) -> Self {
        // Preserve the calibrated parking lock and geometry, including reverse.
        // Maximum manual lock fades with speed so a full touch input stays
        // drivable even when the extra steering aid is switched off.
        let max_lock = 0.028
            + (if car.model.is_x6(){0.462}else{0.562}) / (1. + (speed / 10.6).powi(2))
            + if cmd.drift {
                0.17 * smooth(speed / 6.) * (1. - smooth((speed - 18.) / 30.))
            } else {
                0.
            };
        let stick = cmd.steer.clamp(-1., 1.);
        let authority = stick * (0.76 + 0.24 * stick.abs());
        // Direct at very high speed still has a touch-safe steering ratio;
        // it is not an automatic countersteer. Drift retains its extra lock.
        let direct_scale = if cmd.drift {
            1.
        } else {
            1. - 0.20 * smooth((speed - 14.) / 29.)
        };
        let direct = authority * max_lock * direct_scale;
        let contact = smooth(car.ride.loads.iter().sum::<f32>() / (car.mass * 9.81 * 0.62));
        // No intervention when stopped, reversing or airborne. Ramp the
        // helper in continuously so it cannot alter parking/reverse geometry.
        let intentional = cmd.drift || cmd.hand;
        let assist = if enabled && u > 1. {
            smooth((speed - 4.5) / if intentional { 8.5 } else { 6.0 }) * contact
        } else {
            0.
        };
        let mut angle = direct;
        let mut yaw_reference = 0.;
        let rear_slip = (car.vel.dot(crate::road::right(crate::road::forward(car.yaw)))
            - car.spin * car.model.rear()).atan2(u.abs().max(3.));
        let effective_slip = if intentional { sideslip } else {
            // At low speed, natural CG sideslip is not rear-tire breakaway.
            // Blend into the calibrated high-speed correction.
            let t = smooth((speed - 8.) / 9.);
            rear_slip + (sideslip - rear_slip) * t
        };
        let slip_severity = if cmd.drift {
            smooth((sideslip.abs() - 0.20) / 0.35)
        } else {
            smooth((effective_slip.abs() - 0.045) / 0.27)
        };
        if assist > 0. {
            // Driver request -> achievable lateral acceleration. This is
            // only a steering reference, not a lateral force or speed clamp.
            // Wet, gravel and longitudinal input reserve reduce the target.
            let surface = if wet { 0.79 } else { 1. };
            let winter=car.wheels.iter().map(|w|w.surface.winter).sum::<f32>()*0.25;
            let grip = if winter>0.001 {
                let load=car.wheels.iter().map(|w|w.load).sum::<f32>().max(1.);
                let mu=car.wheels.iter().map(|w|w.load*(1.22-w.surface.mu_loss)).sum::<f32>()/load;
                (mu/1.22).clamp(0.09,1.)
            }else{surface * (1. - 0.44 * car.roughness.clamp(0., 1.))};
            let powered_corner = if intentional { 0. } else { 0.25 * smooth((cmd.gas - 0.35) / 0.65) };
            let reserve = (1. - powered_corner
                - 0.56 * cmd.brake.clamp(0., 1.).powi(2)
                - 0.12 * cmd.gas.clamp(0., 1.).powi(2))
            .clamp(0.48, 1.)
            .sqrt();
            // Full-lock touch input on coast should not ask the tire to sit
            // on the absolute grip peak at speed. Partial analog input and
            // intentional drift keep their previous calibration.
            let lock_reserve = if intentional { 1. } else {
                1. - 0.10 * smooth((stick.abs() - 0.75) / 0.25)
                    * (1. - smooth(cmd.gas / 0.60)) * smooth((speed - 8.) / 9.)
            };
            let available_lat = 9.81 * if car.model.is_x6(){0.97}else{1.08} * grip * reserve * lock_reserve;
            let kinematic = u.abs() * max_lock.min(car.model.steer_lock()).tan() / car.model.wheelbase();
            yaw_reference = authority * kinematic.min(available_lat / speed.max(3.));
            if cmd.drift || cmd.hand {
                // Deliberate slides don't use the tight normal-mode yaw
                // servo. Retain the driver's original steering authority;
                // a broad deadband allows a developed drift before helping
                // align the front tires toward the velocity vector.
                yaw_reference = authority * kinematic.min(available_lat * 1.40 / speed.max(3.));
                let correction = (outside_deadband(sideslip, 0.16) * 0.48
                    - car.spin * (0.028 * slip_severity))
                    .clamp(-0.19, 0.19);
                angle = direct + correction * assist * if cmd.hand { 0.44 } else { 1. };
            } else {
                // Bicycle feedforward plus a small tire-slip allowance.
                // The allowance represents steering at finite slip angle;
                // the real tire solver still determines actual force.
                let geometric = (car.model.wheelbase() * yaw_reference / u.abs().max(3.)).atan();
                let tire_hint = (yaw_reference * speed / available_lat.max(1.)).clamp(-1., 1.)
                    * (0.023 + 0.007 * smooth(speed / 30.));
                let yaw_error = yaw_reference - car.spin;
                // During a counter-input, slightly stronger error feedback
                // initiates the reversal promptly rather than waiting for
                // the old turn to decay. It never snaps the physical wheels.
                let reversal = if authority * car.spin < -0.01 {
                    1.28
                } else {
                    1.
                };
                let yaw_correction = (yaw_error * (0.150 + 0.088 * smooth(speed / 24.)) * reversal)
                    .clamp(-0.085, 0.085);
                let slip_correction = (outside_deadband(effective_slip, 0.042) * 0.75).clamp(-0.17, 0.17);
                let target = geometric + tire_hint + yaw_correction + slip_correction;
                angle = direct + (target - direct) * assist;
                // Recovery steering can exceed the normal envelope briefly,
                // but remains limited even during a very high-speed spin.
                let envelope = (max_lock + 0.04 + slip_severity * 0.13).min(car.model.steer_lock());
                angle = angle.clamp(-envelope, envelope);
            }
        }
        let angle = angle.clamp(-car.model.steer_lock(), car.model.steer_lock());
        let centering = (car.steer - angle) * car.steer > 0.;
        let base_rate = (2.9 - speed * 0.054).max(0.85) + 0.74 * (1. - smooth(speed / 15.));
        // Progressive steering slew (rad/s) preserves physical load transfer.
        // At speed, normal avoids sluggish reversal but retains a real rate
        // limit; wet surfaces tone the steering speed down slightly.
        let slew = (base_rate * if centering { 1.15 } else { 1. }
            + assist * (if centering { 0.33 } else { 0.16 }) * if wet { 0.80 } else { 1. })
        .min(3.68);
        let response = 20. + assist * 5.;
        Self {
            angle,
            slew,
            response,
            yaw_reference,
            assist,
            slip_severity,
        }
    }

    /// Dissipative excess-yaw assistance. It may oppose unwanted rotation,
    /// never add yaw angular kinetic energy or rotate a car toward a spline.
    /// Simulation mode retains only the common, passive 0.36/s yaw drag.
    pub fn yaw_drag(&self, spin: f32, cmd: &Input, impact: f32) -> f32 {
        let passive = 0.36 * spin;
        if self.assist <= 0. {
            return passive;
        }
        if cmd.hand {
            // Allow the driver to rotate deliberately with the rear locked.
            return passive + spin * 0.42 * self.assist;
        }
        let excess = spin - self.yaw_reference;
        let resist = if excess * spin > 0. { excess } else { 0. };
        let damping = if cmd.drift {
            0.58 + 1.45 * self.slip_severity
        } else {
            2.0 + 4.1 * self.slip_severity
        };
        let controlled = resist * damping;
        // A recent contact gets extra dissipative damping while the driver
        // regains control; no artificial velocity or angular impulse is added.
        let impact_damping = spin * 1.3 * smooth(impact / 0.35);
        passive + self.assist * (controlled + impact_damping)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn assisted_yaw_drag_never_injects_angular_energy() {
        for drift in [false, true] {
            for hand in [false, true] {
                for spin_i in -30..=30 {
                    let spin = spin_i as f32 * 0.11;
                    for reference_i in -15..=15 {
                        let s = Steering {
                            angle: 0.,
                            slew: 0.,
                            response: 0.,
                            yaw_reference: reference_i as f32 * 0.13,
                            assist: 1.,
                            slip_severity: 0.7,
                        };
                        let cmd = Input {
                            drift,
                            hand,
                            ..Input::default()
                        };
                        assert!(s.yaw_drag(spin, &cmd, 0.6) * spin >= 0.);
                    }
                }
            }
        }
    }
}
