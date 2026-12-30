use glam::{vec2, Vec2};
use veyra::{physics::*, road::*, scenery, suspension::Suspension};
fn rolling(world: &World, p: Vec2, dir: Vec2, speed: f32) -> Car {
    let mut c = Car::on_surface(world, p, heading(dir));
    c.vel = dir * speed;
    for (i,wheel) in c.wheels.iter_mut().enumerate() {
        wheel.omega = speed / wheel_radius(i);
    }
    c
}
#[test]
fn rail_seams_keep_tangential_motion() {
    let mut w = World::new();
    for i in -12..12 {
        let a = PLAZA + vec2(0., i as f32 * 3.);
        w.barrier(a, a + Vec2::Y * 3., 0.31, Material::Rail);
    }
    for sign in [-1., 1.] {
        let mut c = rolling(
            &w,
            PLAZA + vec2(1.65 * sign, 20.),
            vec2(-0.12 * sign, -1.).normalize(),
            29.,
        );
        let mut spin = 0f32;
        let mut peak = 0f32;
        for _ in 0..138 {
            c.step(&w, Input::default());
            assert!((c.pos.x - PLAZA.x) * sign > 1.30);
            spin = spin.max(c.spin.abs());
            peak = peak.max(c.impact);
        }
        eprintln!("scrape speed {}, peak spin {spin}", c.speed());
        assert!(peak > 0. && c.vel.y < -23. && spin < 2.1);
    }
}
#[test]
fn high_speed_wall_and_thin_post() {
    for kind in [
        Material::Rail,
        Material::Post,
        Material::Wood,
        Material::Rock,
        Material::Masonry,
    ] {
        let mut w = World::new();
        let dx = match kind {
            Material::Rail | Material::Masonry => Vec2::X * 7.,
            _ => Vec2::ZERO,
        };
        w.barrier(PLAZA - dx, PLAZA + dx, 0.06, kind);
        let mut c = rolling(&w, PLAZA + Vec2::Y * 11., Vec2::NEG_Y, 77.);
        let mut peak = 0f32;
        for _ in 0..160 {
            c.step(&w, Input::default());
            peak = peak.max(c.impact);
            assert!(c.pos.y > PLAZA.y + 2.4);
            assert!(c.spin.abs() < 0.01 && (c.ride.height - 6.).abs() < 0.11);
        }
        assert!(peak > 0.95 && c.hit_kind == kind && c.speed() < 4.);
    }
}
#[test]
fn mirrored_bumper_hits_and_light_taps() {
    let mut w = World::new();
    w.obstacle(PLAZA, 0.17);
    let run = |offset: f32, v: f32| {
        let mut c = rolling(&w, PLAZA + vec2(offset, 2.8), Vec2::NEG_Y, v);
        for _ in 0..90 {
            c.step(&w, Input::default());
            if c.impact > 0.1 {
                break;
            }
        }
        c
    };
    let a = run(-0.54, 13.);
    let b = run(0.54, 13.);
    assert!(a.spin > 0.25 && (a.spin + b.spin).abs() < 0.001);
    let tap = run(0., 0.6);
    assert!(tap.speed() < 0.05 && tap.impact < 0.01);
}
#[test]
fn parking_lock_and_reverse_follow_the_same_arc() {
    let w = World::new();
    let mut radii = vec![];
    for sign in [-1., 1.] {
        for speed in [-3., 3.] {
            let mut c = rolling(&w, PLAZA, Vec2::NEG_Y, speed);
            let steer = Input {
                steer: sign,
                ..Input::default()
            };
            for _ in 0..90 {
                c.step(&w, steer)
            }
            let inner = usize::from(sign > 0.);
            assert!(c.wheel_steer(inner).abs() > c.wheel_steer(1 - inner).abs());
            assert!(c.spin * speed * sign > 0.);
            let radius = c.speed() / c.spin.abs();
            assert!((4.1..4.9).contains(&radius), "parking CoM turn radius {radius:.2} m");
            radii.push(radius);
            for _ in 0..60 {
                c.step(&w, Input::default());
            }
            assert!(c.steer.abs() < 0.005 && c.spin.abs() < 0.03);
        }
    }
    assert!(radii.iter().all(|r| (r - radii[0]).abs() < 0.15));
}
#[test]
fn steep_bank_and_pad_exit_regression() {
    let mut w = World::new();
    scenery::build(&mut w);
    for (p, dir) in [
        (vec2(-219.12296, 90.2639), vec2(0.36812726, 0.92977536)),
        (vec2(-177.66667, 156.), vec2(0.6723121, -0.7402679)),
        (vec2(-54.20101, -143.33403), vec2(0.12894578, 0.9916517)),
        (vec2(199., -145.), vec2(0.9919599, 0.12655318)),
    ] {
        for wet in [false, true] {
            w.wet = wet;
            let mut c = rolling(&w, p, dir, 30.);
            for _ in 0..240 {
                c.step(&w, Input::default());
                assert!(c.ride.height - Suspension::plane(c.ride.ground).x < 1.6);
                assert!(c.ride.velocity.x < 5.);
                assert!(w.terrain(c.pos) > 1.);
            }
        }
    }
}

#[test]
fn reversing_steering_at_walking_speed_is_progressive() {
    let w = World::new();
    let mut car = rolling(&w, PLAZA, Vec2::NEG_Y, 2.5);
    let mut previous = 0.;
    for i in 0..158 {
        let steer = if i < 72 { -1. } else { 1. };
        car.step(
            &w,
            Input {
                steer,
                ..Default::default()
            },
        );
        assert!((car.steer - previous).abs() < 0.031);
        previous = car.steer;
        if i == 71 {
            assert!(car.spin < -0.35)
        }
    }
    assert!(car.spin > 0.35);
    assert!(car.speed() < 2.5);
}

#[test]
fn full_lock_is_available_inside_touch_button() {
    let mut g = veyra::Game::new();
    g.set_control_preferences(veyra::ControlPreferences{wheel:false,..Default::default()});
    for (x, expected) in [(120., -1.), (178., 0.), (236., 1.)] {
        g.touch(8, x, 604., true);
        for _ in 0..90 {
            g.advance(DT);
        }
        assert_eq!(g.input.steer, expected);
        assert!((g.car.steer - expected * STEERING_LOCK).abs() < 0.002);
        g.touch(8, x, 604., false);
    }
}

#[test]
fn surface_is_spatial_and_rougher_off_road() {
    let w = World::new();
    let mut sums = [0.; 2];
    for i in 0..900 {
        let p = vec2(i as f32 * 0.13, 23.);
        for (j, dist) in [0., 9.5].into_iter().enumerate() {
            let y = w.micro_surface(p, dist);
            assert_eq!(y, w.micro_surface(p, dist));
            assert!(y.abs() < [0.006, 0.045][j]);
            sums[j] += y * y;
        }
    }
    assert!(sums[0] > 0. && sums[1] > sums[0] * 16.);
}

#[test]
fn loaded_shift_interrupts_engine_torque() {
    let w = World::new();
    let mut c = rolling(&w, PLAZA + vec2(0., 38.), Vec2::NEG_Y, 7.);
    let mut peak = 0f32;
    let mut trough = 1f32;
    for _ in 0..300 {
        c.step(
            &w,
            Input {
                gas: 1.,
                ..Default::default()
            },
        );
        peak = peak.max(c.engine_load);
        if c.shift_pulse > 0.3 {
            trough = trough.min(c.engine_load);
        }
    }
    assert!(peak > 0.55 && trough < peak * 0.35, "{peak}, {trough}");
}
