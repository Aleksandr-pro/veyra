use glam::vec2;
use veyra::{physics::*, road::*, Game};
fn simulate(w: &World, car: &mut Car, n: usize, input: Input) {
    for _ in 0..n {
        car.step(w, input);
    }
}
#[test]
fn stopped_on_slope() {
    let w = World::new();
    let (p, y) = w.start();
    let mut car = Car::new(p, y);
    simulate(&w, &mut car, 900, Input::default());
    assert!(car.pos.distance(p) < 0.002);
    assert_eq!(car.speed(), 0.);
}
#[test]
fn power_brakes_and_reverse() {
    let w = World::new();
    let mut car = Car::new(PLAZA + vec2(0., 32.), 0.);
    simulate(
        &w,
        &mut car,
        350,
        Input {
            gas: 1.,
            ..Default::default()
        },
    );
    assert!((23.0..35.0).contains(&car.speed()), "AWD launch {:.2} m/s", car.speed());
    let speed = car.speed();
    let brake = Input {
        brake: 1.,
        ..Default::default()
    };
    simulate(&w, &mut car, 150, brake);
    assert!(car.speed() < speed * 0.65 && !car.reverse);
    simulate(&w, &mut car, 330, brake);
    assert!(car.reverse && car.vel.y > 1.);
}
#[test]
fn rear_axle_lock_and_controlled_breakaway() {
    let w = World::new();
    let mut car = Car::new(PLAZA + vec2(0., 39.), 0.);
    let mut u = Input {
        drift: true,
        gas: 1.,
        ..Default::default()
    };
    simulate(&w, &mut car, 305, u);
    u.steer = 0.85;
    simulate(&w, &mut car, 26, u);
    u.hand = true;
    simulate(&w, &mut car, 28, u);
    assert_eq!(car.wheels[2].omega, 0.);
    assert!(car.wheels[0].omega > 1.);
    u.hand = false;
    u.steer = 0.;
    let mut peak = 0f32;
    for _ in 0..80 {
        car.step(&w, u);
        peak = peak.max(car.slide.abs().to_degrees());
    }
    assert!((10.0..58.0).contains(&peak), "drift angle {peak}");
    simulate(&w, &mut car, 400, Input::default());
    assert!(car.slide.abs() < 0.19, "angle {}", car.slide.to_degrees());
}
#[test]
fn collision_rejects_inward_velocity() {
    let mut w = World::new();
    w.obstacle(PLAZA, 2.);
    let mut c = Car::new(PLAZA + vec2(0., 7.), 0.);
    c.vel = vec2(0., -25.);
    simulate(&w, &mut c, 24, Input::default());
    assert!(c.pos.y >= PLAZA.y + 4.15 && c.vel.y > 0.);
}
#[test]
fn track_has_no_underwater_gaps() {
    let w = World::new();
    for (route,path) in w.paths.iter().take(19).enumerate() {
        for pos in path {
            let p = vec2(pos.x, pos.z);
            assert!(w.terrain(p) > 2.);
            assert!(w.road_distance(p) < 0.01);
            if dirt_route(route){assert!((w.terrain(p)-pos.y).abs()<0.13);}else{assert_eq!(w.terrain(p),pos.y);}
        }
    }
    assert_eq!(w.paths[0].first(), w.paths[0].last());
}
#[test]
fn fixed_clock_multitouch_and_pause() {
    let mut g = Game::new();
    g.set_control_preferences(veyra::ControlPreferences{wheel:false,..Default::default()});
    g.touch(32, 1352., 596., true);
    g.touch(21, 249., 615., true);
    g.advance(2. * DT);
    assert_eq!(g.input.gas, 1.);
    assert!(g.input.steer > 0.9);
    g.touch(21, 249., 615., false);
    g.advance(DT);
    assert_eq!(g.input.gas, 1.);
    assert_eq!(g.input.steer, 0.);
    g.suspend();
    let p = g.car.pos;
    g.advance(60.);
    assert_eq!(g.car.pos, p);
    g.pause();
    g.advance(DT);
    assert_eq!(g.input.gas, 0.);
    g.key(11, true);
    g.key(11, false);
    g.key(0, true);
    for _ in 0..60 {
        g.advance(1. / 30.);
    }
    let p = g.car.pos;
    g.key(11, true);
    g.key(11, false);
    g.key(0, true);
    for _ in 0..120 {
        g.advance(1. / 60.);
    }
    assert!(p.distance(g.car.pos) < 0.001, "{p:?} {:?}", g.car.pos);
}
#[test]
fn numerical_stress() {
    let w = World::new();
    let mut c = Car::new(PLAZA, 0.);
    for i in 0..30000 {
        let a = i as f32 * 0.007;
        c.step(
            &w,
            Input {
                steer: a.sin(),
                gas: if i % 600 > 200 { 1. } else { 0. },
                brake: if i % 600 < 80 { 1. } else { 0. },
                hand: i % 360 < 60,
                drift: i % 2000 < 1000,
            },
        );
        assert!(c.pos.is_finite() && c.speed() < 120. && c.spin.is_finite());
        assert!(c.wheels.iter().all(|w| w.omega.is_finite() && w.load >= 0.));
        if c.pos.abs().max_element() > 340. {
            c = Car::new(PLAZA, a);
        }
    }
}
#[test]
fn touch_map_travel_and_return() {
    let mut g = Game::new();
    let tap = |g: &mut Game, x: f32, y: f32| {
        g.touch(99, x, y, true);
        g.touch(99, x, y, false);
    };
    for (y, p) in [(195., START), (252., PLAZA), (309., vec2(-249., -154.)), (366., VILLAGE_PIN)] {
        tap(&mut g, 117., 114.);
        assert!(g.paused);
        tap(&mut g, 190., y);
        assert!(!g.paused && g.car.pos.distance(p) < 24.);
        assert!(g.world.road_distance(g.car.pos) < WIDTH && g.car.speed() == 0.);
    }
    tap(&mut g, 720., 683.);
    assert!(g.drift);
    tap(&mut g, 1366., 67.);
    assert!(g.paused);
    tap(&mut g, 720., 223.);
    assert!(!g.paused);
}

#[test]
fn weather_switch_by_touch_and_keyboard() {
    let mut g = Game::new();
    let tap = |game: &mut Game, x, y| {
        game.touch(7, x, y, true);
        game.touch(7, x, y, false);
    };
    assert!(!g.world.wet);
    tap(&mut g, 1366., 67.);
    assert!(g.paused);
    tap(&mut g, 720., 355.);
    assert!(g.paused && g.world.wet);
    tap(&mut g, 720., 223.);
    assert!(!g.paused && g.world.wet);
    g.key(13, true);
    g.key(13, false);
    assert!(!g.world.wet);
}
