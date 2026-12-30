//! Headless, deterministic performance reference for VEYRA's vehicle model.
//! Run: cargo run --locked --release --example black_panther_bench [-- --stock]
//!
//! This is the physics simulation, not measured performance of a real car.
//! Unlimited perfectly level asphalt, no obstacles or wind, no slope or
//! artificial repositioning. DT=1/120 s. Distances follow the actual simulated
//! CoM path, times at speed thresholds are linearly interpolated between steps.
//! Dry/wet select the exact game's surface grip, not a laboratory tyre compound.
use glam::Vec2;
use std::fmt::Write as _;
use veyra::{
    physics::{engine_torque_nm, wheel_radius, Car, Input, DT},
    road::{forward, right, wrap, World},
};

const STOP: f32 = 0.15; // m/s; stop before the brake-to-reverse switch engages.
const KPH: f32 = 3.6;
const G: f32 = 9.81;
const LONG_RUN: usize = 180 * 120;

#[derive(Clone)]
struct Probe {
    path: f64,
    prev_pos: Vec2,
    start_pos: Vec2,
    max_cross_track: f32,
    peak_slip: [f32; 4],
    peak_launch_slip: [f32; 4],
    max_abs_slide: f32,
    max_spin: f32,
    max_decel: f32,
    peak_lat: f32,
    peak_load: f32,
    min_load: f32,
    airborne_steps: usize,
    max_steer: f32,
    max_speed: f32,
}
impl Probe {
    fn new(car: &Car) -> Self {
        Self {
            path: 0.,
            prev_pos: car.pos,
            start_pos: car.pos,
            max_cross_track: 0.,
            peak_slip: [0.; 4],
            peak_launch_slip: [0.; 4],
            max_abs_slide: 0.,
            max_spin: 0.,
            max_decel: 0.,
            peak_lat: 0.,
            peak_load: 0.,
            min_load: f32::INFINITY,
            airborne_steps: 0,
            max_steer: 0.,
            max_speed: car.speed(),
        }
    }
    fn tick(&mut self, car: &Car) {
        assert!(
            car.pos.is_finite()
                && car.vel.is_finite()
                && car.accel.is_finite()
                && car.yaw.is_finite()
                && car.spin.is_finite()
                && car.rpm.is_finite()
                && car.ride.height.is_finite()
                && car.ride.loads.iter().all(|x| x.is_finite() && *x >= 0.),
            "nonfinite or unphysical state at distance {:.2}m",
            self.path
        );
        // An empty benchmark world cannot generate real collisions.
        assert!(car.impact <= 0.0001, "test fixture unexpectedly collided");
        self.path += car.pos.distance(self.prev_pos) as f64;
        self.prev_pos = car.pos;
        self.max_cross_track = self.max_cross_track.max((car.pos.x - self.start_pos.x).abs());
        self.max_abs_slide = self.max_abs_slide.max(car.slide.abs());
        self.max_spin = self.max_spin.max(car.spin.abs());
        self.max_decel = self.max_decel.max(-car.accel.y);
        self.peak_lat = self.peak_lat.max(car.accel.x.abs());
        self.max_steer = self.max_steer.max(car.steer.abs());
        self.max_speed = self.max_speed.max(car.speed());
        for (i, wheel) in car.wheels.iter().enumerate() {
            assert!(wheel.slip.is_finite() && wheel.omega.is_finite());
            self.peak_slip[i] = self.peak_slip[i].max(wheel.slip.abs());
            // Excludes near-standstill denominator effects; launch slip is
            // measured just from 5–100 km/h and only positive driven slip.
            if (5. ..=100.).contains(&(car.speed() * KPH)) {
                self.peak_launch_slip[i] = self.peak_launch_slip[i].max(wheel.slip.max(0.));
            }
            self.peak_load = self.peak_load.max(car.ride.loads[i]);
            self.min_load = self.min_load.min(car.ride.loads[i]);
        }
        self.airborne_steps += (car.ride.loads.iter().sum::<f32>() < 1.) as usize;
    }
    fn axle_peaks(s: &[f32; 4]) -> (f32, f32) {
        (s[0].max(s[1]), s[2].max(s[3]))
    }
}

fn setup(w: &World, speed: f32, stock: bool) -> Car {
    let mut car = Car::on_surface(w, Vec2::ZERO, 0.);
    car.set_stock_reference(stock);
    // Let the sprung mass settle on the flat surface at rest. No brake/gas,
    // pre-launch RPM build-up or velocity injection during acceleration.
    for _ in 0..240 {
        car.step(w, Input::default());
    }
    if speed > 0. {
        // Stopping/handling have explicitly controlled rolling entries, not
        // a separate acceleration prelude. Third gear is a plausible rolling
        // entry at 100km/h; subsequent shifts are the normal game gearbox.
        car.vel = Vec2::NEG_Y * speed;
        car.gear = if speed > 20. { 2 } else if speed > 10. { 1 } else { 0 };
        car.rpm = if speed > 20. { 4350. } else if speed > 10. { 3400. } else { 1600. };
        for (i, wheel) in car.wheels.iter_mut().enumerate() {
            wheel.omega = speed / wheel_radius(i);
        }
    }
    car
}

