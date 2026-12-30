// An in-game lane-avoidance probe; not an ISO certified course or road test.
#[allow(dead_code)]
#[path = "support/maneuvers.rs"]
mod maneuvers;
use glam::vec2;
use veyra::{
    physics::{Input, DT},
    road::{forward, smooth, World},
};

fn lane(s: f32) -> f32 {
    3.4 * smooth((s - 10.) / 35.) * (1. - smooth((s - 65.) / 40.))
        - 3.4 * smooth((s - 132.) / 38.) * (1. - smooth((s - 193.) / 40.))
}
#[test]
fn assisted_double_lane_avoidance_uses_real_touches_equivalent_inputs() {
    for (wet, kph) in [(false, 90.), (true, 76.)] {
        let mut w = World::flat_test_track(wet);
        // Three small physical obstacles force two lane changes. The driver
        // below only computes steering/gas, never edits position or velocity.
        w.obstacle(vec2(0., -55.), 0.26);
        w.obstacle(vec2(3.4, -125.), 0.26);
        w.obstacle(vec2(0., -182.), 0.26);
        let mut car = maneuvers::rolling(&w, kph, true);
        let speed = kph / 3.6;
        let mut trim = 0.;
        let mut peak_slip = 0_f32;
        let mut peak_err = 0_f32;
        let mut gates = [None; 3];
        for _ in 0..(18 * 120) {
            let s = -car.pos.y;
            let look = 9. + car.speed() * 0.26;
            let target = vec2(lane(s + look), -s - look);
            let f = forward(car.yaw);
            let dir = (target - car.pos).normalize_or_zero();
            let steer = (f.perp_dot(dir) * 2.1 - car.spin * 0.20).clamp(-1., 1.);
            let err = speed - car.speed();
            trim = (trim + err * DT * 0.075).clamp(0., 0.42);
            let gas = (trim + err * 0.26).clamp(0., 0.70);
            car.step(
                &w,
                Input {
                    steer,
                    gas,
                    ..Input::default()
                },
            );
            let s = -car.pos.y;
            peak_slip = peak_slip.max(car.slide.abs().to_degrees());
            peak_err = peak_err.max((car.pos.x - lane(s)).abs());
            for (i, gate) in [55., 125., 182.].iter().enumerate() {
                if gates[i].is_none() && s >= *gate {
                    gates[i] = Some(car.pos.x);
                }
            }
            assert!(car.pos.is_finite() && car.speed().is_finite());
            assert!(
                car.impact < 0.001,
                "collision wet={wet} s={s} x={}",
                car.pos.x
            );
            if s > 320. {
                break;
            }
        }
        eprintln!("lane-change wet={wet}: gates={gates:?}, peak_error {peak_err:.2}m, peak_slip {peak_slip:.2}deg, exit {:?} @ {:.1}km/h",car.pos,car.speed()*3.6);
        assert!(car.pos.y < -320. && car.pos.x.abs() < 0.9);
        assert!(
            gates[0].is_some_and(|x| x > 2.)
                && gates[1].is_some_and(|x| x < 1.5)
                && gates[2].is_some_and(|x| x < -2.)
        );
        assert!(peak_err < 3.0 && peak_slip < 5. && car.speed() >= speed * 0.90);
    }
}
