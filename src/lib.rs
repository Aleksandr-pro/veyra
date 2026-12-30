mod controls;
pub mod coupe;
pub use controls::ControlPreferences;
mod effects;
mod feedback;
mod foliage;
pub mod garage;
mod workshop;
mod gl;
mod hud;
mod huracan;
mod materials;
pub mod mesh;
pub mod physics;
mod render;
pub mod road;
pub mod terrain;
pub mod vehicle;
pub mod fleet_assets;
mod fleet;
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
    Wheel,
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
    origin: Vec2,
    value: f32,
    radial: bool,
    kind: Action,
}

const PINS: [Vec2; 5] = [START, PLAZA, Vec2::new(-249., -154.), VILLAGE_PIN, garage::PIN];
// Same fitting transform for the visual map and touch hit testing.
fn map_layout(layout:Vec2)->(Vec2,Vec2,f32) {
    let side=if layout.x<1200.{330.}else{380.};
    let c=vec2(side*0.5,layout.y*0.5);
    let scale=((layout.x-side-46.)/1300.).min((layout.y-70.)/816.);
    let origin=vec2(side+(layout.x-side)*0.5-230.*scale,layout.y*0.5);
    (c,origin,scale)
}
pub struct Game {
    map_open: bool,
    fleet_open:bool,
    controls_open: bool,
    wheel_controls: bool,
    assisted_steering: bool,
    steering_sensitivity: usize,
    wheel_visual: f32,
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
        world.set_parked_vehicles(vehicle::VehicleId::BlackPanther);
        let (p, yaw) = world.start();
        let car = Car::on_surface(&world, p, yaw);
        let view_pitch = car.ride.pitch.atan();
        Self {
            car,
            world,
            first_map,
            input: Input::default(),
            map_open: false,
            fleet_open:false,
            controls_open: false,
            wheel_controls: true,
            assisted_steering: true,
            steering_sensitivity: 1,
            wheel_visual: 0.,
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
            4 => {
                let q=self.world.nearest(VILLAGE_PIN);
                (q.pos+right(q.dir)*2.5,heading(q.dir))
            }
            5 => (garage::SPAWN, -std::f32::consts::FRAC_PI_2),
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
        self.car=Car::on_surface_vehicle(&self.world,p,yaw,self.car.vehicle);
        self.world.set_parked_vehicles(self.car.vehicle);
        self.world.garage_open=if garage::wants_open(p){1.}else{0.};
        self.view_yaw = yaw;
        self.view_pitch = self.car.ride.pitch.atan();
        self.orbit = 0.;
        self.look_up = 0.;
        self.combo = 0.;
        self.angle = 0.;
        self.effects = effects::Effects::default();
        self.motion = feedback::Motion::default();
        self.map_open=false;self.fleet_open=false;
        self.controls_open = false;
        self.paused = false;
    }
    pub fn suspend(&mut self) {
        self.cancel_input();
        self.audio.quiet();
        self.motion.pulse = 0;
        self.map_open=false;self.fleet_open=false;
        self.controls_open = false;
        self.paused = true;
        self.acc = 0.;
    }
    pub fn pause(&mut self) {
        if self.paused {
            if self.fleet_open {self.fleet_open=false;self.paused=false;self.cancel_input();return;}
            if self.controls_open {
                self.controls_open = false;
                self.cancel_input();
                return;
            }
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
        self.wheel_visual = 0.;
    }
    fn cycle_camera(&mut self) {
        self.camera=(self.camera+1)%if self.car.vehicle==vehicle::VehicleId::BlackPanther{4}else{2};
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
    pub fn active_vehicle(&self)->vehicle::VehicleId{self.car.vehicle}
    /// A stored selection is restored at the reserved garage spot. A model
    /// missing from this build is ignored, never substituted silently.
    pub fn restore_vehicle(&mut self,id:vehicle::VehicleId){
        if id==vehicle::VehicleId::BlackPanther||!fleet_assets::available(id){return;}
        self.switch_vehicle(id);
    }
    fn fleet_access(&self)->bool{
        fleet_assets::enabled()&&garage::near(self.car.pos)&&self.car.speed()<0.8
    }
    pub fn open_fleet(&mut self)->bool{
        if !self.fleet_access()||self.paused{return false;}
        self.suspend();self.fleet_open=true;true
    }
    fn switch_vehicle(&mut self,id:vehicle::VehicleId)->bool{
        if !fleet_assets::available(id){return false;}
        if id!=self.car.vehicle{
            self.cancel_input();
            self.car=Car::on_surface_vehicle(&self.world,fleet::park_position(id),fleet::PARK_YAW,id);
            self.world.set_parked_vehicles(id);self.world.garage_open=1.;
            self.view_yaw=self.car.yaw;self.view_pitch=self.car.ride.pitch.atan();
            self.orbit=0.;self.look_up=0.;self.camera=0;
            self.motion=feedback::Motion::default();self.effects=effects::Effects::default();
            self.angle=0.;self.combo=0.;self.acc=0.;
        }
        self.fleet_open=false;self.map_open=false;self.controls_open=false;self.paused=false;self.cancel_input();true
    }
    pub fn control_preferences(&self) -> ControlPreferences {
        ControlPreferences {
            wheel: self.wheel_controls,
            assisted: self.assisted_steering,
            sensitivity: self.steering_sensitivity,
        }
    }
    pub fn set_control_preferences(&mut self, p: ControlPreferences) {
        self.cancel_input();
        self.wheel_controls = p.wheel;
        self.assisted_steering = p.assisted;
        self.steering_sensitivity = p.sensitivity.min(2);
    }
    /// MOVE cannot create a new gesture after pause, reset, cancelled input,
    /// screen resize or focus loss. Real DOWN events still use touch().
    pub fn touch_move(&mut self, id: i32, x: f32, y: f32) {
        if self.touches.iter().any(|t| t.id == id) {
            self.touch(id, x, y, true);
        }
    }
    pub fn touch(&mut self, id: i32, x: f32, y: f32, down: bool) {
        // Always honor UP, even if the platform supplies invalid coordinates.
        if !down {
            if let Some(i) = self.touches.iter().position(|t| t.id == id) {
                self.touches.swap_remove(i);
            }
            return;
        }
        if !x.is_finite() || !y.is_finite() {
            return;
        }
        let p = vec2(x, y) / self.unit;
        if !p.is_finite() {
            return;
        }
        if let Some(i) = self.touches.iter().position(|t| t.id == id) {
            {
                let t = &mut self.touches[i];
                match t.kind {
                    Action::Look => {
                        self.look_up = (self.look_up + (p.y - t.p.y) * 0.00185).clamp(-0.23, 0.46);
                        self.orbit = wrap(self.orbit + (p.x - t.p.x) * 0.007);
                    }
                    Action::Wheel => {
                        t.value = (t.value
                            + controls::wheel_delta(
                                t.p,
                                p,
                                controls::wheel_center(self.layout.y),
                                t.radial,
                            ))
                        .clamp(-1., 1.);
                    }
                    Action::Gas | Action::Brake => {
                        t.value = controls::pedal_value(
                            t.origin,
                            p,
                            self.layout.y,
                            matches!(t.kind, Action::Gas),
                        );
                    }
                    _ => {}
                }
                t.p = p;
            }
            return;
        }
        if self.touches.len() >= 10 {
            return;
        }
        let (w, h) = (self.layout.x, self.layout.y);
        let hit = |x, y, r: f32| p.distance_squared(vec2(x, y)) < r * r;
        let kind = if self.fleet_open {
            if let Some(id)=fleet::menu_hit(self.layout,p){self.switch_vehicle(id);}
            else if (p-self.layout*0.5-vec2(0.,245.)).abs().cmpgt(vec2(137.,30.)).any()==false{self.pause();}
            Action::Button
        }else if !self.paused&&self.fleet_access()&&(p-vec2(w*0.5,94.)).abs().cmple(vec2(125.,22.)).all(){
            self.open_fleet();Action::Button
        }else if self.map_open {
            let (c,origin,scale) = map_layout(self.layout);
            let d = p - c;
            if d.x.abs() < 164. && (d.y - 235.).abs() < 29. {
                self.pause();
            } else {
                for (i, pin) in PINS.iter().enumerate() {
                    let icon = origin + *pin * scale;
                    if (d.x.abs() < 164. && (d.y - if i==4 {177.}else{-125.+78.*i as f32}).abs() < if i==4{27.}else{34.})
                        || p.distance(icon) < 20.
                    {
                        self.reset(i as i32 + 1);
                        break;
                    }
                }
            }
            Action::Button
        } else if self.paused {
            let d = p - self.layout * 0.5;
            if self.controls_open {
                let row_width = min_menu(w);
                let divider = -0.095 * row_width;
                let area = 0.595 * row_width - 14.;
                let choice = |count: usize| {
                    if d.x >= divider && d.x <= divider + area {
                        Some(
                            (((d.x - divider) / area * count as f32).floor() as usize)
                                .min(count - 1),
                        )
                    } else {
                        None
                    }
                };
                if d.x.abs() < row_width * 0.5 {
                    if (d.y + 125.).abs() < 28. {
                        self.wheel_controls = choice(2).map_or(!self.wheel_controls, |s| s == 0);
                    } else if (d.y + 55.).abs() < 28. {
                        self.assisted_steering =
                            choice(2).map_or(!self.assisted_steering, |s| s == 0);
                    } else if (d.y - 15.).abs() < 28. {
                        self.steering_sensitivity =
                            choice(3).unwrap_or((self.steering_sensitivity + 1) % 3);
                    } else if d.x.abs() < 153. && (d.y - 235.).abs() < 31. {
                        self.controls_open = false;
                    }
                }
            } else if (p.x - (w - 120.)).abs() < 103. && (p.y - 80.).abs() < 24. {
                self.controls_open = true;
                self.cancel_input();
            } else if d.x.abs() < min_menu(w) * 0.5 {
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
        } else if self.wheel_controls && p.distance(controls::wheel_center(h)) < 127. {
            // A second finger cannot steal an existing wheel gesture.
            if self.touches.iter().any(|t| matches!(t.kind, Action::Wheel)) {
                Action::Button
            } else {
                Action::Wheel
            }
        } else if !self.wheel_controls && p.x < 362. && p.y > h - 219. {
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
        let radial =
            matches!(kind, Action::Wheel) && controls::radial_grip(p, controls::wheel_center(h));
        let value = if matches!(kind, Action::Gas | Action::Brake) {
            1.
        } else {
            0.
        };
        self.touches.push(Touch {
            id,
            p,
            origin: p,
            value,
            radial,
            kind,
        });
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
        let mut left = 0f32;
        let mut right = 0f32;
        let mut arrows = false;
        for t in &self.touches {
            match t.kind {
                Action::Steer => {
                    let dx = t.p.x - 178.;
                    let v = dx.signum() * ((dx.abs() - 4.) / 54.).clamp(0., 1.);
                    if v < 0. {
                        left = left.max(-v);
                    } else {
                        right = right.max(v);
                    }
                    arrows = true;
                }
                Action::Wheel => input.steer = t.value,
                Action::Gas => input.gas = input.gas.max(t.value),
                Action::Brake => input.brake = input.brake.max(t.value),
                Action::Hand => input.hand = true,
                _ => (),
            }
        }
        if arrows {
            input.steer = right - left;
        }
        // The virtual rim exactly follows a captured thumb; sensitivity
        // changes the wheel-to-road mapping, not the displayed rim angle.
        if self.touches.iter().any(|t| matches!(t.kind, Action::Wheel)) || input.steer.abs() > 0.001
        {
            self.wheel_visual = input.steer;
        }
        input.steer = controls::sensitivity(input.steer, self.steering_sensitivity);
        // Full brake wins over an accidentally held accelerator in assisted
        // mode. Simulation keeps separate pedal channels for expert drivers.
        if self.assisted_steering && input.brake > 0.72 {
            input.gas *= 1. - smooth((input.brake - 0.72) / 0.28);
        }
        self.input = input;
    }
    fn simulate(&mut self) {
        if self.input.steer.abs() < 0.001
            && !self.touches.iter().any(|t| matches!(t.kind, Action::Wheel))
        {
            self.wheel_visual *= (-DT * 14.).exp();
            if self.wheel_visual.abs() < 0.003 {
                self.wheel_visual = 0.;
            }
        }
        self.car.set_steering_assist(self.assisted_steering);
        self.world.garage_open=garage::step_gate(self.world.garage_open,self.car.pos,DT);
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
        self.motion.camera_step(
            &self.car,
            &self.world,
            self.camera,
            self.view_yaw,
            self.view_pitch,
            self.orbit,
            self.look_up,
        );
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
        if self.world.terrain(self.car.pos) < 0.72 || !self.world.drive_bounds(self.car.pos) {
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
        let next_unit = (h as f32 / 720.).min(w as f32 / 1040.);
        let next_layout = vec2(w as f32, h as f32) / next_unit;
        if (next_unit - self.unit).abs() > 0.0001
            || next_layout.distance_squared(self.layout) > 0.01
        {
            self.touches.clear();
            self.input = Input::default();
            self.wheel_visual = 0.;
        }
        self.unit = next_unit;
        self.layout = next_layout;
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