fn verify_track(w: &World) {
    let h = w.terrain(Vec2::ZERO);
    for p in [
        Vec2::ZERO,
        Vec2::new(40., -180.),
        Vec2::new(-300., 800.),
        Vec2::new(10_000., -22_000.),
    ] {
        assert!((w.terrain(p) - h).abs() < 0.00001 && (w.ground(p) - h).abs() < 0.00001);
        assert!(w.road_distance(p) < 0.01 && w.micro_surface(p, 0.).abs() < 0.00001);
        assert!(w.nearby(p).is_empty());
    }
}

fn crossed(old: f32, next: f32, threshold: f32) -> f64 {
    ((threshold - old) / (next - old)).clamp(0., 1.) as f64
}
fn fmt_t(seconds: Option<f64>) -> String {
    seconds.map_or_else(|| "NR".into(), |s| format!("{s:.3}"))
}

fn acceleration(w: &World, stock: bool) -> String {
    let mut c = setup(w, 0., stock);
    let mut p = Probe::new(&c);
    let targets = [50. / KPH, 100. / KPH, 160. / KPH, 200. / KPH, 300. / KPH];
    let mut times = [None; 5];
    let mut terminal_min = f32::INFINITY;
    let mut terminal_max = 0f32;
    let mut terminal_mean = 0f64;
    let mut terminal_count = 0usize;
    let mut terminal_first = 0.;
    let mut launch_front = 0f64;
    let mut launch_rear = 0f64;
    let mut launch_ticks = 0usize;
    let mut launch_front_share = 0f64;
    let mut peak_boost = 0_f32;
    let mut boost_launch_mean = 0_f64;
    let mut output = String::new();
    let mut gear_changes = 0usize;
    let mut max_rpm = c.rpm;
    let mut shift_list = String::new();
    for i in 0..LONG_RUN {
        let old = c.speed();
        let previous_gear = c.gear;
        c.step(w, Input { gas: 1., ..Default::default() });
        p.tick(&c);
        let now = c.speed();
        max_rpm = max_rpm.max(c.rpm);
        peak_boost = peak_boost.max(c.boost);
        if previous_gear != c.gear {
            gear_changes += 1;
            if gear_changes <= 12 {
                write!(shift_list, "{}>{}@{:.1}km/h,{:.2}s ", previous_gear + 1,
                    c.gear + 1, now * KPH, (i + 1) as f32 * DT).unwrap();
            }
        }
        for (j, target) in targets.into_iter().enumerate() {
            if times[j].is_none() && old < target && now >= target {
                times[j] = Some((i as f64 + crossed(old, now, target)) * DT as f64);
            }
        }
        if (5. ..=100.).contains(&(now * KPH)) {
            launch_front += ((c.wheels[0].slip.max(0.) + c.wheels[1].slip.max(0.)) * 0.5) as f64;
            launch_rear += ((c.wheels[2].slip.max(0.) + c.wheels[3].slip.max(0.)) * 0.5) as f64;
            launch_ticks += 1;
            launch_front_share += c.front_share as f64;
            boost_launch_mean += c.boost as f64;
        }
        if i >= LONG_RUN - 10 * 120 {
            if terminal_count == 0 {
                terminal_first = now;
            }
            terminal_min = terminal_min.min(now);
            terminal_max = terminal_max.max(now);
            terminal_mean += now as f64;
            terminal_count += 1;
        }
    }
    let average = (terminal_mean / terminal_count as f64) * KPH as f64;
    let range = (terminal_max - terminal_min) * KPH;
    let drift = (c.speed() - terminal_first) * KPH;
    let stable = range < 1.0 && drift.abs() < 0.5;
    let (f, r) = Probe::axle_peaks(&p.peak_launch_slip);
    let n = launch_ticks.max(1) as f64;
    writeln!(
        output,
        "ACCEL 0-50={}s 0-100={}s 0-160={}s 0-200={}s 100-200={}s 0-300={}s",
        fmt_t(times[0]), fmt_t(times[1]), fmt_t(times[2]), fmt_t(times[3]),
        fmt_t(times[1].zip(times[3]).map(|(first, second)| second - first)), fmt_t(times[4])
    ).unwrap();
    writeln!(output, "SHIFT changes={gear_changes} peak_rpm={max_rpm:.0} first_12=[{}]",
        shift_list.trim()).unwrap();
    writeln!(
        output,
        "TOP observed={:.2}km/h last10s_mean={average:.2}km/h range={range:.3}km/h last10s_change={drift:+.3}km/h stable={} gear={} rpm={:.0} distance={:.1}m",
        p.max_speed * KPH, stable, c.gear + 1, c.rpm, p.path
    ).unwrap();
    writeln!(
        output,
        "LAUNCH 5-100km/h positive_slip mean_front={:.3} mean_rear={:.3} peak_front={f:.3} peak_rear={r:.3} mean_requested_front_shaft_share={:.3} mean_normalized_boost={:.3} max_normalized_boost={peak_boost:.3} max_cross_track={:.3}m max_slide={:.2}deg complete_airborne_steps={}",
        launch_front / n, launch_rear / n, launch_front_share / n, boost_launch_mean / n,
        p.max_cross_track, p.max_abs_slide.to_degrees(), p.airborne_steps
    ).unwrap();
    output
}

