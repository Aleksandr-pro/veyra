// Repeatable before/after probes. Distances in metres, speeds in m/s.
use glam::{vec2, Vec2};
use veyra::{physics::*, road::*, scenery, suspension::Suspension};
fn rolling(w: &World, p: Vec2, dir: Vec2, v: f32) -> Car {
    let mut c = Car::on_surface(w, p, heading(dir));
    c.vel = dir * v;
    for (i,wheel) in c.wheels.iter_mut().enumerate() {
        wheel.omega = v / wheel_radius(i);
    }
    c
}
fn main() {
    let w = World::new();
    for v in [1.5, 3., 5., -3.] {
        let mut c = rolling(&w, PLAZA, Vec2::NEG_Y, v);
        let mut len = 0.;
        let mut angle = 0.;
        for i in 0..180 {
            c.step(
                &w,
                Input {
                    steer: 1.,
                    ..Default::default()
                },
            );
            if i >= 60 {
                len += c.speed() * DT;
                angle += c.spin * DT;
            }
        }
        println!(
            "coasting from {v:.1}, turn radius {:.2}, yaw rate {:.2}, exit {:.2}",
            len / angle.abs(),
            angle,
            c.speed()
        );
    }
    for x in [0., 0.8, 1.15] {
        let mut world = World::new();
        world.obstacle(PLAZA + vec2(x, 0.), 0.26);
        let mut c = rolling(&world, PLAZA + vec2(0., 5.), Vec2::NEG_Y, 25.);
        for _ in 0..60 {
            c.step(&world, Input::default());
        }
        println!(
            "post offset {x:.2}, speed {:.2}, yaw {:.2}, spin {:.2}",
            c.speed(),
            c.yaw,
            c.spin
        );
    }
    let mut world = World::new();
    scenery::build(&mut world);
    let mut jumps = vec![];
    for path in &world.paths {
        for pair in path.windows(2).step_by(5) {
            let p = vec2(pair[0].x, pair[0].z);
            let delta = pair[1] - pair[0];
            let dir = right(vec2(delta.x, delta.z).normalize());
            for side in [-1., 1.] {
                let mut car = rolling(&world, p, dir * side, 30.);
                let mut peak = 0f32;
                let mut up = 0f32;
                let mut impact = 0f32;
                for _ in 0..210 {
                    car.step(&world, Input::default());
                    if world.terrain(car.pos) < 1. || car.pos.abs().max_element() > 381. {
                        break;
                    }
                    peak = peak.max(car.ride.height - Suspension::plane(car.ride.ground).x);
                    up = up.max(car.ride.velocity.x);
                    impact = impact.max(car.impact);
                }
                jumps.push((peak, up, impact, p, dir * side));
            }
        }
    }
    jumps.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!(
        "road exits {}, over 1m {}, over 3m {}, max upward speed {:.2}",
        jumps.len(),
        jumps.iter().filter(|a| a.0 > 1.).count(),
        jumps.iter().filter(|a| a.0 > 3.).count(),
        jumps.iter().map(|a| a.1).fold(0f32, f32::max)
    );
    for a in jumps.iter().take(4) {
        println!("{a:?}");
    }
}
