//! VEYRA V10 acoustic model. Original procedural SFX, no imported recordings.
//! Crank-synchronous odd firing, separate cylinder banks, valve-controlled
//! exhaust and fixed-time acoustic pipes, induction, mechanical texture, and
//! deliberately finite lift/shift events. All parameters supplied by gameplay.
//! No allocation, locking, I/O, or per-sample transcendental calls in tick.
use super::{alpha, lp, noise, Band, BandCoeffs, Voices, PIPE, TABLE, TAU};

struct BankTables {
    shut: [f32; TABLE],
    open: [f32; TABLE],
}
impl BankTables {
    fn empty() -> Self { Self { shut: [0.; TABLE], open: [0.; TABLE] } }
}
struct Tables {
    banks: [BankTables; 2],
    intake: [f32; TABLE],
}
impl Tables {
    fn new() -> Self {
        let mut t = Self { banks: [BankTables::empty(),BankTables::empty()],intake:[0.;TABLE] };
        // Successive fires are separated by 90 and 54 crank degrees in a
        // 720-degree cycle. Same-bank intervals remain exactly 144 degrees.
        // Per-port acoustic offsets are small and do not alter crank timing.
        let weights = [[1.,0.96,1.035,0.92,1.015],[0.955,1.035,0.94,1.045,0.98]];
        let ports = [[0.,0.0007,-0.0004,0.0009,-0.0006],[0.0006,-0.0008,0.0003,0.,0.0009]];
        for h in 1..=43 {
            let k=h as f32;
            let mut c=[0.;2]; let mut s=[0.;2];
            let mut ic=0.;let mut is=0.;
            for bank in 0..2 {
                for cyl in 0..5 {
                    let fire=cyl as f32*0.2+bank as f32*0.125;
                    let p=TAU*k*(fire+ports[bank][cyl]);
                    c[bank]+=weights[bank][cyl]*p.cos();
                    s[bank]+=weights[bank][cyl]*p.sin();
                    let i=TAU*k*(fire+0.48+ports[bank][cyl]*0.55);
                    let weight=weights[bank][cyl]*(if bank==0{1.}else{0.80});
                    ic+=weight*i.cos(); is+=weight*i.sin();
                }
            }
            // The pressure pulse has a finite leading edge and a much slower
            // relaxation, not a symmetric sine or square wave. Muffler
            // bypass broadens the band under load. The 43rd cycle harmonic
            // is <3.1kHz at 8500rpm, below Nyquist even at 8kHz.
            let shut_amp=(-0.5*(TAU*k*0.0185).powi(2)).exp()/(1.+(k/13.).powi(2)).sqrt();
            let open_amp=(-0.5*(TAU*k*0.0072).powi(2)).exp()/(1.+(k/27.).powi(2)).sqrt();
            let intake_amp=(-0.5*(TAU*k*0.0108).powi(2)).exp()*(k/(k+5.5))/(1.+(k/35.).powi(2)).sqrt();
            let shut_lag=(k/5.5).atan()+(k/22.).atan();
            let open_lag=(k/11.).atan();
            let in_lag=(k/18.).atan();
            for j in 0..TABLE {
                let p=TAU*k*j as f32/TABLE as f32;
                for b in 0..2 {
                    let q=p-shut_lag;let r=p-open_lag;
                    t.banks[b].shut[j]+=(c[b]*q.cos()+s[b]*q.sin())*shut_amp;
                    t.banks[b].open[j]+=(c[b]*r.cos()+s[b]*r.sin())*open_amp;
                }
                let q=p-in_lag;
                t.intake[j]+=(ic*q.cos()+is*q.sin())*intake_amp;
            }
        }
        // Normalize combined bank power, not the individual pulses. Retain
        // the characteristic non-sinusoidal peak envelope and bank imbalance.
        for open in [false,true] {
            let energy=(0..TABLE).map(|j|{
                let x=if open{t.banks[0].open[j]+t.banks[1].open[j]}else{t.banks[0].shut[j]+t.banks[1].shut[j]};
                x*x*0.25
            }).sum::<f32>()/TABLE as f32;
            let scale=0.51/energy.sqrt().max(1e-6);
            for b in &mut t.banks { for v in if open{&mut b.open}else{&mut b.shut} { *v*=scale; } }
        }
        let e=t.intake.iter().map(|x|x*x).sum::<f32>()/TABLE as f32;
        for v in &mut t.intake { *v*=0.43/e.sqrt().max(1e-6); }
        t
    }
}

