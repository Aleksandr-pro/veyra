//! Exercise the production vehicle, tyres, road contacts, suspension and
//! substepped collision solver. There is no position correction during a run.
use glam::{vec2, Vec2, Vec3Swizzles};
use veyra::{meridian as city, physics::*, road::*, scenery, Game};

fn drive(w: &World, name: &str, line: &[Vec2], speed: f32) -> (f32, f32) {
    let mut c = Car::on_surface(w, line[0], heading(line[1] - line[0]));
    let mut i = 1;
    let (mut peak, mut impact, mut deviation) = (c.ride.height, 0f32, 0f32);
    let sum: f32 = line.windows(2).map(|s| s[0].distance(s[1])).sum();
    for _ in 0..((sum / speed * 1.6 + 12.) / DT) as usize {
        let f = forward(c.yaw);
        while i + 1 < line.len() && c.pos.distance(line[i]) < 5. + c.speed() * 0.39 {
            i += 1;
        }
        let v = line[i] - c.pos;
        if i + 1 == line.len() && v.length() < 1. {
            eprintln!("{name} {sum:0.0}m, max height {peak:0.2}, max impact {impact:0.3}, route error {deviation:0.2}");
            assert!(impact < 0.1, "{name} {impact}");
            return (peak, deviation);
        }
        let steer = (f.perp_dot(v.normalize_or_zero()) * 2.6 - c.spin * 0.17).clamp(-1., 1.);
        let err = speed - c.speed();
        c.step(
            w,
            Input {
                steer,
                gas: (0.07 + 0.22 * err).clamp(0., 0.75),
                brake: (-err * 0.14).clamp(0., 0.8),
                ..Default::default()
            },
        );
        peak = peak.max(c.ride.height);
        impact = impact.max(c.impact);
        if i % 5 == 0 {
            let error = line[i.saturating_sub(24)..=i]
                .windows(2)
                .map(|s| {
                    let v = s[1] - s[0];
                    (s[0] + v * ((c.pos - s[0]).dot(v) / v.length_squared()).clamp(0., 1.))
                        .distance(c.pos)
                })
                .fold(f32::MAX, f32::min);
            deviation = deviation.max(error);
        }
        assert!(
            w.drive_bounds(c.pos)
                && c.pos.is_finite()
                && c.ride.height > 4.8
                && c.ride.height < 22.,
            "{name} {:?} h {}",
            c.pos,
            c.ride.height
        );
        assert!(
            c.impact < 0.1,
            "{name} unexpected hit {:?} at {:?}, {:?}",
            c.hit_kind,
            c.pos,
            c.impact
        );
    }
    panic!(
        "{name} stopped at {:?}, target {:?} height {} speed {}",
        c.pos,
        line[i],
        c.ride.height,
        c.speed()
    )
}
#[test]
fn road_and_deck_connections() {
    let mut w = World::new();
    let _map = scenery::build(&mut w);
    assert_eq!(w.paths.len(), 26);
    for (id, path) in w.metro.iter().enumerate() {
        for p in path {
            let h = w.wheel_height(p.xz(), 0., p.y);
            assert!((p.y - h).abs() < 0.21, "{id} point {p}, height {h}");
            assert!(w.drive_bounds(p.xz()));
        }
        for seg in path.windows(2) {
            assert!(seg[0].xz().distance(seg[1].xz()) <= 8.01);
        }
    }
    let path = |a: Vec2, b: Vec2| {
        let n = a.distance(b).ceil() as usize;
        (0..=n)
            .map(|i| a.lerp(b, i as f32 / n as f32))
            .collect::<Vec<_>>()
    };
    drive(
        &w,
        "Costa / bridge / Meridian / tunnel",
        &path(vec2(103., -316.), vec2(103., -3000.)),
        24.,
    );
    drive(
        &w,
        "return to Costa",
        &path(vec2(96., -1500.), vec2(96., -316.)),
        19.,
    );
    drive(
        &w,
        "port to waterfront",
        &path(vec2(-905., -2300.), vec2(1107., -2300.)),
        23.,
    );
    drive(
        &w,
        "parking west-east",
        &path(vec2(244., -1984.), vec2(388., -1984.)),
        9.,
    );
    let peak = drive(
        &w,
        "flyover",
        &path(vec2(-764., -2492.), vec2(964., -2492.)),
        20.,
    )
    .0;
    assert!((14.0..14.6).contains(&peak));
    for ramp in w.metro.iter().rev().take(4) {
        let line: Vec<_> = ramp.iter().rev().map(|p| p.xz()).collect();
        let peak = drive(&w, "slip road", &line, 12.).0;
        assert!((13.9..14.6).contains(&peak));
    }
    // All ground-level through streets must work across the overpass.
    for i in -6..=6 {
        let x = 100. + i as f32 * 144. + 2.4;
        let (h, _) = drive(
            &w,
            "underpass",
            &path(vec2(x, -2432.), vec2(x, -2560.)),
            14.,
        );
        assert!(h < 6.3);
    }
}
#[test]
fn city_map_pin_weather_and_contacts() {
    let mut g = Game::new();
    g.key(12, true);
    g.touch(1, 1266., 139., true);
    g.touch(1, 1266., 139., false);
    assert!(g.car.pos.distance(city::PIN) < 0.01 && !g.paused);
    let mut clouds = city::sky::Climate::default();
    let mut max = 0f32;
    for _ in 0..3900 {
        let before = clouds;
        clouds.tick(0.1);
        max = max.max(clouds.film);
        assert!((before.film - clouds.film).abs() < 0.007);
    }
    assert!(max > 0.9 && clouds.film < 0.05);
    let stop = |w: &World| {
        let mut c = Car::on_surface(w, city::PIN, 0.);
        c.vel = Vec2::NEG_Y * 21.;
        for (i, t) in c.wheels.iter_mut().enumerate() {
            t.omega = 21. / wheel_radius(i);
        }
        for _ in 0..800 {
            c.step(
                w,
                Input {
                    brake: 1.,
                    ..Default::default()
                },
            );
            if c.speed() < 0.5 {
                break;
            }
        }
        c.pos.distance(city::PIN)
    };
    let dry = stop(&g.world);
    g.world.city_wet = 1.;
    let wet = stop(&g.world);
    eprintln!("Braking from 21m/s dry {dry:0.2}m wet {wet:0.2}m");
    assert!(wet > dry * 1.10 && !g.world.wet);
    for p in [vec2(100., -850.), vec2(100., -2140.), vec2(1108., -2222.)] {
        let mut car = Car::on_surface(&g.world, p, heading(Vec2::X));
        car.vel = Vec2::X * 27.;
        let mut hit = 0f32;
        for _ in 0..420 {
            car.step(&g.world, Input::default());
            hit = hit.max(car.impact);
            assert!((car.ride.height - g.world.terrain(car.pos)).abs() < 0.55);
        }
        assert!(hit > 0.5, "missed collision from {p} ended {}", car.pos);
    }
}