fn brake(w: &World, stock: bool, steer: f32) -> String {
    let mut c = setup(w, 100. / KPH, stock);
    let mut p = Probe::new(&c);
    let initial = c.pos;
    let mut result = None;
    let mut hi_brake_slip = [0_f32; 4];
    let mut lock_steps = [0_usize; 4];
    let mut lock_samples = 0usize;
    let mut max_front_load_share = 0_f32;
    for i in 0..15 * 120 {
        let before = c.speed();
        let prior_path = p.path;
        let prior_pos = c.pos;
        c.step(w, Input { brake: 1., steer, ..Default::default() });
        p.tick(&c);
        // At walking speed a 100% slip reading simply means the wheel has
        // stopped. Diagnose genuine high-speed lock separately above 20km/h.
        if before * KPH > 20. {
            for (j, wheel) in c.wheels.iter().enumerate() {
                hi_brake_slip[j] = hi_brake_slip[j].max((-wheel.slip).max(0.));
                lock_steps[j] += (wheel.slip < -0.80) as usize;
            }
            lock_samples += 1;
        }
        let normal = c.ride.loads.iter().sum::<f32>();
        if normal > 1. {
            max_front_load_share = max_front_load_share.max((c.ride.loads[0] + c.ride.loads[1]) / normal);
        }
        if c.speed() <= STOP {
            let fraction = crossed(before, c.speed(), STOP);
            let stop = prior_pos.lerp(c.pos, fraction as f32);
            result = Some(((i as f64 + fraction) * DT as f64,
                prior_path + (p.path - prior_path) * fraction, stop));
            break;
        }
    }
    let (f, r) = Probe::axle_peaks(&p.peak_slip);
    if let Some((time, path, stop)) = result {
        let mean_g = ((100. / KPH).powi(2) / (2. * path as f32 * G)).max(0.);
        let delta = stop - initial;
        let (high_front, high_rear) = Probe::axle_peaks(&hi_brake_slip);
        let denominator = (2 * lock_samples).max(1) as f32;
        let front_lock = (lock_steps[0] + lock_steps[1]) as f32 / denominator * 100.;
        let rear_lock = (lock_steps[2] + lock_steps[3]) as f32 / denominator * 100.;
        format!(
            "BRAKE steer={steer:+.2} 100-to-0.54km/h path={path:.2}m forward={:.2}m lateral={:+.2}m time={time:.3}s equivalent_decel={mean_g:.3}g peak_decel={:.3}g peak_lat={:.3}g max_slide={:.2}deg max_yaw_rate={:.2}deg/s peak_abs_slip_front={f:.3} rear={r:.3} airborne_steps={}\nABS >20km/h peak_braking_slip_front={high_front:.3} rear={high_rear:.3} lock_fraction_front={front_lock:.2}% rear={rear_lock:.2}% max_front_normal_load_share={max_front_load_share:.3}\n",
            -delta.y, delta.x, p.max_decel / G, p.peak_lat / G,
            p.max_abs_slide.to_degrees(), p.max_spin.to_degrees(), p.airborne_steps
        )
    } else {
        format!("BRAKE steer={steer:+.2} not stopped within 15s, final={:.3}km/h path={:.2}m\n", c.speed() * KPH, p.path)
    }
}

