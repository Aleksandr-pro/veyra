use glam::{vec2, Vec2};
use veyra::{
    physics::{Car, Input},
    road::{World, PLAZA},
    suspension::Suspension,
};

#[test]
fn equilibrium_and_load_transfer() {
    let mut ride = Suspension::default();
    for _ in 0..300 {
        ride.step([2.; 4], Vec2::ZERO, 0.);
    }
    let static_n = veyra::physics::BLACK_PANTHER_MASS * 9.81;
    assert!((ride.loads.iter().sum::<f32>() - static_n).abs() < 0.1);
    assert!(ride.roll.abs() < 1e-5 && ride.pitch.abs() < 1e-5);
    let front = ride.loads[0] + ride.loads[1];
    assert!((front/static_n-0.42).abs()<0.004);
    for _ in 0..300 {
        ride.step([2.; 4], vec2(5., -6.), 0.);
    }
    assert!(ride.pitch < -0.01 && ride.roll > 0.01);
    assert!(ride.loads[0] + ride.loads[1] > front + 1000.);
    assert!(ride.loads[0] > ride.loads[1]);
    assert!((ride.loads.iter().sum::<f32>() - static_n).abs() < 5.);
}
#[test]
fn single_corner_bump_and_damping() {
    let mut ride = Suspension::default();
    ride.initialize([0.; 4]);
    ride.step([0.04, 0., 0., 0.], Vec2::ZERO, 0.);
    assert!(ride.loads[0] > ride.loads[1] * 2.);
    assert!(ride.wheel_bottom(0) > ride.wheel_bottom(1) + 0.035);
    for _ in 0..20 {
        ride.step([0.04, 0., 0., 0.], Vec2::ZERO, 0.);
    }
    assert!(ride.roll < -0.001);
    for _ in 0..240 {
        ride.step([0.; 4], Vec2::ZERO, 0.);
    }
    assert!(ride.height.abs() < 0.001 && ride.roll.abs() < 0.001 && ride.pitch.abs() < 0.001);
}
#[test]
fn free_fall_then_landing() {
    let mut ride = Suspension::default();
    ride.initialize([0.38; 4]);
    for _ in 0..10 {
        ride.step([0.; 4], Vec2::ZERO, 0.);
        assert_eq!(ride.loads, [0.; 4]);
    }
    assert!(ride.velocity.x < -0.8 && ride.wheel_bottom(2) > 0.);
    let mut peak = 0f32;
    for _ in 0..360 {
        ride.step([0.; 4], Vec2::ZERO, 0.);
        peak = peak.max(ride.loads.iter().sum::<f32>());
    }
    assert!(peak > 20000. && ride.height.abs() < 0.001 && ride.velocity.length() < 0.001);
}
#[test]
fn wet_stopping_distance() {
    let run = |wet| {
        let mut w = World::new();
        w.wet = wet;
        let mut car = Car::on_surface(&w, PLAZA + vec2(0., 23.), 0.);
        car.vel.y = -20.;
        for (i,wheel) in car.wheels.iter_mut().enumerate() {
            wheel.omega = 20. / veyra::physics::wheel_radius(i);
        }
        for _ in 0..720 {
            car.step(
                &w,
                Input {
                    brake: 1.,
                    ..Input::default()
                },
            );
            if car.speed() < 0.25 {
                return car.distance;
            }
        }
        panic!("vehicle never stopped")
    };
    let dry = run(false);
    let wet = run(true);
    eprintln!("72 km/h braking: {dry:.2} m dry, {wet:.2} m wet");
    assert!(dry > 12. && dry < 30. && wet > 1.12 * dry && wet < 40.);
}
