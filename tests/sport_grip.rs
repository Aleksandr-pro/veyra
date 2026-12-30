// Full-pedal Sport regression. The previous tests mostly held a steady speed
// with 65–70% steering, missing the common mobile gas + full-lock input.
#[allow(dead_code)]
#[path = "support/maneuvers.rs"]
mod maneuvers;

use veyra::{physics::{Input, DT}, road::{World, forward, right}, terrain::{Surface,Relief}, ControlPreferences, Game};

#[test]
fn full_pedal_sport_turns_do_not_become_drifts() {
    for wet in [false, true] {
        let world = World::flat_test_track(wet);
        for speed in [25., 40., 60., 90., 120., 160.] {
            for direction in [-1., 1.] {
                let mut car = maneuvers::rolling(&world, speed, true);
                let (mut peak, mut g, mut yaw, mut rear_peak) = (0f32, 0f32, 0f32, 0f32);
                for i in 0..600 {
                    car.step(&world, Input {
                        gas: if i < 420 { 1. } else { 0. },
                        steer: if (60..420).contains(&i) { direction } else { 0. },
                        ..Input::default()
                    });
                    assert!(car.pos.is_finite() && car.impact < 0.001);
                    if (60..420).contains(&i) {
                        peak = peak.max(car.slide.abs().to_degrees());
                        rear_peak = rear_peak.max(car.rear_slip_angle().abs().to_degrees());
                        g = g.max(car.accel.x.abs() / 9.81);
                        yaw += car.spin * direction * DT;
                    }
                }
                eprintln!("Sport {speed} km/h wet={wet} steer={direction}: peak CG {peak:.2}°, rear {rear_peak:.2}°, lateral {g:.2}g, yaw {yaw:.2} rad");
                assert!(peak < 5.2, "sustained CG slip {peak}");
                assert!(rear_peak < 12., "rear tire breakaway {rear_peak}");
                assert!(g > if wet { 0.5 } else { 0.65 });
                assert!(g < 1.16 && yaw > 0.45, "corner was not actually taken");
                assert!(car.slide.abs().to_degrees() < 1.0);
                assert!(car.speed() * 3.6 > speed, "not merely braking the car");
            }
        }
    }
}

#[test]
fn crawling_yaw_does_not_equal_rear_tire_slide() {
    let world = World::flat_test_track(false);
    let mut car = maneuvers::rolling(&world, 10., true);
    // Kinematically valid rolling about the rear-wheel center.
    car.steer = 0.48;
    car.spin = car.speed() * car.steer.tan() / 2.72;
    let f = forward(car.yaw);
    car.vel += right(f) * car.spin * 1.14;
    assert!(car.vel.dot(right(f)).atan2(car.vel.dot(f)).to_degrees() > 10.);
    assert!(car.rear_slip_angle().abs() < 1e-5);
}

#[test]
fn real_mobile_buttons_use_the_same_sport_grip() {
    let mut game = Game::new();
    game.world = World::flat_test_track(false);
    game.car = maneuvers::rolling(&game.world,60.,true);
    game.set_control_preferences(ControlPreferences{wheel:false,..Default::default()});
    // Actual Android touch entry: gas + right arrow simultaneously.
    game.touch(10, 1352.,596.,true);
    let mut peak=0f32;
    for i in 0..600 {
        if i==60 {game.touch(11,249.,615.,true);}
        if i==420 {game.touch(11,249.,615.,false);game.touch(10,1352.,596.,false);}
        game.advance(DT);
        if (60..420).contains(&i) {assert!(game.input.gas>0.99 && game.input.steer>0.99);peak=peak.max(game.car.slide.abs().to_degrees());}
    }
    assert!(!game.drift && peak<5.2);
}

#[test]
fn powered_reversal_and_loose_surface_remain_controllable() {
    for wet in [false,true] {
        for soil in [false,true] {
            let surface=if soil {
                Surface::soil(1.,0.,Relief{loose:0.72,moisture:0.75,..Default::default()},wet)
            } else {Surface::default()};
            let w=World::flat_test_surface(wet,surface);
            for speed in [30.,60.,90.]{
                let mut c=maneuvers::rolling(&w,speed,true);
                let(mut peak,mut rear,mut positive,mut negative)=(0f32,0f32,0f32,0f32);
                for i in 0..420 {
                    let steer=if i<60 {0.}else if i<160 {1.}else if i<260 {-1.}else{0.};
                    c.step(&w,Input{gas:if i<260{1.}else{0.},steer,..Default::default()});
                    peak=peak.max(c.slide.abs().to_degrees());
                    rear=rear.max(c.rear_slip_angle().abs().to_degrees());
                    positive=positive.max(c.spin);
                    negative=negative.min(c.spin);
                }
                eprintln!("reversal wet={wet} soil={soil} start={speed}: peak CG {peak:.2}°, rear {rear:.2}°, signs {positive:.2}/{negative:.2}");
                assert!(peak<if soil{12.}else{7.});
                assert!(rear<if soil{16.}else{12.});
                assert!(positive>0.12&&negative< -0.12);
                assert!(c.slide.abs().to_degrees()<2.);
            }
        }
    }
}

#[test]
fn full_lock_coast_stays_on_the_rolling_contact_line() {
    for wet in [false,true] {
        let w=World::flat_test_track(wet);
        for speed in [25.,40.,60.,90.,120.,160.] {
            let mut c=maneuvers::rolling(&w,speed,true);
            let(mut rear,mut yaw)=(0f32,0f32);
            for _ in 0..360 {
                c.step(&w,Input{steer:1.,..Default::default()});
                rear=rear.max(c.rear_slip_angle().abs().to_degrees());
                yaw+=c.spin*DT;
            }
            eprintln!("coast wet={wet} start={speed}: rear {rear:.2}°, yaw {yaw:.2}");
            assert!(rear<10. && yaw>0.35);
        }
    }
}
