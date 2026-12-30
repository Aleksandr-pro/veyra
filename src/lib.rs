pub mod coupe;
mod huracan;
mod effects;
mod feedback;
mod foliage;
mod gl;
mod hud;
mod materials;
pub mod mesh;
pub mod physics;
mod render;
pub mod road;
pub mod scenery;
mod sea;
pub mod suspension;
pub use render::Renderer;
#[cfg(target_os = "android")]
mod android;
pub mod sound;
#[cfg(target_arch = "wasm32")]
mod web;
use glam::{vec2, Vec2};
use physics::{Car, Input, DT};
use road::*;
use std::f32::consts::TAU;
#[derive(Clone, Copy)]
enum Action {
    Steer,
    Gas,
    Brake,
    Hand,
    Look,
    Button,
}
#[derive(Clone, Copy)]
struct Touch {
    id: i32,
    p: Vec2,
    kind: Action,
}

const PINS: [Vec2; 3] = [START, PLAZA, Vec2::new(-249., -154.)];
pub struct Game {
    map_open: bool,
    pub world: World,
    pub car: Car,
    first_map: Option<scenery::MapMesh>,
    pub input: Input,
    keys: u32,
    touches: Vec<Touch>,
    layout: Vec2,
    unit: f32,
    acc: f32,
    view_yaw: f32,
    view_pitch: f32,
    orbit: f32,
    look_up: f32,
    camera: i32,
    motion: feedback::Motion,
    vibration: bool,
    pub paused: bool,
    clock: f32,
    quality: i32,
    scale: f32,
    pub drift: bool,
    combo: f32,
    best: f32,
    grace: f32,
    angle: f32,
    effects: effects::Effects,
    hud: hud::Hud,
    audio: sound::Audio,
    muted: bool,
    fps: f32,
    perf_time: f32,
    perf_n: u32,
    slow: u32,
    fast: u32,
    stats: bool,
}
impl Default for Game {
    fn default() -> Self {
        Self::new()
    }
}
impl Game {
    pub fn new() -> Self {
        let mut world = World::new();
        let first_map = Some(scenery::build(&mut world));
        let (p, yaw) = world.start();
        let car = Car::on_surface(&world, p, yaw);
        let view_pitch = car.ride.pitch.atan();
        Self {
            car,
            world,
            first_map,
            input: Input::default(),
            map_open: false,
            keys: 0,
            touches: Vec::with_capacity(10),
            layout: vec2(1440., 720.),
            unit: 1.,
            acc: 0.,
            view_yaw: yaw,
            view_pitch,
            orbit: 0.,
            look_up: 0.,
            camera: 0,
            motion: feedback::Motion::default(),
            vibration: true,
            paused: false,
            clock: 0.,
            quality: 1,
            scale: 1.,
            drift: false,
            combo: 0.,
            grace: 0.,
            best: 0.,
            angle: 0.,
            effects: effects::Effects::default(),
            hud: hud::Hud::default(),
            audio: sound::Audio::new(),
            muted: false,
            fps: 0.,
            perf_time: 0.,
            perf_n: 0,
            slow: 0,
            fast: 0,
            stats: false,
        }
    }
    fn reset(&mut self, destination: i32) {
        let (p, yaw) = match destination {
            1 => self.world.start(),
            2 => (PLAZA + vec2(-22., 0.), 0.),
            3 => {
                let q = self.world.nearest(vec2(-249., -154.));
                (q.pos, heading(q.dir))
            }
            _ => {
                let q = self.world.nearest(self.car.pos);
                (
                    q.pos + right(q.dir) * 2.6,
                    heading(q.dir)
                        + if q.dir.dot(forward(self.car.yaw)) < 0. {
                            TAU * 0.5
                        } else {
                            0.
                        },
                )
            }
        };
        self.cancel_input();
        self.car = Car::on_surface(&self.world, p, yaw);
        self.view_yaw = yaw;
        self.view_pitch = self.car.ride.pitch.atan();
        self.orbit = 0.;
        self.look_up = 0.;
        self.combo = 0.;
        self.angle = 0.;
        self.effects = effects::Effects::default();
        self.motion = feedback::Motion::default();
        self.map_open = false;
        self.paused = false;
    }
    pub fn suspend(&mut self) {
        self.cancel_input();
        self.audio.quiet();
        self.motion.pulse = 0;
        self.map_open = false;
        self.paused = true;
        self.acc = 0.;
    }
    pub fn pause(&mut self) {
        if self.paused {
            self.map_open = false;
            self.paused = false;
            self.cancel_input()
        } else {
            self.suspend()
        }
    }
    pub fn cancel_input(&mut self) {
        self.touches.clear();
        self.keys = 0;
        self.input = Input::default();
    }
    fn cycle_camera(&mut self) {
        self.camera = (self.camera + 1) % 4;
        self.orbit = 0.;
        self.look_up = 0.;
        self.motion.reset_boom();
    }
    pub fn key(&mut self, id: u32, down: bool) {
        if id >= 31 {
            return;
        }
        if !down {
            self.keys &= !(1 << id);
            return;
        }
        if self.keys & (1 << id) != 0 {
            return;
        }
        match id {
            5 => self.pause(),
            6 => self.cycle_camera(),
            7 => self.reset(0),
            8 => self.drift = !self.drift,
            9 => self.stats = !self.stats,
            10 => self.muted = !self.muted,
            11 => self.reset(2),
            13 => self.world.wet = !self.world.wet,
            12 => {
                if self.map_open {
                    self.pause()
                } else {
                    self.suspend();
                    self.map_open = true;
                }
            }
            _ => (),
        }
        self.keys |= 1 << id;
    }
    pub fn touch(&mut self, id: i32, x: f32, y: f32, down: bool) {
        let p = vec2(x, y) / self.unit;
        if let Some(i) = self.touches.iter().position(|t| t.id == id) {
            if !down {
                self.touches.swap_remove(i);
            } else {
                if matches!(self.touches[i].kind, Action::Look) {
                    self.look_up =
                        (self.look_up + (p.y - self.touches[i].p.y) * 0.00185).clamp(-0.23, 0.46);
                    self.orbit = wrap(self.orbit + (p.x - self.touches[i].p.x) * 0.007);
                }
                self.touches[i].p = p;
            }
            return;
        }
        if !down || self.touches.len() >= 10 {
            return;
        }
        let (w, h) = (self.layout.x, self.layout.y);
        let hit = |x, y, r: f32| p.distance_squared(vec2(x, y)) < r * r;
        let kind = if self.map_open {
            let mid = self.layout * 0.5;
            let c = mid - vec2(325., 0.);
            let d = p - c;
            if d.x.abs() < 164. && (d.y - 235.).abs() < 43. {
                self.pause();
            } else {
                for (i, pin) in PINS.iter().enumerate() {
                    let icon = mid + vec2(172., 1.) + *pin * 0.928;
                    if (d.x.abs() < 164. && (d.y + 80. - 86. * i as f32).abs() < 39.)
                        || p.distance(icon) < 36.
                    {
                        self.reset(i as i32 + 1);
                        break;
                    }
                }
            }
            Action::Button
        } else if self.paused {
            let origin = vec2(w * 0.5, h * 0.5);
            let d = p - origin;
            if d.x.abs() < min_menu(w) * 0.5 {
                let index = (d.y + 170.) / 66.;
                if (0.0..7.0).contains(&index) {
                    match index.floor() as i32 {
                        0 => self.pause(),
                        1 => self.reset(2),
                        2 => self.world.wet = !self.world.wet,
                        3 => {
                            self.quality = (self.quality + 1) % 3;
                            self.scale = 1.;
                            self.fast = 0;
                            self.slow = 0;
                        }
                        4 => self.muted = !self.muted,
                        5 => self.stats = !self.stats,
                        _ => self.vibration = !self.vibration,
                    }
                }
            }
            Action::Button
        } else if hit(w - 74., 67., 48.) {
            self.pause();
            Action::Button
        } else if hit(w - 164., 67., 47.) {
            self.cycle_camera();
            Action::Button
        } else if hit(w - 254., 67., 47.) {
            self.reset(0);
            Action::Button
        } else if p.x < w * 0.5 + 81. && p.x > w * 0.5 - 81. && p.y > h - 59. {
            self.drift = !self.drift;
            Action::Button
        } else if hit(117., 114., 92.) {
            self.suspend();
            self.map_open = true;
            Action::Button
        } else if p.x < 362. && p.y > h - 219. {
            Action::Steer
        } else if hit(w - 231., h - 263., 65.) {
            Action::Hand
        } else if p.x > w - 155. && p.y > h - 258. {
            Action::Gas
        } else if p.x > w - 312. && p.y > h - 188. {
            Action::Brake
        } else {
            Action::Look
        };
        self.touches.push(Touch { id, p, kind });
    }
    fn controls(&mut self) {
        let held = |id: u32| (self.keys & (1u32 << id)) != 0;
        let mut input = Input {
            gas: held(0) as i32 as f32,
            brake: held(1) as i32 as f32,
            steer: (held(3) as i32 - held(2) as i32) as f32,
            hand: held(4),
            drift: self.drift,
        };
        for t in &self.touches {
            match t.kind {
                Action::Steer => {
                    let dx = t.p.x - 178.;
                    input.steer = dx.signum() * ((dx.abs() - 4.) / 54.).clamp(0., 1.);
                }
                Action::Gas => input.gas = 1.,
                Action::Brake => input.brake = 1.,
                Action::Hand => input.hand = true,
                _ => (),
            }
        }
        self.input = input;
    }
    fn simulate(&mut self) {
        self.car.step(&self.world, self.input);
        self.clock += DT;
        self.motion.step(&self.car, self.clock, self.vibration);
        self.effects.tick(&self.world, &self.car);
        let slip = self.car.slide;
        let loose = smooth((slip.abs() - 0.11) / 0.44);
        let target = self.car.yaw + slip * (0.39 + loose * 0.29);
        // A cliff under airborne wheels must not pitch the camera.
        let road_grade = self.car.ride.pitch.atan().clamp(-0.27, 0.27);
        self.view_pitch += (road_grade - self.view_pitch) * (1. - (-DT * 7.5).exp());
        self.view_yaw = wrap(
            self.view_yaw + wrap(target - self.view_yaw) * (1. - (-DT * (9.2 - loose * 3.4)).exp()),
        );
        if !self.touches.iter().any(|t| matches!(t.kind, Action::Look)) {
            self.orbit *= 0.964;
            self.look_up *= 0.964;
        }
        self.motion.camera_step(&self.car, &self.world, self.camera, self.view_yaw,
            self.view_pitch, self.orbit, self.look_up);
        let angle = slip.abs().to_degrees();
        if self.car.impact > 0.5 {
            self.combo = 0.;
            self.angle = 0.;
            self.grace = 0.;
        } else if (10.0..77.0).contains(&angle)
            && self.car.speed() > 7.
            && self.world.road_distance(self.car.pos) < WIDTH
        {
            self.grace = 0.89;
            self.combo += self.car.speed() * angle * 0.084 * DT;
            self.best = self.best.max(self.combo);
            self.angle = angle;
        } else {
            self.grace -= DT;
            if self.grace <= 0. {
                self.combo = 0.;
                self.angle = 0.;
            }
        }
        if self.world.terrain(self.car.pos) < 0.72 || self.car.pos.abs().max_element() > 381. {
            self.reset(0);
        }
    }
    pub fn advance(&mut self, seconds: f32) {
        if self.paused {
            return;
        }
        self.controls();
        self.acc += seconds.clamp(0., 0.10);
        while self.acc >= DT {
            self.acc -= DT;
            self.simulate();
        }
    }
    pub fn frame(&mut self, gpu: &mut Renderer, w: u32, h: u32, dt: f32) {
        if w == 0 || h == 0 {
            return;
        }
        self.unit = (h as f32 / 720.).min(w as f32 / 1040.);
        self.layout = vec2(w as f32, h as f32) / self.unit;
        if !self.paused && dt > 0. && dt < 0.35 {
            self.perf_time += dt;
            self.perf_n += 1;
            if self.perf_time >= 1.2 {
                self.fps = self.perf_n as f32 / self.perf_time;
                self.perf_time = 0.;
                self.perf_n = 0;
                self.slow = if self.fps < 46. { self.slow + 1 } else { 0 };
                self.fast = if self.fps > 57. { self.fast + 1 } else { 0 };
                if self.slow >= 2 {
                    self.scale = (self.scale - 0.10).max(0.68);
                    self.slow = 0;
                }
                if self.fast >= 5 {
                    self.scale = (self.scale + 0.06).min(1.);
                    self.fast = 0;
                }
            }
        }
        self.advance(dt);
        self.audio.update(
            &self.car,
            self.paused || self.muted,
            self.camera == 2,
            self.world.wet,
        );
        gpu.render(self, w as i32, h as i32);
    }
}
fn min_menu(w: f32) -> f32 {
    (w * 0.66).min(612.)
}
