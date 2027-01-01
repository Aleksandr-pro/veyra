//! Game-only real Huracán LP610-4 recordings. See docs/RECORDED_V10.md.
//! All engine pressure, induction and transient audio is sampled; no oscillator,
//! noise generator or synthetic harmonic is mixed into this engine voice.
//! Enable feature recorded-v10 with VEYRA_RECORDED_V10_BANK pointing to the
//! privately generated PCM bank. No samples are distributed in source.
use super::{alpha,lp};

const DATA:&[u8]=include_bytes!(env!("VEYRA_RECORDED_V10_BANK"));
const HEADER:usize=16;
const ENTRY:usize=20;
const MAX:usize=32;
#[inline]
fn u32_at(offset:usize)->u32 {
    u32::from_le_bytes([DATA[offset],DATA[offset+1],DATA[offset+2],DATA[offset+3]])
}
#[derive(Clone,Copy,Default)]
struct Sample { kind:u32,rpm:f32,cycles:u32,frames:usize,start:usize,step:f32 }
impl Sample {
    #[inline]
    fn at(&self,idx:usize)->f32 {
        let p=self.start+idx*2;
        i16::from_le_bytes([DATA[p],DATA[p+1]]) as f32*(1./32768.)
    }
    #[inline]
    fn ring(&self,phase:f32)->f32 {
        // All loop durations have a power-of-two count of 720deg cycles.
        // Align the measured bank phase across band changes; one shared
        // crank phase avoids independent loops beating as pitch changes.
        let pos=(phase % self.cycles as f32)*self.step;
        let i=(pos as usize).min(self.frames-1);
        let f=pos-i as f32;
        let next=if i+1==self.frames{0}else{i+1};
        let x=self.at(i);x+(self.at(next)-x)*f
    }
    #[inline]
    fn one_shot(&self,pos:f32)->f32 {
        if pos>=self.frames as f32-1. {return 0.;}
        let i=pos as usize;let f=pos-i as f32;
        let a=self.at(i);a+(self.at(i+1)-a)*f
    }
}
struct Bank {samples:[Sample;MAX],start:[usize;5],end:[usize;5],rate:f32}
impl Bank {
    fn new()->Self {
        assert_eq!(&DATA[..8],b"VEYRV10R");
        let count=u32_at(8) as usize;let rate=u32_at(12) as f32;
        assert!(count>0&&count<=MAX&&rate==24000.);
        let mut b=Self{samples:[Sample::default();MAX],start:[0;5],end:[0;5],rate};
        for i in 0..count {
            let p=HEADER+ENTRY*i;let kind=u32_at(p);
            let rpm=u32_at(p+4) as f32;let cycles=u32_at(p+8);
            let frames=u32_at(p+12) as usize;
            let start=HEADER+ENTRY*count+u32_at(p+16) as usize;
            assert!(kind<5&&frames>2&&start+frames*2<=DATA.len());
            if kind<2||kind==4 {assert!(cycles.is_power_of_two()&&cycles<=16&&rpm>500.);}
            if b.end[kind as usize]==0 {b.start[kind as usize]=i;}
            b.end[kind as usize]=i+1;
            b.samples[i]=Sample{kind,rpm,cycles,frames,start,step:frames as f32/cycles.max(1) as f32};
        }
        for k in 0..5 {assert!(b.end[k]>b.start[k]);}
        b
    }
    #[inline]
    fn pair(&self,kind:usize,rpm:f32,phase:f32,cursor:&mut usize)->(f32,f32) {
        let begin=self.start[kind];let end=self.end[kind]-1;
        let mut i=(*cursor).clamp(begin,end);
        while i<end&&rpm>=self.samples[i+1].rpm {i+=1;}
        while i>begin&&rpm<self.samples[i].rpm {i-=1;}
        *cursor=i;
        let a=&self.samples[i];
        if i==end||rpm<=a.rpm{return(a.ring(phase),a.rpm);}
        let b=&self.samples[i+1];
        let u=((rpm-a.rpm)/(b.rpm-a.rpm).max(1.)).clamp(0.,1.);
        let t=u*u*(3.-2.*u);
        // Mild gain compensation for independent captured timbres; not added
        // harmonic energy. Phase alignment and continuous blend avoid steps.
        ((a.ring(phase)*(1.-t)+b.ring(phase)*t)*(1.+0.16*4.*t*(1.-t)),
         if u<0.5{a.rpm}else{b.rpm})
    }
}
pub(super) struct Block {dt:f32,smooth:f32,fast:f32,low:f32,high:f32,bright:f32,attenuation:f32,front:f32,pan:f32}
impl Block {
    pub(super) fn new(rate:f32,view:u32,orbit:f32)->Self{
        let front=if view==3{0.86}else if view==2{0.18}else{(1.-orbit.cos())*0.5};
        let attenuation=match view{1=>0.85,3=>0.83,_=>1.};
        let pan=if view==2{-0.10}else{orbit.sin()*0.25};
        Self{dt:1./rate,smooth:alpha(10.,rate),fast:alpha(20.,rate),low:alpha(1300.,rate),
            high:alpha((rate*0.28).min(7600.),rate),bright:alpha(360.,rate),attenuation,front,pan}
    }
}
pub(super) struct VoiceFrame {pub motor:f32,pub crack:f32,pub induction:f32,pub stereo:f32}
pub(super) struct Premium {
    bank:Bank,phase:f32,load:f32,off_cursor:usize,on_cursor:usize,close_cursor:usize,
    valve:f32,quiet:f32,body:f32,close_low:f32,air:f32,atten:f32,front:f32,pan:f32,
    last_cut:f32,armed:bool,prior_load:f32,pending:Option<(usize,f32)>,
    event:Option<(usize,f32,f32)>,event_idx:usize,release_idx:usize,
}
impl Default for Premium {
    fn default()->Self {let bank=Bank::new();let off_cursor=bank.start[1];let close_cursor=bank.start[4];
        Self{bank,phase:0.,load:0.,off_cursor,on_cursor:0,close_cursor,valve:0.,quiet:0.,close_low:0.,
            body:0.,air:0.,atten:1.,front:0.,pan:0.,last_cut:0.,armed:false,prior_load:0.,
            pending:None,event:None,event_idx:0,release_idx:0}
    }
}
impl Premium {
    pub(super) fn inputs(&mut self,rpm:f32,throttle:f32,cut:f32,load:f32,gain:f32) {
        if gain<=0. {self.event=None;self.pending=None;self.armed=false;self.last_cut=cut;self.prior_load=0.;return;}
        if throttle>0.48&&load>0.28 {self.armed=true;}
        let hot=((rpm-2600.)/4500.).clamp(0.,1.);
        if cut>self.last_cut+0.30&&self.prior_load>0.30&&hot>0.1&&throttle>0.35 {
            let n=self.bank.end[2]-self.bank.start[2];
            let i=self.bank.start[2]+self.event_idx%n;self.event_idx+=1;
            self.pending=Some((i,hot*0.20*(0.45+0.55*self.prior_load)));
        } else if self.armed&&throttle<0.12&&cut<0.18&&hot>0.17&&self.prior_load>0.25 {
            let n=self.bank.end[3]-self.bank.start[3];
            let i=self.bank.start[3]+self.release_idx%n;self.release_idx+=1;
            self.pending=Some((i,hot*0.12*self.prior_load));self.armed=false;
        }
        if throttle<0.12{self.armed=false;}
        self.prior_load=self.load;self.last_cut=cut;
    }
    #[inline]
    pub(super) fn tick(&mut self,c:&Block,rpm:f32,gas:f32,pedal:f32,cut:f32,_slow:f32,_n:f32,
        _body_noise:f32,_mid:f32,_bright:f32)->VoiceFrame {
        self.phase+=rpm*c.dt/120.;
        if self.phase>=16.{self.phase-=16.;}
        let load=lp(&mut self.load,(gas*0.83+pedal*0.17).clamp(0.,1.),c.smooth);
        let v=lp(&mut self.valve,((load-0.15)*1.27).clamp(0.,1.),c.fast);
        let (on,_)=self.bank.pair(0,rpm,self.phase,&mut self.on_cursor);
        let (off,nearest)=self.bank.pair(1,rpm,self.phase,&mut self.off_cursor);
        // If release anchors are sparse, blend in the closer loaded recording
        // filtered at low torque rather than severely transposing a recording.
        let gap=(rpm/nearest.max(1.)).max(nearest/rpm.max(1.));
        let valid=(1.-(gap-1.20)/0.24).clamp(0.,1.);
        let low=lp(&mut self.quiet,on+(off-on)*valid,c.low);
        let (close,_)=self.bank.pair(4,rpm,self.phase,&mut self.close_cursor);
        // The pass-by microphone is distant at higher RPM. Restore genuine
        // close-field rasp from the stationary rev capture, retaining only
        // the upper part of that actual recorded spectrum so it does not
        // fight the loaded engine's primary pressure orders.
        let close_low=lp(&mut self.close_low,close,c.bright);
        let close_gain=((rpm-2600.)/1800.).clamp(0.,1.)*v*0.38;
        let source=low+(on-low)*v+(close-close_low)*close_gain;
        let aa=lp(&mut self.air,source,c.high);
        let body=lp(&mut self.body,aa,c.bright);
        let attenuation=lp(&mut self.atten,c.attenuation,c.smooth);
        let front=lp(&mut self.front,c.front,c.smooth);
        let pan=lp(&mut self.pan,c.pan,c.smooth);
        let rev=((rpm-900.)/7600.).clamp(0.,1.);
        let level=(0.31+gas*0.95+pedal*0.14)*(1.-cut*0.76)*(1.-front*0.24)*attenuation;
        let motor=(aa+body*(0.09+0.14*(1.-rev)))*level;
        // Natural induction-like high band of the recording, not a separate
        // fictitious turbine/oscillator. The existing cabin mixer filters it.
        let induction=(aa-body)*level*0.19;
        if let Some((idx,level))=self.pending.take(){self.event=Some((idx,0.,level));}
        let mut crack=0.;
        if let Some((idx,p,e))=self.event {
            let sample=&self.bank.samples[idx];
            crack=sample.one_shot(p)*e*attenuation*(1.-front*0.45);
            let next=p+self.bank.rate*c.dt;
            self.event=if next<sample.frames as f32-1.{Some((idx,next,e))}else{None};
        }
        VoiceFrame{motor,crack,induction,stereo:pan*(motor*0.22+crack*0.18)}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn correct_bank_bounds_and_real_loops_have_rpm_coverage() {
        let b=Bank::new();
        for kind in 0..2 {
            let s=&b.samples[b.start[kind]..b.end[kind]];
            assert!(s.windows(2).all(|x|x[0].rpm<x[1].rpm));
            assert!(s[0].rpm<950.&&s.last().unwrap().rpm>6900.);
            for v in s {
                assert_eq!(v.kind,kind as u32);
                let first=v.at(0);let last=v.at(v.frames-1);
                assert!((first-last).abs()<0.25);
                let rms=(0..v.frames).map(|n|v.at(n).powi(2)).sum::<f32>()/v.frames as f32;
                assert!(rms.sqrt()>0.08&&rms.sqrt()<0.32);
            }
        }
        assert!(b.samples[b.end[0]-1].rpm>7300.);
    }
    #[test]
    fn smooth_sampled_rpm_sweep_load_and_cut() {
        for rate in [16000.,48000.,96000.] {
            let mut p=Premium::default();let c=Block::new(rate,0,0.);
            let mut last=0.;let mut max_jump=0f32;
            for i in 0..(rate*4.)as usize {
                let t=i as f32/rate;let rpm=900.+(t*0.5).min(1.)*7600.;
                let gas=if t<3.{0.95}else{0.};
                let cut=if t>2.6&&t<2.74{1.}else{0.};
                if i%128==0 {p.inputs(rpm,gas,cut,gas,1.);}
                let v=p.tick(&c,rpm,gas,gas,cut,0.,0.,0.,0.,0.);
                assert!([v.motor,v.crack,v.induction,v.stereo].iter().all(|x|x.is_finite()));
                max_jump=max_jump.max((v.motor-last).abs());last=v.motor;
            }
            assert!(max_jump<1.25,"jump {}",max_jump);
        }
    }
}
