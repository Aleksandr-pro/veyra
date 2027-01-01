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
mod ui_layout;
#[cfg(any(target_os="android",test,feature="vulkan-lab"))]
mod startup;
mod huracan;
mod suv;
mod materials;
pub mod mesh;
pub mod physics;
#[cfg(feature="npc-test")]
mod pedestrians;
mod render;
mod visibility;
#[cfg(feature = "vulkan-lab")]
pub mod engine2;
mod indexed;
mod vertex_table;
#[cfg(any(target_os = "android", test))]
mod pacing;
pub mod road;
pub mod meridian;
pub mod terrain;
pub mod taiga;
pub mod winter;
pub mod scenery;
mod vessels;
mod coastal;
mod sea;
pub mod suspension;
pub use render::Renderer;
#[cfg(target_os = "android")]
mod android;
pub mod sound;
#[cfg(target_arch = "wasm32")]
mod web;
use glam::{vec2, Vec2};
use physics::{Car, Input, DT, Vehicle};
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

const PINS: [Vec2; 9] = [START, PLAZA, Vec2::new(-249., -154.), VILLAGE_PIN, garage::PIN, taiga::PIN, taiga::QUARRY_PIN, winter::PIN,meridian::PIN];
fn pin_row(i:usize)->f32 {if i==8{0.}else{-165.+i as f32*57.}}
fn city_button(layout:Vec2)->Vec2{vec2(layout.x-174.,139.)}
// Same fitting transform for the visual map and touch hit testing.
fn map_layout(layout:Vec2)->(Vec2,Vec2,f32) {
    let side=if layout.x<1200.{330.}else{380.};
    let c=vec2(side*0.5,layout.y*0.5);
    let scale=((layout.x-side-46.)/5040.).min((layout.y-66.)/4770.);
    let origin=vec2(side+(layout.x-side)*0.5-1570.*scale,layout.y*0.5+835.*scale);
    (c,origin,scale)
}
fn garage_cards(layout:Vec2)->(Vec2,Vec2,Vec2){
    (vec2(layout.x*0.5-218.,layout.y*0.5),vec2(layout.x*0.5+218.,layout.y*0.5),vec2(layout.x*0.5,layout.y-72.))
}
#[cfg(feature="vulkan-lab")]
#[derive(Clone,Copy,Debug)]
pub(crate) struct VulkanHudStats{
    pub(crate) submit_fps:Option<f32>,
    pub(crate) display_fps:Option<f32>,
    pub(crate) display_p95_ms:Option<f32>,
    pub(crate) gpu_ms:Option<f32>,
    pub(crate) pass_ms:Option<[f32;6]>,
    pub(crate) cpu_ms:Option<[f32;7]>,
    pub(crate) route_seconds:Option<f32>,
    pub(crate) route_result:Option<crate::engine2::vulkan::wsi::DisplayRoute>,
    pub(crate) scene:(u32,u32),
    pub(crate) screen:(u32,u32),
    pub(crate) shadow_size:u32,
    #[cfg(feature="astc-textures")]
    pub(crate) astc:(usize,u64),
}
pub struct Game {
    garage_menu:bool,
    map_open: bool,
    controls_open: bool,
    update_requested: bool,
    wheel_controls: bool,
    assisted_steering: bool,
    steering_sensitivity: usize,
    wheel_visual: f32,
    pub world: World,
    #[cfg(feature="npc-test")]
    crowd: pedestrians::Crowd,
    pub climate:meridian::sky::Climate,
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
    #[cfg(feature="vulkan-lab")]
    vulkan_stats:Option<VulkanHudStats>,
    #[cfg(feature="vulkan-lab")]
    engine2_fallback:bool,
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
        #[cfg(feature="npc-test")]
        let crowd = pedestrians::Crowd::new(&world);
        let (p, yaw) = world.start();
        let mut car = Car::on_surface(&world, p, yaw);
        car.garage_fleet=true;
        let view_pitch = car.ride.pitch.atan();
        Self {
            car,
            world,
            #[cfg(feature="npc-test")]
            crowd,
            first_map,climate:Default::default(),
            input: Input::default(),
            garage_menu:false,map_open: false,
            controls_open: false,
            update_requested: false,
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
            #[cfg(feature="vulkan-lab")]
            vulkan_stats:None,
            #[cfg(feature="vulkan-lab")]
            engine2_fallback:false,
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
            6 => (taiga::PIN, std::f32::consts::FRAC_PI_2),
            7 => (taiga::QUARRY_PIN, std::f32::consts::FRAC_PI_2),
            9 => (meridian::PIN,0.),
            8 => (winter::PIN, std::f32::consts::FRAC_PI_2),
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
        self.place_car(p,yaw,self.car.model);
    }
    fn place_car(&mut self,p:Vec2,yaw:f32,model:Vehicle){
        self.cancel_input();
        self.car = Car::on_surface_model(&self.world, p, yaw,model);
        self.car.garage_fleet=true;
        if model.is_x6()&&self.camera==2{self.camera=0;}
        self.garage_menu=false;
        self.world.garage_open=if garage::wants_open(p){1.}else{0.};
        self.view_yaw = yaw;
        self.view_pitch = self.car.ride.pitch.atan();
        self.orbit = 0.;
        self.look_up = 0.;
        self.combo = 0.;
        self.angle = 0.;
        self.effects = effects::Effects::default();
        self.motion = feedback::Motion::default();
        self.map_open = false;
        self.controls_open = false;
        self.paused = false;
    }
    #[cfg(target_os="android")]
    pub(crate) fn restore_vehicle(&mut self,model:Vehicle){
        if model!=self.car.model{let(p,yaw)=self.world.start();self.place_car(p,yaw,model);}
    }
    pub fn select_garage_vehicle(&mut self,model:Vehicle)->bool{
        if !garage::near(self.car.pos)||self.car.speed()>1.5{return false}
        if self.car.model==model{self.garage_menu=false;self.paused=false;self.cancel_input();return true}
        self.place_car(garage::vehicle_slot(model),std::f32::consts::FRAC_PI_2,model);
        self.world.garage_open=1.;
        true
    }
    fn open_garage_menu(&mut self){
        if garage::near(self.car.pos)&&self.car.speed()<=1.5 {self.suspend();self.garage_menu=true;}
    }
    fn weather(&mut self){
        if self.car.pos.y< -420.{self.climate.preset(self.climate.mode+1);self.world.city_wet=self.climate.film;}
        else{self.world.wet=!self.world.wet;}
    }
    pub fn suspend(&mut self) {
        self.cancel_input();
        self.audio.quiet();
        self.motion.pulse = 0;
        self.garage_menu=false;self.map_open = false;
        self.controls_open = false;
        self.paused = true;
        self.acc = 0.;
    }
    pub fn pause(&mut self) {
        if self.paused {
            if self.garage_menu{self.garage_menu=false;self.paused=false;self.cancel_input();return;}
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
        self.camera = (self.camera + 1) % 4;
        if self.car.model.is_x6()&&self.camera==2{self.camera=3;}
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
            13 => self.weather(),
            14 => self.reset(9),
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
    /// One-shot request consumed by the Android native activity. It is
    /// intentionally independent from steering and simulation state.
    pub fn take_update_request(&mut self) -> bool {
        std::mem::take(&mut self.update_requested)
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
        let kind = if self.garage_menu{
            let (panther,x6,back)=garage_cards(self.layout);
            if (p-panther).abs().cmple(vec2(202.,110.)).all(){self.select_garage_vehicle(Vehicle::Panther);}
            else if (p-x6).abs().cmple(vec2(202.,110.)).all(){self.select_garage_vehicle(Vehicle::X6);}
            else if (p-back).abs().cmple(vec2(115.,32.)).all(){self.pause();}
            Action::Button
        } else if self.map_open {
            let (c,origin,scale) = map_layout(self.layout);
            let d = p - c;
            if d.x.abs() < 164. && (d.y - 299.).abs() < 29. {
                self.pause();
            } else {
                for (i, pin) in PINS.iter().enumerate() {
                    let icon = origin + *pin * scale;
                    if (i==8 && (p-city_button(self.layout)).abs().cmplt(vec2(145.,29.)).all()) || (i<8 && d.x.abs() < 164. && (d.y - pin_row(i)).abs() < 26.)
                        || p.distance(icon) < 20.
                    {
                        self.reset(i as i32 + 1);
                        break;
                    }
                }
            }
            Action::Button
        } else if self.paused {
            use ui_layout::{ControlAction,PauseAction,PauseLayout,SettingsLayout};
            if self.controls_open {
                match SettingsLayout::new(self.layout).hit(p) {
                    Some(ControlAction::Select(0,i)) => self.wheel_controls=i==0,
                    Some(ControlAction::Select(1,i)) => self.assisted_steering=i==0,
                    Some(ControlAction::Select(2,i)) => self.steering_sensitivity=i.min(2),
                    Some(ControlAction::Reset) => self.set_control_preferences(ControlPreferences::default()),
                    Some(ControlAction::Back) => {self.controls_open=false;self.cancel_input();}
                    _ => {}
                }
            } else {
                match PauseLayout::new(self.layout).hit(p) {
                    Some(PauseAction::Continue) => self.pause(),
                    Some(PauseAction::Drift) => self.reset(2),
                    Some(PauseAction::Map) => {self.suspend();self.map_open=true;}
                    Some(PauseAction::Weather) => self.weather(),
                    Some(PauseAction::Graphics) => {self.quality=(self.quality+1)%3;self.scale=1.;self.fast=0;self.slow=0;}
                    Some(PauseAction::Sound) => self.muted=!self.muted,
                    Some(PauseAction::Stats) => self.stats=!self.stats,
                    Some(PauseAction::Vibration) => self.vibration=!self.vibration,
                    Some(PauseAction::Controls) => {self.controls_open=true;self.cancel_input();}
                    Some(PauseAction::Updates) => {self.update_requested=true;self.cancel_input();}
                    Some(PauseAction::Camera) => self.cycle_camera(),
                    None => {}
                }
            }
            Action::Button
        } else if garage::near(self.car.pos)&&self.car.speed()<=1.5&&(p-vec2(w*0.5,45.)).abs().cmple(vec2(175.,28.)).all(){
            self.open_garage_menu();Action::Button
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
        } else if hit(117., 114., 92.) || ((p.x-117.).abs()<75. && (p.y-222.).abs()<18.) {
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
        self.car.garage_fleet=true;
        self.car.set_steering_assist(self.assisted_steering);
        self.world.garage_open=garage::step_gate(self.world.garage_open,self.car.pos,DT);
        if self.car.pos.y< -320.{self.climate.tick(DT);self.world.city_wet=self.climate.film;}
        self.world.traffic.tick(self.car.pos,self.car.ride.height,self.clock,DT);
        self.car.step(&self.world, self.input);
        self.clock += DT;
        self.motion.step(&self.car, self.clock, self.vibration);
        self.effects.tick(&self.world, &self.car);
        let slip = self.car.slide;
        // Sport follows the chassis; only actual rear breakaway contributes
        // a small view offset. Drift keeps the cinematic velocity alignment.
        let camera_slip = if self.drift || self.input.hand { slip } else { self.car.rear_slip_angle() };
        let loose = smooth((camera_slip.abs() - 0.11) / 0.44);
        let offset = if self.drift || self.input.hand {
            camera_slip * (0.39 + loose * 0.29)
        } else {
            (camera_slip * 0.16).clamp(-0.06, 0.06)
        };
        let target = self.car.yaw + offset;
        // A cliff under airborne wheels must not pitch the camera.
        let road_grade = self.car.ride.pitch.atan().clamp(-0.27, 0.27);
        self.view_pitch += (road_grade - self.view_pitch) * (1. - (-DT * 7.5).exp());
        self.view_yaw = wrap(
            self.view_yaw + wrap(target - self.view_yaw) * (1. - (-DT * if self.drift || self.input.hand { 9.2 - loose * 3.4 } else { 14. }).exp()),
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
        if !self.drift || self.car.impact > 0.5 {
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
        self.advance_with(seconds, |_| {});
    }
    // One fixed simulation tick is the sole source of contact effects.
    // Both render backends share input shaping, physics, camera and audio.
    fn advance_with(&mut self, seconds: f32, mut after_tick: impl FnMut(&Self)) {
        if self.paused {
            return;
        }
        self.controls();
        self.acc += seconds.clamp(0., 0.10);
        while self.acc >= DT {
            self.acc -= DT;
            self.simulate();
            after_tick(self);
        }
    }
    pub fn frame(&mut self, gpu: &mut Renderer, w: u32, h: u32, dt: f32) {
        if self.prepare_frame(w, h, dt, |_| {}) {
            gpu.render(self, w as i32, h as i32);
        }
    }
    fn prepare_frame(&mut self, w: u32, h: u32, dt: f32, after_tick: impl FnMut(&Self)) -> bool {
        if w == 0 || h == 0 {
            return false;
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
                // A paced 30 Hz screen is healthy. The legacy 60 Hz governor
                // would repeatedly shrink the render target and LOD rings.
                #[cfg(not(target_os = "android"))]
                {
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
        }
        self.advance_with(dt, after_tick);
        self.audio.set_listener(self.camera,self.orbit);
        self.audio.update(
            &self.car,
            self.paused || self.muted,
            self.camera == 2,
            self.world.wetness(self.car.pos)>0.3,
        );
        true
    }
}