fn turning(w: &World, stock: bool, kph: f32, steer: f32, holding: bool) -> String {
    let target = kph / KPH;
    let mut c = setup(w, target, stock);
    let mut p = Probe::new(&c);
    let mut path_window = 0f64;
    let mut velocity_heading = 0f64;
    let mut body_heading = 0f64;
    let mut avg_speed = 0f64;
    let mut samples = 0usize;
    let mut prev_dir = c.vel;
    let mut prev_yaw = c.yaw;
    let mut gas_trim = 0.;
    let mut yaw_dev = 0.;
    // Constant steering input. Small PI throttle maintains approximately
    // target speed in the 'hold' tests; it acts through the normal gas pedal.
    // Coasting test uses zero throttle, useful at parking speeds.
    const SECS: usize = 5;
    for i in 0..SECS * 120 {
        let error = target - c.speed();
        if holding {
            gas_trim = (gas_trim + error * DT * 0.085_f32).clamp(0., 0.55);
        }
        let gas = if holding { (gas_trim + error * 0.28).clamp(0., 0.85) } else { 0. };
        let before = p.path;
        c.step(w, Input { gas, steer, ..Default::default() });
        p.tick(&c);
        if i > 120 && c.speed() > 0.5 && prev_dir.length() > 0.5 {
            path_window += p.path - before;
            velocity_heading += (prev_dir.perp_dot(c.vel).atan2(prev_dir.dot(c.vel))) as f64;
            body_heading += wrap(c.yaw - prev_yaw) as f64;
            avg_speed += c.speed() as f64;
            samples += 1;
        }
        yaw_dev = f32::max(yaw_dev, c.vel.dot(right(forward(c.yaw))).abs());
        prev_dir = c.vel;
        prev_yaw = c.yaw;
    }
    let radius = if velocity_heading.abs() > 0.01 { path_window / velocity_heading.abs() } else { f64::INFINITY };
    let speed = (avg_speed / samples.max(1) as f64) * KPH as f64;
    let secs = samples as f64 * DT as f64;
    let (front, rear) = Probe::axle_peaks(&p.peak_slip);
    format!(
        "TURN entry={kph:.1}km/h steer={steer:+.2} mode={} steady_window_avg_speed={speed:.2}km/h path_radius={radius:.2}m avg_body_yaw_rate={:+.2}deg/s max_steer={:.2}deg peak_lat={:.3}g max_slide={:.2}deg max_side_speed={yaw_dev:.2}m/s peak_abs_slip_front={front:.3} rear={rear:.3} airborne_steps={}\n",
        if holding { "speed-hold" } else { "coast" },
        (body_heading / secs.max(0.00001)).to_degrees(), p.max_steer.to_degrees(),
        p.peak_lat / G, p.max_abs_slide.to_degrees(), p.airborne_steps
    )
}

fn main() {
    let mut stock = false;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--stock" => stock = true,
            "--help" | "-h" => {
                println!("cargo run --locked --release --example black_panther_bench [-- --stock]");
                return;
            }
            _ => panic!("Unknown flag {arg}"),
        }
    }
    println!(
        "VEYRA {} model={} (SIMULATION only, not measured Lamborghini performance)",
        env!("CARGO_PKG_VERSION"), if stock { "stock-reference" } else { "default" }
    );
    // The configured crankshaft curve is sampled separately from the
    // trajectory. 1 metric hp = 0.73549875 kW; this is the *model's*
    // prescribed nominal output, not a dynamometer or wheel-power result.
    let mut peak_power = (0_f32, 0_u32);
    let mut peak_torque = (0_f32, 0_u32);
    for rpm in 930..=8500 {
        let torque = engine_torque_nm(rpm as f32, if stock { 0. } else { 1. });
        let kw = torque * rpm as f32 * std::f32::consts::TAU / 60_000.;
        if kw > peak_power.0 { peak_power = (kw, rpm); }
        if torque > peak_torque.0 { peak_torque = (torque, rpm); }
    }
    println!("DECLARED crank_curve_peak={:.2}kW ({:.2} metric hp) @{}rpm peak_torque={:.2}Nm @{}rpm",
        peak_power.0, peak_power.0 / 0.73549875, peak_power.1, peak_torque.0, peak_torque.1);
    println!("Fixture: unlimited level asphalt, empty world, DT=1/120s; speed samples interpolated; brake stop threshold 0.15m/s; no launch preload, no edits to trajectory. NR=not reached over 180s.");
    for wet in [false, true] {
        let w = World::flat_test_track(wet);
        verify_track(&w);
        println!("\n=== {} asphalt ===", if wet { "WET" } else { "DRY" });
        print!("{}", acceleration(&w, stock));
        print!("{}", brake(&w, stock, 0.));
        print!("{}", brake(&w, stock, 0.60));
        print!("{}", turning(&w, stock, 10., 1., true));
        print!("{}", turning(&w, stock, 30., 1., true));
        print!("{}", turning(&w, stock, 70., 0.65, true));
        print!("{}", turning(&w, stock, 100., 0.60, true));
        print!("{}", turning(&w, stock, 10., 1., false));
    }
}
