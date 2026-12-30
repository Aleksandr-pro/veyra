// Regression probes for the game's handling only, not real-car test results.
// These use open-loop driver inputs and the original tire/driveline solver.
#[path = "support/maneuvers.rs"]
mod maneuvers;
use glam::Vec2;
use veyra::{
    physics::{Input, BLACK_PANTHER_MASS, DT, STEERING_LOCK},
    road::World,
};

#[test]
fn normal_mode_has_brisk_but_bounded_reversals() {
    for wet in [false, true] {
        for speed in [60., 100., 160.] {
            let assisted = maneuvers::reversal(wet, speed, true);
            let sim = maneuvers::reversal(wet, speed, false);
            eprintln!("{speed:.0}km/h wet={wet}: normal response/reversal/settle {:?}/{:?}/{:?}, peak slip {:.2}deg; sim {:?}/{:?}/{:?}, {:.2}deg",
                assisted.entry_response_s,assisted.reversal_s,assisted.settle_s,assisted.peak_slip_deg,
                sim.entry_response_s,sim.reversal_s,sim.settle_s,sim.peak_slip_deg);
            assert!(assisted.entry_response_s.is_some_and(|t| t < 0.18));
            assert!(assisted.reversal_s.is_some_and(|t| t < 0.22));
            assert!(assisted.settle_s.is_some_and(|t| t < 0.55));
            assert!(assisted.peak_slip_deg < 5.0 && assisted.peak_lat_g < 1.18);
            assert!(assisted.peak_jerk_g_s < 8.5 && assisted.max_roll_deg < 4.);
            assert!(assisted.max_steer_deg <= STEERING_LOCK.to_degrees() + 0.01);
            assert!(sim.max_steer_deg <= STEERING_LOCK.to_degrees() + 0.01);
            assert!(sim.peak_slip_deg.is_finite() && sim.peak_lat_g < 1.35);
            if speed >= 100. {
                // Extra aid must genuinely differ by damping excess yaw and
                // tracking the new driver direction, not merely relabel it.
                assert!(assisted.reversal_s.unwrap() < sim.reversal_s.unwrap() * 0.78);
                assert!(assisted.peak_slip_deg < sim.peak_slip_deg * 0.85);
                assert!(assisted.settle_s.unwrap() < sim.settle_s.unwrap());
            }
        }
    }
}

#[test]
fn high_speed_corners_remain_progressive_and_surface_sensitive() {
    for speed in [90., 160.] {
        let dry = maneuvers::corner(false, speed, true);
        let wet = maneuvers::corner(true, speed, true);
        eprintln!("{speed:.0}km/h normal .65 steer: mean lateral dry {:.3}g, wet {:.3}g; radius {:.1}/{:.1}m",
            dry.mean_lat_g,wet.mean_lat_g,dry.radius,wet.radius);
        assert!((0.57..0.95).contains(&dry.mean_lat_g));
        assert!((0.45..0.82).contains(&wet.mean_lat_g));
        assert!(wet.mean_lat_g < dry.mean_lat_g * 0.9 && wet.radius > dry.radius * 1.12);
        assert!(dry.mean_speed_kph > speed * 0.96 && wet.mean_speed_kph > speed * 0.96);
        assert!(dry.response.peak_slip_deg < 5. && wet.response.peak_slip_deg < 5.);
        assert!(dry.response.max_roll_deg < 4. && wet.response.max_roll_deg < 4.);
        let raw = maneuvers::corner(false, speed, false);
        assert!(raw.mean_lat_g.is_finite() && raw.response.peak_slip_deg < 15.);
    }
}

#[test]
fn handbrake_drift_has_real_rear_lock_and_controlled_recovery() {
    for wet in [false, true] {
        let d = maneuvers::drift(wet, true);
        eprintln!(
            "drift wet={wet}: peak {:.2}deg, >12deg {:.2}s, recovery {:?}, exit {:.1}km/h",
            d.peak_drift_deg, d.drift_secs_over_12_deg, d.recovery_s, d.exit_speed_kph
        );
        assert!(d.rear_lock && d.front_rolling);
        assert!((12.0..45.0).contains(&d.peak_drift_deg));
        assert!(d.drift_secs_over_12_deg > 0.25);
        assert!(d.recovery_s.is_some_and(|t| t < 1.6));
        assert!(d.recovered_slip_deg < 3. && d.exit_speed_kph > 40.);
        assert!(d.response.peak_yaw_deg_s < 110.);
        // SIM still uses physical rear-lock and tire force response. This
        // particular open-loop counter-input is not guaranteed to recover a
        // raw, larger slide; the driver needs to counter-steer appropriately.
        let sim = maneuvers::drift(wet, false);
        assert!(sim.rear_lock && sim.front_rolling && sim.peak_drift_deg.is_finite());
        assert!(sim.peak_drift_deg > d.peak_drift_deg);
    }
}

#[test]
fn straight_line_power_and_parking_are_independent_of_assist() {
    let w = World::flat_test_track(false);
    let mut normal = maneuvers::rolling(&w, 0., true);
    let mut sim = maneuvers::rolling(&w, 0., false);
    for _ in 0..(7 * 120) {
        let input = Input {
            gas: 1.,
            ..Input::default()
        };
        normal.step(&w, input);
        sim.step(&w, input);
        assert!((normal.speed() - sim.speed()).abs() < 0.0001);
        assert_eq!(normal.gear, sim.gear);
        assert_eq!(normal.boost, sim.boost);
        assert_eq!(normal.front_share, sim.front_share);
        assert!(normal.pos.distance(sim.pos) < 0.001);
    }
    for speed in [0., 2.5 * 3.6] {
        let mut normal = maneuvers::rolling(&w, speed, true);
        let mut sim = maneuvers::rolling(&w, speed, false);
        for _ in 0..90 {
            let input = Input {
                steer: 1.,
                ..Input::default()
            };
            normal.step(&w, input);
            sim.step(&w, input);
            assert!((normal.steer - sim.steer).abs() < 0.00001);
            assert!(normal.pos.distance(sim.pos) < 0.0001);
        }
        if speed == 0. {
            assert!((normal.steer - STEERING_LOCK).abs() < 0.002);
        }
    }
}

#[test]
fn assist_switch_respects_wheel_rate_and_coast_cannot_create_energy() {
    let w = World::flat_test_track(false);
    let mut c = maneuvers::rolling(&w, 100., true);
    // Seed a controlled lateral/yaw disturbance with wheels already rolling.
    // Approximate kinetic energy includes the actual body mass/yaw inertia and
    // four wheel inertias used by the 0.2.9 calibration, excluding suspended
    // vertical energy. Test a modest tolerance for fixed-step exchanges.
    c.vel += Vec2::X * 2.;
    c.spin = 0.40;
    let energy = |c: &veyra::physics::Car| {
        0.5 * BLACK_PANTHER_MASS * c.vel.length_squared()
            + 0.5 * 2710. * c.spin * c.spin
            + c.wheels
                .iter()
                .enumerate()
                .map(|(i, w)| 0.5 * (if i < 2 { 1.58 } else { 2.55 }) * w.omega * w.omega)
                .sum::<f32>()
    };
    let initial = energy(&c);
    for i in 0..360 {
        if i == 100 || i == 220 {
            c.set_steering_assist(i == 220);
        }
        let before = c.steer;
        c.step(&w, Input::default());
        assert!((c.steer - before).abs() <= 3.68 * DT + 0.00001);
        assert!(energy(&c) <= initial * 1.003);
    }
    assert!(energy(&c) < initial * 0.94);
}
