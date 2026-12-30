// Procedural engine, driveline, scrub and air noise. No samples or music.
// The mixer owns its oscillator state. The game only writes atomic parameters.
use crate::physics::Car;
use std::sync::atomic::{AtomicU32, Ordering};
static RPM: AtomicU32 = AtomicU32::new(930);
static LOAD: AtomicU32 = AtomicU32::new(0);
static SKID: AtomicU32 = AtomicU32::new(0);
static SPEED: AtomicU32 = AtomicU32::new(0);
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
        VOLUME.store(0, Ordering::Relaxed);
        #[cfg(target_os = "android")]
        {
            self.native = None;
            self.retry = 0;
        }
    }
    pub fn update(&mut self, car: &Car, silent: bool) {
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
        LOAD.store((car.throttle * 100.) as u32, Ordering::Relaxed);
        SKID.store((car.skid * 100.) as u32, Ordering::Relaxed);
        SPEED.store((car.speed() * 10.) as u32, Ordering::Relaxed);
        VOLUME.store(1, Ordering::Relaxed);
    }
}
#[derive(Default)]
pub struct Synth {
    phase: f32,
    whine: f32,
    rpm: f32,
    gas: f32,
    skid: f32,
    gain: f32,
    low: f32,
    random: u32,
}
impl Synth {
    pub fn fill(&mut self, out: &mut [f32], rate: f32) {
        let rpm = RPM.load(Ordering::Relaxed) as f32;
        let gas = LOAD.load(Ordering::Relaxed) as f32 * 0.01;
        let skid = SKID.load(Ordering::Relaxed) as f32 * 0.01;
        let speed = SPEED.load(Ordering::Relaxed) as f32 * 0.1;
        let gain = VOLUME.load(Ordering::Relaxed) as f32;
        let tau = std::f32::consts::TAU;
        for v in out {
            self.rpm += (rpm - self.rpm) * 0.003;
            self.gas += (gas - self.gas) * 0.001;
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
            let firing = (8. * p + 0.23 * (p * 3.).sin()).sin();
            let motor = firing * 0.54
                + (p * 4.).sin() * 0.30
                + (p * 2.).sin() * 0.34
                + (p * 16. + 0.7).sin() * 0.17
                + (p * 12.).sin() * 0.097
                + self.low * 0.41;
            let tire = (self.whine.sin() * 0.4 + self.low * 1.1 + noise * 0.17) * self.skid;
            *v = self.gain
                * (motor * (0.062 + 0.15 * self.gas + self.rpm * 0.000008)
                    + tire * 0.153
                    + self.low * speed.min(70.) * 0.0023);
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