// Delay taps are fixed seconds, not crank angle, so the exhaust coloration
// sweeps physically through orders with RPM instead of one fixed waveform.
struct Pipe {
    ring: [f32; PIPE],
    cursor: usize,
    filter: f32,
    shutter: f32,
}
impl Default for Pipe { fn default()->Self{Self{ring:[0.;PIPE],cursor:0,filter:0.,shutter:0.}} }
impl Pipe {
    #[inline]
    fn tick(&mut self,x:f32,tap1:usize,tap2:usize,open:f32,c:&Block)->f32{
        let a=self.ring[(self.cursor+PIPE-tap1)&(PIPE-1)];
        let b=self.ring[(self.cursor+PIPE-tap2)&(PIPE-1)];
        self.ring[self.cursor]=x+a*0.13-b*0.045;
        self.cursor=(self.cursor+1)&(PIPE-1);
        // Closed-valve path remains warm; open path adds a different direct
        // and reflected pressure, keeping broad sound rather than a buzz.
        let muffled=lp(&mut self.shutter,x+0.25*a-0.10*b,c.closed_filter);
        let free=lp(&mut self.filter,x+0.31*a-0.16*b,c.open_filter);
        muffled+(free-muffled)*open
    }
}
struct Crackle {
    energy:f32, age:f32, duration:f32, seed:u32,
    low:Band, snap:Band, tail:f32,
}
impl Default for Crackle{
    fn default()->Self{Self{energy:0.,age:1.,duration:0.075,seed:0xc2ea20b1,low:Band::default(),snap:Band::default(),tail:0.}}
}
impl Crackle {
    fn trigger(&mut self, level:f32, duration:f32){
        self.energy=level.max(self.energy*0.35).clamp(0.,0.75);
        self.duration=duration;self.age=0.;
    }
    #[inline]
    fn tick(&mut self,c:&Block)->f32{
        let n=noise(&mut self.seed);
        let active=self.age<self.duration;
        // Finite 0.5ms pressure rise, broad 1–4ms transient, short muffler
        // resonant decay. No single oscillator, no gunshot recording.
        let attack=(self.age*2000.).min(1.);
        let impulse=if active{self.energy*attack*(1.-self.age/self.duration).max(0.).powi(3)}else{0.};
        self.age=(self.age+c.dt).min(1.);
        let low=self.low.tick(impulse*(n*0.52+0.48),c.pop_low);
        let snap=self.snap.tick(impulse*n,c.pop_high);
        let tail=lp(&mut self.tail,impulse*n,c.pop_tail);
        1.65*low+1.28*snap+tail*0.65
    }
}
pub(super) struct Block {
    dt:f32, valve_a:f32, pulse_a:f32, rpm_noise_a:f32, listen_a:f32,
    closed_filter:f32,open_filter:f32,bass_a:f32,intake_a:f32,texture_a:f32,
    body:BandCoeffs,chest:BandCoeffs,intake_body:BandCoeffs,
    pop_low:BandCoeffs,pop_high:BandCoeffs,pop_tail:f32,
    block_low:BandCoeffs,block_high:BandCoeffs,block_mid:BandCoeffs,grain_decay:f32,
    taps:[[usize;2];2],
    attenuation:f32,front:f32,pan:f32,
}
impl Block {
    pub(super) fn new(rate:f32,view:u32,orbit:f32)->Self{
        let tap=|s:f32| (s*rate).round().clamp(1.,(PIPE-1)as f32)as usize;
        // Rear-mid engine and rear exhaust. Camera 0 = close chase, 1 =
        // far chase, 2 = seated, 3 = hood. Manual orbit changes relative
        // directivity but keeps movement smooth. Sound is not exaggerated
        // by camera collision retraction or frame-rate variation.
        let facing=orbit.cos();
        let front=if view==3{0.86}else if view==2{0.18}else{(1.-facing)*0.5};
        let attenuation=match view{1=>0.84,3=>0.84,_=>1.0};
        let pan=if view==2{-0.13}else{orbit.sin()*0.28};
        Self{
            dt:1./rate,valve_a:alpha(8.,rate),pulse_a:alpha(300.,rate),
            rpm_noise_a:alpha(5.8,rate),listen_a:alpha(9.,rate),
            closed_filter:alpha(1050.,rate),open_filter:alpha(4100.,rate),
            bass_a:alpha(225.,rate),intake_a:alpha(3300.,rate),texture_a:alpha(650.,rate),
            body:BandCoeffs::new(113.,0.82,rate),chest:BandCoeffs::new(355.,0.75,rate),
            intake_body:BandCoeffs::new(790.,0.83,rate),
            pop_low:BandCoeffs::new(150.,0.95,rate),pop_high:BandCoeffs::new(1620.,0.92,rate),
            pop_tail:alpha(760.,rate),
            block_low:BandCoeffs::new(455.,1.10,rate),block_high:BandCoeffs::new(1080.,0.93,rate),block_mid:BandCoeffs::new(234.,0.93,rate),grain_decay:(-410./rate).exp(),
            taps:[[tap(0.00160),tap(0.00386)],[tap(0.00192),tap(0.00428)]],
            attenuation,front,pan,
        }
    }
}
pub(super) struct VoiceFrame{pub motor:f32,pub crack:f32,pub induction:f32,pub stereo:f32}
pub(super) struct Premium {
    tables:Tables,pipes:[Pipe;2],
    phase:f32,cell:[u8;2],pulse:[f32;2],target:[f32;2],seed:u32,
    rpm_noise:f32,valve:f32,bass:f32,intake:f32,texture:f32,
    body:Band,chest:Band,intake_body:Band,
    block_low:Band,block_high:Band,block_mid:Band,grain:[f32;2],lift_armed:bool,overrun:bool,
    last_cut:f32,energy_memory:f32,
    pending:f32,pending_level:f32,bursts:u8,cooldown:f32,pop:Crackle,
    attenuation:f32,front:f32,pan:f32,
}
impl Default for Premium{
    fn default()->Self{Self{
        tables:Tables::new(),pipes:[Pipe::default(),Pipe::default()],
        phase:0.,cell:[0;2],pulse:[1.;2],target:[1.;2],seed:0x6da8ca13,
        rpm_noise:0.,valve:0.,bass:0.,intake:0.,texture:0.,
        body:Band::default(),chest:Band::default(),intake_body:Band::default(),
        block_low:Band::default(),block_high:Band::default(),block_mid:Band::default(),grain:[0.;2],lift_armed:false,overrun:false,
        last_cut:0.,energy_memory:0.,pending:0.,pending_level:0.,bursts:0,cooldown:0.,pop:Crackle::default(),
        attenuation:1.,front:0.,pan:0.,
    }}
}
impl Premium{
    pub(super) fn inputs(&mut self,rpm:f32,throttle:f32,cut:f32,_load:f32,gain:f32){
        if gain<=0.{
            self.bursts=0;self.pending=0.;self.pop.energy=0.;self.energy_memory=0.;self.lift_armed=false;
            self.last_cut=cut;
            return;
        }
        let hot=((rpm-3400.)/4200.).clamp(0.,1.);
        if throttle>0.46 {self.lift_armed=true;}
        // Trigger on actual DCT shift edge, not an animation timer. The
        // explosion is tiny under light load, absent under braking/idle.
        if cut>self.last_cut+0.30&&hot>0.&&self.energy_memory>0.32&&throttle>0.42{
            let e=(0.20+0.40*self.energy_memory)*hot;
            self.pending_level=e;self.pending=0.018;self.bursts=if hot>0.72&&self.energy_memory>0.64{2}else{1};
            self.overrun=false;self.cooldown=0.;
        }else if self.lift_armed&&throttle<0.13&&cut<0.18&&hot>0.08&&self.energy_memory>0.35{
            self.pending_level=(0.18+0.26*self.energy_memory)*hot;
            self.pending=0.050;self.bursts=if hot>0.60{3}else{2};self.cooldown=0.;self.lift_armed=false;self.overrun=true;
        }
        // A new acceleration cancels an old overrun burst, not the short
        // pop accompanying the current real gear cut.
        if throttle>0.35&&self.overrun{self.bursts=0;self.overrun=false;}
        if throttle<0.13&&cut<0.18&&(hot<=0.08||self.energy_memory<=0.35){self.lift_armed=false;}
        self.last_cut=cut;
    }
    #[inline]
    pub(super) fn tick(&mut self,c:&Block,rpm:f32,gas:f32,pedal:f32,cut:f32,slow:f32,n:f32,body_noise:f32,mid:f32,bright:f32)->VoiceFrame{
        let rev=((rpm-930.)/7570.).clamp(0.,1.);
        // Acoustic idle loping is minute speed variation, integrated in
        // phase rather than a discontinuous vibrato or RPM teleport.
        let jitter=lp(&mut self.rpm_noise,n,c.rpm_noise_a);
        self.phase+=rpm*c.dt/120.*(1.+jitter*(0.39-0.36*rev));
        if self.phase>=1.{self.phase-=1.;}
        let p=self.phase;
        let throttle=(gas*0.76+pedal*0.26).clamp(0.,1.);
        let valve_goal=((throttle-0.18)*1.24+rev*0.15+pedal*rev*0.18).clamp(0.,1.);
        let v=lp(&mut self.valve,valve_goal,c.valve_a);
        let memory_a=if throttle>self.energy_memory{c.valve_a}else{c.rpm_noise_a*0.055};
        lp(&mut self.energy_memory,throttle,memory_a);
        let mut bank=[0.;2];let mut block_pressure=0.;
        for b in 0..2{
            let q=if b==0{p}else{let k=p+0.875;if k>=1.{k-1.}else{k}};
            let cell=(q*5.)as u8;
            if cell!=self.cell[b]{
                self.cell[b]=cell;
                self.target[b]=1.+noise(&mut self.seed)*(0.22-0.12*throttle);
                self.grain[b]=self.target[b];
            }
            let pulse=lp(&mut self.pulse[b],self.target[b],c.pulse_a);
            let t=&self.tables.banks[b];
            let a=Voices::sample(&t.shut,p);let z=Voices::sample(&t.open,p);
            let pressure=(a+(z-a)*v)*pulse;
            // Per-bank pressure follows real ignition interruption, then
            // rapidly recovers instead of leaving a continuous high-rev hum.
            let torque_gate=1.-cut*(0.62+0.20*pedal);
            block_pressure+=z*pulse*torque_gate*0.50;
            bank[b]=self.pipes[b].tick(pressure*torque_gate,c.taps[b][0],c.taps[b][1],v,c);
        }
        let pressure=(bank[0]+bank[1])*0.50;
        let bass=lp(&mut self.bass,pressure,c.bass_a);
        let body=self.body.tick(pressure,c.body);
        let chest=self.chest.tick(pressure,c.chest);
        let intake_src=Voices::sample(&self.tables.intake,p);
        let intake=lp(&mut self.intake,intake_src,c.intake_a);
        let intake_body=self.intake_body.tick(intake_src,c.intake_body);
        let texture=lp(&mut self.texture,n,c.texture_a);
        let turbulence=(mid-body_noise)*0.66+(bright-mid)*0.34;
        let air=(0.04+0.18*throttle)*(0.3+pressure.abs().min(1.0)*0.9);
        // Amplitude and spectral tilt are separate from RPM. The pressure
        // train survives low-speed creep with audible body resonance; burst
        // rasp grows with torque, not as an unrelated white-noise layer.
        let exhaust_amp=0.153+0.49*gas+0.11*pedal+0.062*v;
        let ex=(pressure*0.70+bass*(0.46-0.18*rev)+body*0.24+chest*(0.25+v*0.16))*exhaust_amp;
        // The actual low-RPM pressure pulses also excite the engine block
        // and valve train. This adds audible midrange to idle on phone
        // speakers without adding a separate unpitched whine.
        let grains=(self.grain[0]+self.grain[1])*(0.58+n*0.42);
        for g in &mut self.grain{*g*=c.grain_decay;}
        let block_low=self.block_low.tick(grains*0.66+block_pressure*0.55,c.block_low);
        let block_high=self.block_high.tick(grains*0.76+block_pressure*block_pressure.abs()*0.32,c.block_high);
        // Missing-fundamental support: naturally related block harmonics,
        // not added bass oscillators (small phone speakers lose 40–80 Hz).
        let block_mid=self.block_mid.tick(block_pressure+pressure*pressure.abs()*0.32,c.block_mid);
        let mechanical=(body_noise-slow)*(0.105-0.048*rev+0.057*throttle)+texture*(0.021+0.023*pedal)
            +(block_low*0.32+block_high*0.11+block_mid*0.24*(1.-rev))*(1.-0.55*rev)*(0.88+throttle*0.30)*(1.-cut*0.55);
        let rasp=turbulence*air*(0.82+rev*0.65);
        // Turbo/intake only under demanded air flow, not a constant whistle.
        // Top-end induction provides the recognisable V10 howl through
        // phase-locked acoustic orders with a wide intake resonant band.
        let ind_amp=0.029+pedal*0.042+gas*(0.052+rev*rev*0.17);
        let induction=(intake*0.82+intake_body*0.46)*ind_amp*(1.-cut*0.66);
        let a=lp(&mut self.attenuation,c.attenuation,c.listen_a);
        let front=lp(&mut self.front,c.front,c.listen_a);
        let pan=lp(&mut self.pan,c.pan,c.listen_a);
        // Bonnet/front orbit attenuates rear outlets while induction and
        // block vibration are still audible. Tail pipes maintain small
        // physical stereo asymmetry; no artificial ping-pong widening.
        let motor=a*(ex*(1.-front*0.48)+induction*(1.+front*0.46)+mechanical+rasp*(1.-front*0.35));
        self.cooldown=(self.cooldown-c.dt).max(0.);
        if self.bursts>0{
            self.pending-=c.dt;
            if self.pending<=0.&&self.cooldown<=0.{
                let r=noise(&mut self.seed);
                self.pop.trigger(self.pending_level*(0.90+0.11*r),0.055+0.025*(r+1.));
                self.bursts-=1;self.pending=0.115+0.08*(r+1.);self.pending_level*=0.66;
                self.cooldown=0.095;
            }
        }
        let crack=self.pop.tick(c)*a*(1.-front*0.5);
        let stereo=a*((bank[0]-bank[1])*(0.019+0.030*v)*(1.-front*0.5)+motor*pan*0.26+crack*pan*0.22);
        VoiceFrame{motor,crack,induction,stereo}
    }
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]
 fn banks_keep_exact_odd_fire_order_and_finite_pressure(){
  let t=Tables::new();
  let power=|k:f32|{
   let mut a=0.;let mut b=0.;
   for j in 0..TABLE{let x=t.banks[0].open[j]+t.banks[1].open[j];let p=TAU*k*j as f32/TABLE as f32;a+=x*p.cos();b+=x*p.sin();}
   a*a+b*b
  };
  assert!(power(5.)+power(10.)>80.*power(8.));
  for bank in t.banks{assert!(bank.open.iter().chain(&bank.shut).all(|x|x.is_finite()));}
 }
}

