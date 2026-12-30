use veyra::{physics::DT, ControlPreferences, Game};
const CX: f32 = 178.;
const CY: f32 = 576.;
fn tap(g: &mut Game, id: i32, x: f32, y: f32) {
    g.touch(id, x, y, true);
    g.touch(id, x, y, false);
}
fn tick(g: &mut Game) {
    g.advance(DT);
}
#[test]
fn wheel_hub_and_rim_follow_thumb_without_snap() {
    let mut g = Game::new();
    assert_eq!(g.control_preferences(), ControlPreferences::default());
    g.touch(1, CX, CY, true);
    tick(&mut g);
    assert_eq!(g.input.steer, 0.);
    g.touch_move(1, CX + 52., CY);
    tick(&mut g);
    assert!((g.input.steer - 0.5).abs() < 0.001);
    g.touch_move(1, CX + 104., CY);
    tick(&mut g);
    assert_eq!(g.input.steer, 1.);
    // Second wheel finger does not steal the first one's captured control.
    g.touch(2, CX, CY, true);
    g.touch_move(2, CX - 95., CY);
    tick(&mut g);
    assert_eq!(g.input.steer, 1.);
    g.touch(1, CX + 104., CY, false);
    tick(&mut g);
    assert_eq!(g.input.steer, 0.);
    g.touch(2, CX, CY, false);
    // Begin at the right rim without a command jump; turn from top clockwise.
    g.touch(3, CX, CY - 104., true);
    tick(&mut g);
    assert_eq!(g.input.steer, 0.);
    g.touch_move(3, CX + 104., CY);
    tick(&mut g);
    assert!((g.input.steer - 0.748).abs() < 0.01);
    // Crossing the centre must not suddenly throw the wheel to opposite lock.
    let before = g.input.steer;
    g.touch_move(3, CX - 104., CY);
    tick(&mut g);
    assert!((g.input.steer - before).abs() < 0.001);
    // Release must work even if an OEM supplied NaN coordinates.
    g.touch(3, f32::NAN, f32::NAN, false);
    tick(&mut g);
    assert_eq!(g.input.steer, 0.);
}
#[test]
fn analog_pedals_simultaneous_steering_and_cancellation() {
    let mut g = Game::new();
    g.touch(1, CX, CY, true);
    g.touch_move(1, CX - 52., CY);
    g.touch(2, 1349., 577., true);
    g.touch_move(2, 1349., 640.);
    g.touch(3, 1209., 610., true);
    g.touch_move(3, 1209., 659.5);
    tick(&mut g);
    assert!((g.input.steer + 0.5).abs() < 0.001);
    assert!((g.input.gas - 0.5).abs() < 0.001);
    assert!((g.input.brake - 0.5).abs() < 0.001);
    // Full braking in assisted profile takes priority.
    g.touch_move(3, 1209., 610.);
    tick(&mut g);
    assert_eq!(g.input.brake, 1.);
    assert!(g.input.gas < 0.001);
    g.touch(3, 1209., 610., false);
    tick(&mut g);
    assert!((g.input.gas - 0.5).abs() < 0.001);
    g.touch_move(2, 1349., 577.);
    tick(&mut g);
    assert_eq!(g.input.gas, 1.);
    g.touch_move(2, 1349., 703.);
    tick(&mut g);
    assert_eq!(g.input.gas, 0.);
    // Suspend/reopen with old fingers still moving: no accidental gas or turn.
    g.suspend();
    g.pause();
    g.touch_move(2, 1349., 577.);
    g.touch_move(1, CX + 104., CY);
    tick(&mut g);
    assert_eq!(g.input.gas, 0.);
    assert_eq!(g.input.steer, 0.);
    g.touch(4, 1349., 577., true);
    tick(&mut g);
    assert_eq!(g.input.gas, 1.);
    g.cancel_input();
    tick(&mut g);
    assert_eq!(g.input.gas, 0.);
}
#[test]
fn settings_segments_and_legacy_arrows_work() {
    let mut g = Game::new();
    g.pause();
    tap(&mut g, 90, 1250., 80.);
    tap(&mut g, 91, 556., 270.); // second steering style
    tap(&mut g, 92, 556., 386.); // second assistance mode
    tap(&mut g, 93, 600., 502.); // sharp sensitivity
    assert_eq!(
        g.control_preferences(),
        ControlPreferences {
            wheel: false,
            assisted: false,
            sensitivity: 2
        }
    );
    tap(&mut g, 94, 1300., 668.);
    assert!(g.paused);
    tap(&mut g, 95, 260., 286.);
    assert!(!g.paused);
    g.touch(7, 249., 604., true);
    tick(&mut g);
    assert_eq!(g.input.steer, 1.);
    g.touch(8, 107., 604., true);
    tick(&mut g);
    assert_eq!(g.input.steer, 0.); // opposing arrow fingers neutralize
    g.touch(7, 249., 604., false);
    tick(&mut g);
    assert_eq!(g.input.steer, -1.);
    g.touch(8, 107., 604., false);
    // In Simulation, separate gas and brake channels can be held together.
    g.touch(9, 1349., 577., true);
    g.touch(10, 1209., 610., true);
    tick(&mut g);
    assert_eq!((g.input.gas, g.input.brake), (1., 1.));
}
#[test]
fn same_touch_commands_are_fixed_step_at_30_and_60_fps() {
    let run = |fps: u32| {
        let mut g = Game::new();
        g.touch(1, CX, CY, true);
        g.touch_move(1, CX + 15., CY);
        g.touch(2, 1349., 577., true);
        g.touch_move(2, 1349., 577. + 50.);
        for _ in 0..fps {
            g.advance(1. / fps as f32);
        }
        (g.car.pos, g.car.speed(), g.car.steer)
    };
    let a = run(30);
    let b = run(60);
    assert!((a.0 - b.0).length() < 0.003);
    assert!((a.1 - b.1).abs() < 0.003);
    assert!((a.2 - b.2).abs() < 0.001);
}

#[test]
fn update_button_is_one_shot_and_only_in_pause_menu() {
    let mut g=Game::new();
    tap(&mut g, 71, 120.,80.);
    assert!(!g.take_update_request());
    // close map if the first tap hit minimap; enter normal pause menu.
    if g.paused { g.pause(); }
    g.pause();
    assert!(g.paused);
    tap(&mut g,72,1078.,80.);
    assert!(g.take_update_request());
    assert!(!g.take_update_request());
    assert!(g.paused);
    assert_eq!(g.input.gas,0.);
}
