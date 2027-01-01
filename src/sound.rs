// Procedural engine, driveline, scrub and air noise. No samples or music.
// The mixer owns its oscillator state. The game only writes atomic parameters.
use crate::{physics::Car, road::Material};
use std::sync::atomic::{AtomicU32, Ordering};
#[cfg(not(feature="recorded-v10"))]
#[path="sound_v10.rs"]
mod v10;
#[cfg(feature="recorded-v10")]
#[path="sound_v10_recorded.rs"]
mod v10;
static ENGINE:AtomicU32=AtomicU32::new(0);
static RPM: AtomicU32 = AtomicU32::new(930);
static LOAD: AtomicU32 = AtomicU32::new(0);
static SKID: AtomicU32 = AtomicU32::new(0);
static SURFACE: AtomicU32 = AtomicU32::new(0);
static WINTER: AtomicU32 = AtomicU32::new(0);
static DRIVE: AtomicU32 = AtomicU32::new(0);
static SPEED: AtomicU32 = AtomicU32::new(0);
static HIT: AtomicU32 = AtomicU32::new(0);
static VOLUME: AtomicU32 = AtomicU32::new(0);
static LISTENER: AtomicU32 = AtomicU32::new(0);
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
        WINTER.store(0,Ordering::Relaxed);
        #[cfg(target_os = "android")]
        {
            self.native = None;
            self.retry = 0;
        }
    }
    /// Listener type and orbit are used only by the Panther V10 model.
    pub fn set_listener(&mut self, view:i32, orbit:f32){
        let a=if orbit.is_finite(){orbit.clamp(-std::f32::consts::PI,std::f32::consts::PI)}else{0.};
        let q=(a*1000.)as i16;
        LISTENER.store(view.clamp(0,3)as u32|((q as u16 as u32)<<8),Ordering::Relaxed);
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
        let cold=crate::winter::climate(car.pos);
        WINTER.store((car.snow_mix*255.)as u32|(((car.ice_mix*255.)as u32)<<8)|(((cold*if wet{1.}else{0.12}*255.)as u32)<<16),Ordering::Relaxed);
        let wet=wet&&cold<0.25;
        ENGINE.store(car.model.is_x6() as u32,Ordering::Relaxed);
        RPM.store(car.rpm as u32, Ordering::Relaxed);
        LOAD.store((car.engine_load * 1000.) as u32, Ordering::Relaxed);
        SURFACE.store(
            (car.road_noise * 255.) as u32
                | (((car.roughness * 255.) as u32) << 8)
                | ((wet as u32) << 16)
                | ((cabin as u32) << 17)
                | (((car.stone_mix.clamp(0.,1.)*31.) as u32)<<18)
                | (((car.mud_mix.clamp(0.,1.)*31.) as u32)<<23)
                | (((car.water_mix.clamp(0.,1.)*15.) as u32)<<28),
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
// One four-stroke cycle is 720 crank degrees. A common-crankpin 90°
// 5.2-litre V10 has ten combustion events, alternating 90° and 54° apart.
// Their odd-fire signature has strong 5th, 10th and 15th cycle orders rather
// than the old 8th-order sine buzz. All acoustic assets below are original
// synthesis; no real-world recording is embedded.
const TABLE: usize = 1024;
const PIPE: usize = 1024;
const TAU: f32 = std::f32::consts::TAU;

// Band-limited pressure waveforms. The arrays are built ONCE outside the
// audio callback, using only the first 42 harmonics (< 3 kHz at the limiter).
// Each cylinder has a small independent level and the two banks have
// different outlet paths. Closed/open exhaust valves and induction are
// separate layers, not pitch-shifted WAV loops.
struct Voices {
    closed: [f32; TABLE],
    open: [f32; TABLE],
    intake: [f32; TABLE],
}
impl Voices {
    fn new(suv:bool) -> Self {
        let mut closed = [0.; TABLE];
        let mut open = [0.; TABLE];
        let mut intake = [0.; TABLE];
        let ports = [1., 0.92, 1.04, 0.89, 0.97, 1.01, 0.94, 0.98, 1.05, 0.91];
        let v8_ports=[1.,0.84,0.95,0.86,1.04,0.94,0.86,1.0];
        let ports:&[f32]=if suv{&v8_ports}else{&ports};
        for h in 1..=42 {
            let k = h as f32;
            let mut ex = (0., 0.);
            let mut ind = (0., 0.);
            for (c, &gain) in ports.iter().enumerate() {
                // Bank A fires at .0/.2/.4/.6/.8; bank B follows 90° later.
                // The remaining gap is 54°. Tiny fixed port offsets are
                // acoustic path lengths; the firing timing remains exact.
                let fire = if suv{c as f32*0.125}else{(c / 2) as f32 * 0.2 + if c % 2 == 1 { 0.125 } else { 0. }};
                let offset = [0., 0.0010, -0.0008, 0.0004, -0.0005][c / 2];
                let bank_b=if suv{[false,true,false,true,true,false,true,false][c]}else{c%2==1};
                let e = TAU * k * (fire + offset + if bank_b{if suv{0.007}else{0.003}}else{0.});
                let i = TAU * k * (fire + 0.075 - offset);
                ex.0 += gain * e.cos();
                ex.1 -= gain * e.sin();
                // The induction paths don't combine in exactly the same way.
                let bank = if bank_b{if suv{0.56}else{0.64}}else{1.};
                ind.0 += gain * bank * i.cos();
                ind.1 -= gain * bank * i.sin();
            }
            // Finite pressure-rise and decay; width and damping-dependent
            // spectra. Broad impulse at closed throttle, sharper pulse
            // when the bypass is open. A low-order return pressure prevents
            // a thin high-register tone at idle.
            let closed_gain = (-0.5 * (TAU * 0.022 * k).powi(2)).exp()
                * (0.64 + 0.36 / (1. + k * 0.22));
            let open_gain = (-0.5 * (TAU * 0.010 * k).powi(2)).exp()
                * (0.50 + 0.50 / (1. + k * 0.085));
            let intake_gain = (-0.5 * (TAU * 0.015 * k).powi(2)).exp()
                * (k / (k + 6.));
            let ex_lag = (k / 19.).atan();
            let closed_lag = ex_lag + (k / 9.).atan();
            let in_lag = (k / 12.).atan();
            for j in 0..TABLE {
                let p = TAU * k * j as f32 / TABLE as f32;
                let cp = p - closed_lag;
                closed[j] += (ex.0 * cp.cos() - ex.1 * cp.sin()) * closed_gain;
                let op = p - ex_lag;
                open[j] += (ex.0 * op.cos() - ex.1 * op.sin()) * open_gain;
                let ip = p - in_lag;
                intake[j] += (ind.0 * ip.cos() - ind.1 * ip.sin()) * intake_gain;
            }
        }
        // Equal perceived energy at the crossfade; pressure retains its
        // non-sinusoidal crest factor. The DC component is explicitly absent.
        for t in [&mut closed, &mut open, &mut intake] {
            let energy = t.iter().map(|x| x * x).sum::<f32>() / TABLE as f32;
            let scale = 0.42 / energy.sqrt().max(0.0001);
            for v in t.iter_mut() {
                *v *= scale;
            }
        }
        Self { closed, open, intake }
    }
    #[inline]
    fn sample(table: &[f32; TABLE], phase: f32) -> f32 {
        let index = phase * TABLE as f32;
        let i = index as usize & (TABLE - 1);
        let next = (i + 1) & (TABLE - 1);
        let a = index - index.floor();
        table[i] + (table[next] - table[i]) * a
    }
}

#[derive(Default)]
struct Band {
    z1: f32,
    z2: f32,
}
#[derive(Clone, Copy)]
struct BandCoeffs {
    b0: f32,
    a1: f32,
    a2: f32,
}
impl BandCoeffs {
    fn new(hz: f32, q: f32, rate: f32) -> Self {
        let w = TAU * hz.min(rate * 0.42) / rate;
        let a = w.sin() / (2. * q);
        let a0 = 1. + a;
        Self { b0: a / a0, a1: -2. * w.cos() / a0, a2: (1. - a) / a0 }
    }
}
impl Band {
    #[inline]
    fn tick(&mut self, x: f32, c: BandCoeffs) -> f32 {
        // Transposed DF2, constant peak gain band-pass, stable at all
        // supported sample rates. Suppress subnormal tails in silent loops.
        let y = self.z1 + c.b0 * x;
        self.z1 = self.z2 - c.a1 * y;
        self.z2 = -c.b0 * x - c.a2 * y;
        y
    }
}
#[inline]
fn lp(s: &mut f32, input: f32, a: f32) -> f32 {
    *s += (input - *s) * a;
    *s
}
#[inline]
fn alpha(hz: f32, rate: f32) -> f32 {
    1. - (-TAU * hz / rate).exp()
}
#[inline]
fn approach(s: &mut f32, v: f32, rise: f32, fall: f32) {
    *s += (v - *s) * if v > *s { rise } else { fall };
}
#[inline]
fn sat(v: f32) -> f32 {
    // Gentle peak compression rather than clipping. Unity is unreachable;
    // near zero this is essentially linear.
    v / (1. + v.abs())
}
#[inline]
fn noise(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    (*seed as i32) as f32 / 2147483648.
}

pub struct Synth {
    premium:v10::Premium,
    v8:Voices,
    phase: f32,
    pulse_cell: u32,
    pulse_gain: f32,
    pulse_target: f32,
    rpm: f32,
    gas: f32,
    pedal: f32,
    lift: f32,
    cut: f32,
    rumble: f32,
    cabin: f32,
    cabin_filter: f32,
    cabin_low: f32,
    slow: f32,
    body: f32,
    mid: f32,
    bright: f32,
    grit_low: f32,
    side_low: f32,
    speed: f32,
    dirt: f32,
    stone:f32,
    mud:f32,
    water:f32,
    snow:f32,ice:f32,storm:f32,
    wet: f32,
    skid: f32,
    gain: f32,
    exhaust_filter: f32,
    pipe: [f32; PIPE],
    pipe_at: usize,
    tire_a: Band,
    tire_b: Band,
    road_band: Band,
    random: u32,
    side_random: u32,
    last_hit: f32,
    hit_kind: u32,
    strike: f32,
    hit_phase: f32,
    last_cut: f32,
    pop: f32,
    pop_phase: f32,
    grit: f32,
    prev_out: f32,
    dc: f32,
}
impl Default for Synth {
    fn default() -> Self {
        Self {
            premium:v10::Premium::default(),v8:Voices::new(true), phase: 0., pulse_cell: 0, pulse_gain: 1.,
            pulse_target: 1., rpm: 930., gas: 0., pedal: 0.,
            lift: 0., cut: 0., rumble: 0., cabin: 0., cabin_filter: 0.,
            cabin_low: 0., slow: 0., body: 0., mid: 0., bright: 0.,
            grit_low: 0., side_low: 0., speed: 0., dirt: 0., stone:0.,mud:0.,water:0.,snow:0.,ice:0.,storm:0.,wet: 0.,
            skid: 0., gain: 0., exhaust_filter: 0., pipe: [0.; PIPE], pipe_at: 0,
            tire_a: Band::default(), tire_b: Band::default(), road_band: Band::default(),
            random: 0x7fc31128, side_random: 0xe1410ab1,
            last_hit: 0., hit_kind: 0, strike: 0., hit_phase: 0., last_cut: 0.,
            pop: 0., pop_phase: 0., grit: 0., prev_out: 0., dc: 0.,
        }
    }
}

impl Synth {
    pub fn fill(&mut self, out: &mut [f32], rate: f32) {
        self.fill_channels(out, rate, 1)
    }

    /// Interleaved L/R, as used by the Android device callback.
    pub fn fill_stereo(&mut self, out: &mut [f32], rate: f32) {
        self.fill_channels(out, rate, 2)
    }

    fn fill_channels(&mut self, out: &mut [f32], rate: f32, channels: usize) {
        if !rate.is_finite() || !(8_000. ..=192_000.).contains(&rate) || !(1..=2).contains(&channels) {
            out.fill(0.);
            return;
        }
        let suv=ENGINE.load(Ordering::Relaxed)==1;
        let rpm = (RPM.load(Ordering::Relaxed) as f32).clamp(if suv{750.}else{850.},if suv{7100.}else{8500.});
        let load = (LOAD.load(Ordering::Relaxed) as f32 * 0.001).min(1.);
        let surface = SURFACE.load(Ordering::Relaxed);
        let ground = (surface & 255) as f32 / 255.;
        let gravel = ((surface >> 8) & 255) as f32 / 255.;
        let wet = ((surface >> 16) & 1) as f32;
        let cabin = ((surface >> 17) & 1) as f32;
        let stone=((surface>>18)&31)as f32/31.;
        let mud=((surface>>23)&31)as f32/31.;
        let water=((surface>>28)&15)as f32/15.;
        let winter=WINTER.load(Ordering::Relaxed);
        let snow=(winter&255)as f32/255.;
        let ice=((winter>>8)&255)as f32/255.;
        let storm=((winter>>16)&255)as f32/255.;
        let drive = DRIVE.load(Ordering::Relaxed);
        let throttle = (drive & 255) as f32 / 255.;
        let cut = ((drive >> 8) & 255) as f32 / 255.;
        let lift = (1. - throttle) * (1. - cut) * ((rpm - 1500.) / 3900.).clamp(0., 1.);
        let skid = (SKID.load(Ordering::Relaxed) as f32 * 0.01).min(1.);
        let speed = (SPEED.load(Ordering::Relaxed) as f32 * 0.1).min(120.);
        let gain = (VOLUME.load(Ordering::Relaxed) as f32).min(1.);
        let inv_rate = 1. / rate;
        let listener=LISTENER.load(Ordering::Relaxed);
        let view=if cabin>0.5{2}else{match listener&3{2=>0,x=>x}};
        let orbit=((listener>>8)as u16 as i16)as f32*0.001;
        let premium=if suv{None}else{Some(v10::Block::new(rate,view,orbit))};
        if !suv{self.premium.inputs(rpm,throttle,cut,load,gain);}

        // Once-per-block coefficients. No allocation, lock or I/O in the
        // device callback, with sample-rate independent envelopes/filters.
        let pitch_a = alpha(22., rate);
        let gas_a = alpha(18., rate);
        let gas_down = alpha(29., rate);
        let pedal_a = alpha(13., rate);
        let cut_a = alpha(46., rate);
        let skid_a = alpha(18., rate);
        let slow_a = alpha(10., rate);
        let speed_a = alpha(5., rate);
        let gain_a = alpha(24., rate);
        let noise_slow_a = alpha(19., rate);
        let pulse_a = alpha(235., rate);
        let body_a = alpha(125., rate);
        let mid_a = alpha(900., rate);
        let bright_a = alpha(5200., rate);
        let grit_a = alpha(2150., rate);
        let side_a = alpha(1350., rate);
        let cab_a = alpha(if suv{990.}else{1360.}, rate);
        let cab_b = alpha(145., rate);
        let dc_a = 1. - alpha(18., rate);
        let ex_closed_a = alpha(1350., rate);
        let ex_open_a = alpha(4700., rate);
        let tire_a = BandCoeffs::new(850. + speed * 4. + skid * 240., 1.8, rate);
        let tire_b = BandCoeffs::new(1740. + speed * 7., 2.4, rate);
        let road_band = BandCoeffs::new(195. + speed * 3.5, 0.9, rate);
        let tap1 = (0.00135 * rate).round() as usize;
        let tap2 = (0.00290 * rate).round() as usize;
        let pop_decay = (-35. * inv_rate).exp();
        let grit_decay = (-85. * inv_rate).exp();

        // Rising edges trigger exactly once per new event rather than once
        // per game update. Remember the material until its impact has faded.
        let event = HIT.load(Ordering::Relaxed);
        let level = ((event & 65535) as f32 * 0.001).min(1.4);
        if gain > 0. && level > self.last_hit + 0.045 {
            self.strike = (self.strike * 0.25 + level).min(1.4);
            self.hit_kind = event >> 16;
            self.hit_phase = 0.;
        }
        self.last_hit = level;
        let (tone, ring, decay) = match self.hit_kind {
            1 => (116., 0.20, 14.), // metal rail: low body plus brief metallic ringing
            2 => (138., 0.16, 20.),
            3 => (87., 0.06, 23.), // wood: dull knock and splinters
            _ => (71., 0.025, 26.), // masonry: short, heavy thump
        };
        let strike_fade = (-decay / rate).exp();
        if suv && gain > 0. && cut > self.last_cut + 0.30 && rpm > 3100. {
            self.pop = self.pop.max(0.22 + self.gas * 0.45 + throttle * 0.16);
            self.pop_phase = 0.;
        }
        self.last_cut = cut;
        if gain == 0. {
            self.pop = 0.;
            self.strike = 0.;
        }

        // Device callbacks are whole frames; handle a short caller buffer
        // safely as well, without leaving a stale value in its trailing slot.
        let whole = out.len() / channels * channels;
        out[whole..].fill(0.);
        for frame in out[..whole].chunks_exact_mut(channels) {
            lp(&mut self.rpm, rpm, pitch_a);
            approach(&mut self.gas, load, gas_a, gas_down);
            lp(&mut self.pedal, throttle, pedal_a);
            lp(&mut self.lift, lift, slow_a);
            lp(&mut self.cut, cut, cut_a);
            lp(&mut self.cabin, cabin, slow_a);
            lp(&mut self.rumble, ground, slow_a);
            lp(&mut self.dirt, gravel, slow_a);
            lp(&mut self.stone,stone,slow_a);lp(&mut self.mud,mud,slow_a);lp(&mut self.water,water,slow_a);
            lp(&mut self.wet, wet, slow_a);
            lp(&mut self.snow,snow,slow_a);lp(&mut self.ice,ice,slow_a);lp(&mut self.storm,storm,slow_a);
            lp(&mut self.skid, skid, skid_a);
            lp(&mut self.speed, speed, speed_a);
            lp(&mut self.gain, gain, gain_a);

            let n = noise(&mut self.random);
            let slow = lp(&mut self.slow, n, noise_slow_a);
            let body = lp(&mut self.body, n, body_a);
            let mid = lp(&mut self.mid, n, mid_a);
            let bright = lp(&mut self.bright, n, bright_a);
            let diff = bright - mid;
            let (motor,crack,ind,engine_width)=if let Some(c)=premium.as_ref(){
                let f=self.premium.tick(c,self.rpm,self.gas,self.pedal,self.cut,slow,n,body,mid,bright);
                (f.motor,f.crack,f.induction,f.stereo)
            }else{
            let rev=((self.rpm-780.)/6300.).clamp(0.,1.);
            let opening = (self.gas * 0.78 + self.pedal * 0.25 + rev * 0.24).clamp(0., 1.);
            let flow = 0.18 + opening * 0.82;
            // Slight pressure irregularity at idle, vanishing toward high
            // revs. The integral crank phase stays continuous through shifts.
            self.phase += self.rpm * (1. + slow * (0.58 - 0.51 * rev)) * inv_rate / 120.;
            if self.phase >= 1. { self.phase -= 1.; }
            let p = self.phase;
            let voice=&self.v8;
            let muted=Voices::sample(&voice.closed,p);
            let raw=Voices::sample(&voice.open,p);
            let ind=Voices::sample(&voice.intake,p);
            // Small non-repeating cylinder-pressure differences, smoothed
            // over a millisecond so no digital clicks are introduced.
            let cell=(p*8.)as u32;
            if cell != self.pulse_cell {
                self.pulse_cell = cell;
                self.pulse_target = 1. + n * (0.16 - self.gas * 0.08);
            }
            lp(&mut self.pulse_gain, self.pulse_target, pulse_a);
            let pressure = (muted + (raw - muted) * opening) * self.pulse_gain;
            // Two damped outlet reflections have fixed *time* delays. This
            // gives a changing resonant colour as engine revs move, like
            // manifold/exhaust pipes rather than invariant electronic tones.
            let ahead = self.pipe[(self.pipe_at + PIPE - tap1.min(PIPE - 1)) & (PIPE - 1)];
            let far = self.pipe[(self.pipe_at + PIPE - tap2.min(PIPE - 1)) & (PIPE - 1)];
            self.pipe[self.pipe_at] = pressure + ahead * 0.09;
            self.pipe_at = (self.pipe_at + 1) & (PIPE - 1);
            let pipe = pressure + 0.22 * ahead - 0.13 * far;
            let exhaust = lp(&mut self.exhaust_filter, pipe, ex_closed_a + opening * (ex_open_a - ex_closed_a));
            let torque_gate = 1. - 0.40 * self.cut;
            let motor = exhaust * (0.135 + 0.40 * self.gas + 0.13 * self.pedal + self.lift * 0.07)
                * (1. + slow * 2.25) * torque_gate
                + ind * (0.015 + rev * rev * self.gas * 0.21 + self.pedal * 0.038) * torque_gate
                + (body - slow) * (0.055 + 0.14 * flow)
                + diff * (0.030 + 0.13 * flow) * (0.25 + pressure.abs().min(1.))
                + (n - bright) * (0.014 + rev * self.gas * 0.035);
            // Rare, short exhaust burble under high-rpm lift. The probability
            // is in events/sec, not samples or frames; no steady firecracker.
            if self.lift > 0.36 && self.pedal < 0.13 && self.pop < 0.025 && gain > 0.
                && n > 1. - (0.7 + self.lift * 1.8) * 2. * inv_rate
            {
                self.pop = (0.10 + rev * 0.19) * self.lift;
                self.pop_phase = 0.;
            }
            let mut crack = 0.;
            if self.pop > 0.001 {
                self.pop_phase += TAU * (112. + self.pop * 85.) * inv_rate;
                if self.pop_phase >= TAU { self.pop_phase -= TAU; }
                crack = self.pop * (0.34 * (mid - slow) + 0.27 * diff
                    + 0.23 * self.pop_phase.sin() + 0.10 * n);
                self.pop *= pop_decay;
            }

            (motor,crack,ind,(ahead-far)*(0.025+0.04*self.gas))
            };
            let speed_norm = (self.speed / 57.).clamp(0., 1.35);
            let rolling = (self.speed / 25.).clamp(0., 1.15);
            let road_texture = self.road_band.tick(n, road_band);
            let mut rush = (mid - body) * speed_norm * speed_norm * 0.26
                + (body - slow) * speed_norm * 0.24
                + road_texture * rolling * (0.075 + self.rumble * 0.18 + self.dirt * 0.13)
                + diff * rolling * (0.024 + self.wet * 0.092 + self.dirt * 0.040)
                + (mid - body) * 0.006; // quiet open-air bed while stationary
            // Gravel kicks/road irregularities are non-periodic and get denser
            // on loose surfaces. Wet asphalt adds broadband spray, not hiss
            // at a stop. Two resonant bands give scrub a broad rubber rasp.
            if self.dirt > 0.03 && n > 1. - 2. * (self.speed * (self.dirt*1.4+self.stone*3.2) * (1.-self.mud*0.35)).min(95.) * inv_rate {
                self.grit = (self.grit + 0.48 + 0.3 * self.rumble).min(1.);
            }
            let gravel_grain = lp(&mut self.grit_low, n, grit_a);
            rush += self.grit * rolling * self.dirt * (gravel_grain * (0.18+self.stone*0.22) + (n - bright) * 0.05);
            // Mud damps sharp grains; shallow pooled water produces an actual
            // short broad spray layer, driven by averaged contact depth.
            rush+=rolling*(self.mud*(body-slow)*0.17+self.water*((mid-body)*0.22+diff*0.30))*(0.45+0.55*self.speed.min(18.)/18.);
            // Broad, granular crunch and icy scrape replace dry rubber rasp
            // on winter contact. Gust noise is audible even at rest.
            let crunch=(body-slow)*0.19+(mid-body)*0.24+diff*0.041;
            rush+=rolling*self.snow*crunch*(0.64+slow*2.0)
                +rolling*self.ice*(mid-body)*0.055+self.storm*(body-slow)*0.16;
            self.grit *= grit_decay;
            let t1 = self.tire_a.tick(n, tire_a);
            let t2 = self.tire_b.tick(n, tire_b);
            let slip = self.skid * (0.60 + 0.40 * self.skid);
            let tire = slip * (1.-0.70*self.snow-0.24*self.ice).max(0.08) * (0.30 * (mid - body) + 0.37 * t1
                + 0.14 * (1. - 0.65 * self.dirt) * t2
                + diff * (0.12 + self.dirt * 0.10))
                * (0.68 + 0.32 * rolling.min(1.)) * (1. + 0.28 * slow);

            let mut thud = 0.;
            if self.strike > 0.0007 {
                self.hit_phase += tone * TAU * (1. + self.strike * 0.30) * inv_rate;
                if self.hit_phase >= TAU { self.hit_phase -= TAU; }
                thud = self.strike * (0.33 * self.hit_phase.sin()
                    + ring * (self.hit_phase * 5.).sin()
                    + (mid - slow) * 0.45 + diff * 0.21 * self.strike);
                self.strike *= strike_fade;
            }
            let outer = motor + crack + rush + tire + thud;
            let filtered = lp(&mut self.cabin_filter, outer, cab_a);
            let low = lp(&mut self.cabin_low, motor + thud, cab_b);
            // Cabin view lowers the outside wind and highs; low chassis
            // vibration and muffled mid-engine induction remain audible.
            let inside = if suv{filtered * 0.61 + low * 0.24 + ind * self.gas * 0.045 + thud * 0.08}
                else{filtered*0.64+low*0.31+ind*0.23+thud*0.08};
            let center = outer + (inside - outer) * self.cabin;
            let highpass = center - self.prev_out + dc_a * self.dc;
            self.prev_out = center;
            self.dc = highpass;
            // Soft headroom under the worst simultaneous collision, drift and
            // full throttle. Android stereo adds decorrelated air/road texture
            // and a small asymmetric exhaust reflection. Mono web stays centred.
            if channels == 2 {
                let ns = noise(&mut self.side_random);
                let side = lp(&mut self.side_low, ns, side_a);
                let width = (1. - self.cabin * 0.65) * (engine_width
                    + side * speed_norm * 0.08 + (ns - side) * slip * 0.025);
                frame[0] = self.gain * sat(highpass + width);
                frame[1] = self.gain * sat(highpass - width);
            } else {
                frame[0] = self.gain * sat(highpass);
            }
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
        fn AAudioStream_getSampleRate(s: H) -> i32;
        fn AAudioStream_getChannelCount(s: H) -> i32;
        fn AAudioStream_requestStart(s: H) -> i32;
        fn AAudioStream_requestStop(s: H) -> i32;
        fn AAudioStream_close(s: H) -> i32;
    }
    unsafe extern "C" fn callback(stream: H, user: H, data: H, n: i32) -> i32 {
        if n > 0 {
            // Honour the actual negotiated device format instead of assuming
            // 48 kHz and mono. AAudio reports these fields without blocking.
            let channels = AAudioStream_getChannelCount(stream).max(1) as usize;
            let rate = AAudioStream_getSampleRate(stream) as f32;
            (*user.cast::<Synth>()).fill_channels(
                std::slice::from_raw_parts_mut(data.cast(), n as usize * channels),
                rate,
                channels,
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
            AAudioStreamBuilder_setChannelCount(b, 2);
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
    // At 6000 rpm a V10 cycle is 50 Hz: odd-fire bank order = 250 Hz,
    // firing order = 500 Hz. The old V8's 8th order would be 400 Hz.
    car.rpm = 6000.;
    car.engine_load = 0.8;
    car.throttle = 0.9;
    audio.update(&car, false, false, false);
    let mut v10 = Synth::default();
    let mut pcm = vec![0.; 48000];
    v10.fill(&mut pcm, 48000.);
    let power = |freq:f32| {
        let mut i = 0.;
        let mut q = 0.;
        for (n, v) in pcm[12000..].iter().enumerate() {
            let p = TAU * freq * n as f32 / 48000.;
            i += *v * p.sin();
            q += *v * p.cos();
        }
        i*i + q*q
    };
    assert!(power(250.) + power(500.) > power(400.) * 8.,
        "V10 bank/firing orders must dominate the old V8 order");
    car.skid = 1.;
    car.impact = 1.;
    car.shift_pulse = 1.;
    car.roughness = 1.;
    car.road_noise = 1.;
    car.vel = glam::Vec2::new(45., 0.);
    for rate in [16000., 44100., 48000., 96000.] {
        audio.update(&car, false, false, true);
        let mut intense = Synth::default();
        let mut s = vec![0.; 4097];
        intense.fill_stereo(&mut s, rate);
        assert!(s.iter().all(|x| x.is_finite() && x.abs() <= 1.));
        assert_eq!(s[4096], 0.);
        assert!(s.chunks_exact(2).any(|f| (f[0] - f[1]).abs() > 0.001),
            "stereo ambience must not be dual mono");
    }
    car.impact=0.;car.shift_pulse=0.;car.skid=0.;
    car.vel=glam::Vec2::new(16.,0.);
    car.rpm=2500.;car.engine_load=0.18;car.roughness=0.7;car.road_noise=0.6;
    let mut dry=vec![0.;24000];let mut mud=vec![0.;24000];
    car.stone_mix=0.75;car.mud_mix=0.;car.water_mix=0.;
    audio.update(&car,false,false,false);Synth::default().fill(&mut dry,48000.);
    car.stone_mix=0.1;car.mud_mix=0.82;car.water_mix=0.9;
    audio.update(&car,false,false,true);Synth::default().fill(&mut mud,48000.);
    let difference=dry.iter().zip(&mud).map(|(a,b)|(a-b).abs()).sum::<f32>()/dry.len()as f32;
    assert!(difference>0.002&&mud.iter().all(|v|v.is_finite()&&v.abs()<=1.));
    audio.quiet();
    v10.fill(&mut pcm, 48000.);
    assert!(pcm[24000..].iter().all(|x| x.abs() < 0.0001));
    v10.fill(&mut pcm, f32::NAN);
    assert!(pcm.iter().all(|x| *x == 0.));
}

#[cfg(test)]
#[test]
fn x6_even_fire_v8_voice_is_not_the_panther_v10(){
    let v8=Voices::new(true);let v10=Voices::new(false);
    let power=|table:&[f32;TABLE],h:f32|{
        let mut a=0.;let mut b=0.;
        for(i,&v)in table.iter().enumerate(){let p=TAU*h*i as f32/TABLE as f32;a+=v*p.cos();b+=v*p.sin();}
        a*a+b*b
    };
    assert!(power(&v8.open,8.)>8.*power(&v8.open,10.));
    assert!(power(&v10.open,10.)>8.*power(&v10.open,8.));
    assert!(v8.open.iter().all(|x|x.is_finite()));
}