#[cfg(test)]
mod behavior {
    use super::*;
    fn frames(p:&mut Premium,b:&Block,rate:f32,secs:f32,rpm:f32,gas:f32,pedal:f32,cut:f32)
        ->(usize,f32,f32) {
        let mut seed=0x91acfbe2;let mut events=0;let mut power=0.;let mut peak=0f32;
        let count=(rate*secs)as usize;
        for i in 0..count {
            let old=p.pop.age; let n=noise(&mut seed);
            let f=p.tick(b,rpm,gas,pedal,cut,0.,n,n*0.05,n*0.12,n*0.22);
            assert!([f.motor,f.crack,f.stereo,f.induction,p.phase].iter().all(|x|x.is_finite()));
            assert!(p.phase>=0.&&p.phase<1.);
            if p.pop.age+1e-4<old {events+=1;}
            power+=f.motor*f.motor;peak=peak.max(f.crack.abs());
            if i%128==0 {p.inputs(rpm,pedal,cut,gas,1.);}
        }
        (events,(power/count.max(1)as f32).sqrt(),peak)
    }
    #[test]
    fn timed_shift_and_gradual_lift_are_finite_events_not_firecrackers(){
        for rate in [8000.,48000.,96000.] {
            let b=Block::new(rate,0,0.);
            let mut p=Premium::default();
            p.inputs(930.,0.,0.,0.,1.);
            assert_eq!(frames(&mut p,&b,rate,0.5,930.,0.,0.,0.).0,0);
            // Warm up acoustically under full load. Detect a real shift
            // rising edge; continued shift_pulse does not retrigger it.
            frames(&mut p,&b,rate,0.7,7700.,1.,1.,0.);
            p.inputs(7700.,1.,1.,0.03,1.);
            let (a,_,pk)=frames(&mut p,&b,rate,0.5,7700.,0.1,1.,1.);
            assert!((1..=2).contains(&a)&&pk>0.005,"shift event {a}, {pk}");
            assert_eq!(frames(&mut p,&b,rate,0.35,6500.,0.5,1.,1.).0,0);
            frames(&mut p,&b,rate,0.7,6700.,0.97,0.97,0.);
            let mut count=0;
            for th in [0.75,0.55,0.38,0.25,0.18,0.12,0.07,0.03,0.] {
                p.inputs(6400.,th,0.,th,1.);
                count+=frames(&mut p,&b,rate,0.025,6400.,th,th,0.).0;
            }
            let (tail,_,peak)=frames(&mut p,&b,rate,1.5,5900.,0.,0.,0.);
            count+=tail;assert!((1..=3).contains(&count)&&peak>0.003,"lift {count} at {rate}, {peak}");
            assert_eq!(frames(&mut p,&b,rate,1.,4500.,0.,0.,0.).0,0);
            p.inputs(7000.,0.,0.,0.,0.);
            assert_eq!(p.bursts,0);
        }
    }
    #[test]
    fn stable_crank_phase_and_camera_directivity(){
        let rate=48000.;
        let rear=Block::new(rate,0,0.);
        let front=Block::new(rate,0,std::f32::consts::PI);
        let far=Block::new(rate,1,0.);
        let calc=|b:&Block|{
            let mut p=Premium::default();p.inputs(5300.,0.9,0.,0.8,1.);
            frames(&mut p,b,rate,0.3,5300.,0.8,0.9,0.);
            frames(&mut p,b,rate,0.4,5300.,0.8,0.9,0.).1
        };
        let a=calc(&rear);let b=calc(&front);let c=calc(&far);
        assert!(a>b*1.15 && a>c*1.13, "rear {a} front {b} far {c}");
        let mut p=Premium::default();
        for rpm in [930.,1550.,4200.,8400.,5000.,1900.,930.]{
            let old=p.phase;let f=p.tick(&rear,rpm,0.5,0.5,0.,0.,0.,0.,0.,0.);
            let actual=(p.phase-old).rem_euclid(1.);
            assert!((actual-rpm/rate/120.).abs()<1e-6&&f.motor.is_finite());
        }
    }
}
