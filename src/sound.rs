// Procedural engine, driveline, scrub and air noise. No samples or music.
// The mixer owns its oscillator state. The game only writes atomic parameters.
use crate::{physics::Car, road::Material};
use std::sync::atomic::{AtomicU32, Ordering};
static RPM: AtomicU32 = AtomicU32::new(930);
static LOAD: AtomicU32 = AtomicU32::new(0);
static SKID: AtomicU32 = AtomicU32::new(0);
static SURFACE: AtomicU32 = AtomicU32::new(0);
static DRIVE: AtomicU32 = AtomicU32::new(0);
static SPEED: AtomicU32 = AtomicU32::new(0);
static HIT: AtomicU32 = AtomicU32::new(0);
static VOLUME: AtomicU32 = AtomicU32::new(0);
pub struct Audio {
    #[cfg(target_os = "android")]
    native: Option<native::Stream>,
    #[cfg(target_os = "android")]
    retry: u32,
}
impl Default for Audio {
    fn default() -> Self {
        Self::new()
    }
}

impl Audio {
    pub fn new() -> Self {
        Self {
            #[cfg(target_os = "android")]
            native: None,
            #[cfg(target_os = "android")]
            retry: 0,
        }
    }
    pub fn quiet(&mut self) {
        HIT.store(0, Ordering::Relaxed);
        VOLUME.store(0, Ordering::Relaxed);
        #[cfg(target_os = "android")]
        {
            self.native = None;
            self.retry = 0;
        }
    }
    pub fn update(&mut self, car: &Car, silent: bool, cabin: bool, wet: bool) {
        if silent {
            self.quiet();
            return;
        }
        #[cfg(target_os = "android")]
        {
            if self
                .native
                .as_ref()
                .is_some_and(native::Stream::disconnected)
            {
                self.native = None;
            }
            if self.native.is_none() {
                if self.retry == 0 {
                    self.native = unsafe { native::Stream::open() };
                    self.retry = if self.native.is_some() { 0 } else { 240 };
                } else {
                    self.retry -= 1;
                }
            }
        }
        RPM.store(car.rpm as u32, Ordering::Relaxed);
        LOAD.store((car.engine_load * 1000.) as u32, Ordering::Relaxed);
        SURFACE.store(
            (car.road_noise * 255.) as u32
                | (((car.roughness * 255.) as u32) << 8)
                | ((wet as u32) << 16)
                | ((cabin as u32) << 17),
            Ordering::Relaxed,
        );
        DRIVE.store(
            (car.throttle * 255.) as u32 | (((car.shift_pulse * 255.) as u32) << 8),
            Ordering::Relaxed,
        );
        SKID.store((car.skid * 100.) as u32, Ordering::Relaxed);
        SPEED.store((car.speed() * 10.) as u32, Ordering::Relaxed);
        let timbre = match car.hit_kind {
            Material::Rail => 1,
            Material::Post => 2,
            Material::Wood => 3,
            Material::Masonry | Material::Rock => 4,
        };
        HIT.store(
            (timbre << 16) | (car.impact * 1000.) as u32,
            Ordering::Relaxed,
        );
        VOLUME.store(1, Ordering::Relaxed);
    }
}
#[derive(Default)]
pub struct Synth {
    phase: f32,
    whine: f32,
    rpm: f32,
    gas: f32,
    lift: f32,
    cut: f32,
    rumble: f32,
    cabin: f32,
    cabin_filter: f32,
    air: f32,
    road: f32,
    skid: f32,
    gain: f32,
    low: f32,
    random: u32,
    last_hit: f32,
    strike: f32,
    hit_phase: f32,
}
impl Synth {
    pub fn fill(&mut self, out: &mut [f32], rate: f32) {
        let rpm = RPM.load(Ordering::Relaxed) as f32;
        let gas = LOAD.load(Ordering::Relaxed) as f32 * 0.001;
        let surface = SURFACE.load(Ordering::Relaxed);
        let ground = (surface & 255) as f32 / 255.;
        let gravel = ((surface >> 8) & 255) as f32 / 255.;
        let wet = ((surface >> 16) & 1) as f32;
        let cabin = ((surface >> 17) & 1) as f32;
        let drive = DRIVE.load(Ordering::Relaxed);
        let throttle = (drive & 255) as f32 / 255.;
        let cut = ((drive >> 8) & 255) as f32 / 255.;
        let lift = (1. - throttle) * (1. - cut) * ((rpm - 1400.) / 3200.).clamp(0., 1.);
        let flow = (48000. / rate).clamp(0.45, 3.);
        let road_alpha = 1. - (-4300. / rate).exp();
        let air_alpha = 1. - (-1390. / rate).exp();
        let cabin_alpha = 1. - (-7900. / rate).exp();
        let skid = SKID.load(Ordering::Relaxed) as f32 * 0.01;
        let speed = SPEED.load(Ordering::Relaxed) as f32 * 0.1;
        let gain = VOLUME.load(Ordering::Relaxed) as f32;
        let tau = std::f32::consts::TAU;
        // Trigger only on a rising edge, not every frame spent against a wall.
        let event = HIT.load(Ordering::Relaxed);
        let level = (event & 65535) as f32 * 0.001;
        if level > self.last_hit + 0.035 {
            self.strike = level;
            self.hit_phase = 0.;
        }
        self.last_hit = level;
        if gain == 0. {
            self.strike = 0.;
        }
        let (tone, ring, decay) = match event >> 16 {
            1 => (104., 0.34, 18.),
            2 => (132., 0.26, 22.),
            3 => (81., 0.07, 26.),
            _ => (63., 0.04, 28.),
        };
        let fade = (-decay / rate).exp();
        for v in out {
            self.rpm += (rpm - self.rpm) * 0.003;
            self.gas += (gas - self.gas) * (0.0018 * flow);
            self.lift += (lift - self.lift) * (0.00078 * flow);
            self.cut += (cut - self.cut) * (0.004 * flow);
            self.cabin += (cabin - self.cabin) * (0.00094 * flow);
            self.rumble += (ground - self.rumble) * (0.0013 * flow);
            self.skid += (skid - self.skid) * 0.001;
            self.gain += (gain - self.gain) * 0.002;
            self.random = self.random.wrapping_mul(1664525).wrapping_add(1013904223);
            let noise = (self.random as i32) as f32 / 2147483648.;
            self.low += 0.087 * (noise - self.low);
            self.phase += self.rpm * tau / (120. * rate);
            if self.phase >= tau {
                self.phase -= tau
            }
            self.whine += (883. + speed * 6. + self.low * 190.) * tau / rate;
            if self.whine >= tau {
                self.whine -= tau
            }
            let p = self.phase;
            // Four firing events per crank revolution. Under load the intake
            // and upper exhaust harmonics open up, on lift the low orders remain.
            let load = self.gas;
            let rev = self.rpm / 8400.;
            let intake = (6. * p + 0.15 * self.low).sin();
            let firing = (8. * p + (0.12 + 0.22 * load) * (3. * p).sin()).sin();
            let motor = firing * (0.055 + 0.088 * load + 0.026 * rev)
                + (4. * p).sin() * (0.036 + 0.054 * load + 0.046 * self.lift)
                + (2. * p).sin() * (0.027 + 0.039 * load + 0.033 * self.cut)
                + intake * (0.014 + 0.062 * load * load)
                + (16. * p + 0.72).sin() * (0.006 + 0.058 * rev * load)
                + (12. * p).sin() * (0.013 + 0.032 * load)
                + self.low * (0.036 + 0.083 * load + 0.22 * self.cut + 0.13 * self.lift);
            self.road += road_alpha * (noise - self.road);
            self.air += air_alpha * (self.road - self.air);
            let wind = (speed / 60.).min(1.35);
            let rolling = (speed / 23.).min(1.);
            let rush = self.air * wind * wind * 0.48
                + (self.road - self.air) * (self.rumble * (0.15 + gravel * 0.16) + rolling * 0.049)
                + (noise - self.road) * rolling * (wet * 0.025 + gravel * 0.017);
            let tire = (self.whine.sin() * 0.4 + self.low * 1.1 + noise * 0.17) * self.skid;
            let mut thud = 0.;
            if self.strike > 0.0005 {
                self.hit_phase += tone * tau * (1. + self.strike * 0.53) / rate;
                let p = self.hit_phase;
                thud = self.strike
                    * (0.38 * p.sin()
                        + ring * (p * 5.39).sin()
                        + self.low * 0.48
                        + noise * 0.31 * self.strike);
                self.strike *= fade;
            }
            let outer = motor + tire * 0.153 + rush + thud;
            self.cabin_filter += cabin_alpha * (outer - self.cabin_filter);
            let inside = self.cabin_filter * 0.78 + 0.028 * load * (4. * p).sin() + thud * 0.12;
            *v = self.gain * (outer + (inside - outer) * self.cabin).clamp(-1., 1.);
        }
    }
}
#[cfg(target_os = "android")]
mod native {
    use super::Synth;
    use std::ffi::c_void;
    type H = *mut c_void;
    #[link(name = "aaudio")]
    extern "C" {
        fn AAudio_createStreamBuilder(b: *mut H) -> i32;
        fn AAudioStreamBuilder_delete(b: H) -> i32;
        fn AAudioStreamBuilder_setChannelCount(b: H, c: i32);
        fn AAudioStreamBuilder_setFormat(b: H, f: i32);
        fn AAudioStreamBuilder_setSampleRate(b: H, r: i32);
        fn AAudioStreamBuilder_setPerformanceMode(b: H, m: i32);
        fn AAudioStreamBuilder_setDataCallback(
            b: H,
            cb: unsafe extern "C" fn(H, H, H, i32) -> i32,
            user: H,
        );
        fn AAudioStreamBuilder_openStream(b: H, s: *mut H) -> i32;
        fn AAudioStream_getState(s: H) -> i32;
        fn AAudioStream_requestStart(s: H) -> i32;
        fn AAudioStream_requestStop(s: H) -> i32;
        fn AAudioStream_close(s: H) -> i32;
    }
    unsafe extern "C" fn callback(_: H, user: H, data: H, n: i32) -> i32 {
        if n > 0 {
            (*user.cast::<Synth>()).fill(
                std::slice::from_raw_parts_mut(data.cast(), n as usize),
                48000.,
            );
        }
        0
    }
    pub struct Stream {
        handle: H,
        _synth: Box<Synth>,
    }
    impl Stream {
        pub fn disconnected(&self) -> bool {
            unsafe { AAudioStream_getState(self.handle) == 13 }
        }
        pub unsafe fn open() -> Option<Self> {
            let mut b = std::ptr::null_mut();
            let mut s = std::ptr::null_mut();
            if AAudio_createStreamBuilder(&mut b) != 0 {
                return None;
            }
            let mut synth = Box::<Synth>::default();
            AAudioStreamBuilder_setChannelCount(b, 1);
            AAudioStreamBuilder_setSampleRate(b, 48000);
            AAudioStreamBuilder_setFormat(b, 2);
            AAudioStreamBuilder_setPerformanceMode(b, 12);
            AAudioStreamBuilder_setDataCallback(b, callback, (&mut *synth as *mut Synth).cast());
            let status = AAudioStreamBuilder_openStream(b, &mut s);
            AAudioStreamBuilder_delete(b);
            if status != 0 {
                return None;
            }
            if AAudioStream_requestStart(s) != 0 {
                AAudioStream_close(s);
                return None;
            }
            Some(Self {
                handle: s,
                _synth: synth,
            })
        }
    }
    impl Drop for Stream {
        fn drop(&mut self) {
            unsafe {
                AAudioStream_requestStop(self.handle);
                AAudioStream_close(self.handle);
            }
        }
    }
}

#[test]
fn same_rpm_load_and_cabin_change_the_mix() {
    let mut audio = Audio::new();
    let mut car = Car::new(glam::Vec2::ZERO, 0.);
    car.rpm = 4200.;
    car.throttle = 0.86;
    let mut measure = |load, cabin| {
        car.engine_load = load;
        audio.update(&car, false, cabin, false);
        let mut mix = Synth::default();
        let mut buf = [0.; 8192];
        mix.fill(&mut buf, 48000.);
        assert!(buf.iter().all(|v| v.is_finite() && v.abs() <= 1.));
        buf[4096..].iter().map(|v| v * v).sum::<f32>()
    };
    let unloaded = measure(0.05, false);
    let loaded = measure(0.9, false);
    let cabin = measure(0.9, true);
    assert!(loaded > unloaded * 2. && cabin < loaded * 0.85);
    audio.quiet();
}
