// Deterministic physics calibration: not an instrumented real-car test.
use glam::Vec2;
use veyra::{
    physics::{engine_torque_nm, wheel_radius, Car, Input, BLACK_PANTHER_MASS, DT},
    road::World,
};
fn car(w: &World, stock: bool) -> Car {
    let mut c = Car::on_surface(w, Vec2::ZERO, 0.);
    c.set_stock_reference(stock);
    for _ in 0..240 {
        c.step(w, Input::default());
    }
    c
}
fn run_launch(stock: bool, wet: bool) -> (f32, f32, f32, [f32; 4], f32) {
    let w = World::flat_test_track(wet);
    let mut c = car(&w, stock);
    let mut t100 = 0.;
    let mut t200 = 0.;
    let mut peak = [0f32; 4];
    let mut share = 0.;
    let mut final_top = 0.;
    for n in 1..=90 * 120 {
        let old = c.speed() * 3.6;
        c.step(
            &w,
            Input {
                gas: 1.,
                ..Input::default()
            },
        );
        let v = c.speed() * 3.6;
        for (i, p) in peak.iter_mut().enumerate() {
            if (5.0..=100.0).contains(&v) {
                *p = p.max(c.wheels[i].slip);
            }
        }
        if t100 == 0. && v >= 100. {
            t100 = (n as f32 - 1. + (100. - old) / (v - old)) * DT;
        }
        if t200 == 0. && v >= 200. {
            t200 = (n as f32 - 1. + (200. - old) / (v - old)) * DT;
        }
        assert!(c.front_share >= 0.14 && c.front_share <= 0.501);
        assert!(c.ride.loads.iter().sum::<f32>() > 100.);
        share = c.front_share;
        if n > 85 * 120 {
            final_top += v / (5. * 120.);
        }
    }
    assert_eq!(c.gear, 6);
    assert!((c.speed() * 3.6 - final_top).abs() < 0.5);
    (t100, t200, final_top, peak, share)
}
#[test]
fn calibrated_stock_and_concept_acceleration() {
    let (a, b, top, _, _) = run_launch(true, false);
    let (c, d, tuned, peaks, _) = run_launch(false, false);
    eprintln!("stock 0–100 {a:.3}, 0–200 {b:.3}, top {top:.2}; tuned {c:.3}/{d:.3}/{tuned:.2}");
    // Published LP610-4 3.2 / 9.9s; tuned targets are simulation assumptions.
    assert!(
        (3.0..3.45).contains(&a) && (9.45..10.45).contains(&b) && (320.0..=335.0).contains(&top)
    );
    assert!((2.5..3.1).contains(&c) && (6.1..7.2).contains(&d) && (350.0..=380.0).contains(&tuned));
    assert!(d < b * 0.78 && tuned > top + 25.);
    assert!(
        peaks.iter().all(|&x| x > 0.06 && x < 0.14),
        "AWD controlled slip {peaks:?}"
    );
}
#[test]
fn exact_declared_power_and_transient_boost() {
    let max = |boost: f32| {
        (930..=8500)
            .map(|r| engine_torque_nm(r as f32, boost) * r as f32 * std::f32::consts::TAU / 60000.)
            .fold(0f32, f32::max)
    };
    assert!((max(1.) - 736.24).abs() < 0.15);
    assert!((max(0.) - 449.).abs() < 0.6);
    assert!((engine_torque_nm(6500., 0.) - 560.).abs() < 0.01);
    assert!((engine_torque_nm(6500., 1.) - 1000.).abs() < 0.01);
    let w = World::flat_test_track(false);
    let mut c = car(&w, false);
    let f = c.ride.loads[0] + c.ride.loads[1];
    assert!((f / (BLACK_PANTHER_MASS * 9.81) - 0.42).abs() < 0.005);
    for _ in 0..12 {
        c.step(
            &w,
            Input {
                gas: 1.,
                ..Input::default()
            },
        );
    }
    assert!(c.boost < 0.3);
    for _ in 0..240 {
        c.step(
            &w,
            Input {
                gas: 1.,
                ..Input::default()
            },
        );
    }
    assert!(c.boost > 0.90 && c.boost <= 1.001);
    for _ in 0..100 {
        c.step(&w, Input::default());
    }
    assert!(c.boost < 0.12);
}
#[test]
fn predictive_abs_holds_slip_in_dry_wet_and_cornering() {
    let run = |wet: bool, steer: f32| {
        let w = World::flat_test_track(wet);
        let mut c = car(&w, false);
        c.vel = Vec2::NEG_Y * (100. / 3.6);
        c.gear = 2;
        for (i, wheel) in c.wheels.iter_mut().enumerate() {
            wheel.omega = (100. / 3.6) / wheel_radius(i);
        }
        let mut max_slip = 0f32;
        let mut max_front = 0f32;
        for _ in 0..1000 {
            c.step(
                &w,
                Input {
                    brake: 1.,
                    steer,
                    ..Input::default()
                },
            );
            if c.speed() > 20. / 3.6 {
                max_slip = max_slip.max(
                    c.wheels
                        .iter()
                        .map(|w| (-w.slip).max(0.))
                        .fold(0., f32::max),
                );
                max_front = max_front
                    .max((c.ride.loads[0] + c.ride.loads[1]) / c.ride.loads.iter().sum::<f32>());
            }
            if c.speed() < 0.15 {
                assert!(max_slip < 0.17, "peak braking slip {max_slip}");
                assert!(max_front > 0.56);
                assert!(!c.reverse);
                return c.distance;
            }
        }
        panic!("ABS failed to stop")
    };
    let dry = run(false, 0.);
    let wet = run(true, 0.);
    let corner = run(false, 0.6);
    assert!((30.0..=36.0).contains(&dry), "dry {dry}");
    assert!(
        (37.0..=46.0).contains(&wet) && wet > dry * 1.17,
        "wet {wet}"
    );
    assert!(corner > dry && corner < dry * 1.23, "corner {corner}");
}
