//! Reproducible A/B recording from the SAME Audio.update + Synth.fill_stereo
//! interface used by the Android AAudio callback. No effects or music applied.
//! cargo run --release --example panther_audio -- output.wav [drive|voice|x6]
use glam::Vec2;
use std::{fs::File,io::{self,Write},time::{Duration,Instant}};
use veyra::{physics::{Car,Input,Vehicle},road::World,sound::{Audio,Synth}};

const RATE:u32=48_000;
const FRAMES:usize=800; // 60 game updates/sec, two existing 120Hz physics steps
fn main()->io::Result<()>{
 let args:Vec<_>=std::env::args().collect();
 let path=args.get(1).map(String::as_str).unwrap_or("panther.wav");
 let mode=args.get(2).map(String::as_str).unwrap_or("drive");
 let duration=if mode=="drive"{29}else{20};
 let mut car=Car::new(Vec2::ZERO,0.);
 if mode=="x6"{car.model=Vehicle::X6;}
 let world=World::flat_test_track(false);
 let mut file=File::create(path)?;
 let bytes=RATE*duration*4;
 for s in [b"RIFF".as_slice(),&(bytes+36).to_le_bytes(),b"WAVEfmt ",&16u32.to_le_bytes(),&1u16.to_le_bytes(),&2u16.to_le_bytes(),&RATE.to_le_bytes(),&(RATE*4).to_le_bytes(),&4u16.to_le_bytes(),&16u16.to_le_bytes(),b"data",&bytes.to_le_bytes()]{file.write_all(s)?;}
 let mut a=Audio::new();let mut synth=Synth::default();let mut buf=[0f32;FRAMES*2];let mut pcm=[0u8;FRAMES*4];
 let mut dsp=Duration::ZERO;let mut max_call=Duration::ZERO;let mut peak=0f32;let mut sum=0f64;let mut n=0usize;
 let mut gear=car.gear;
 for frame in 0..duration*60 {
  let t=frame as f32/60.;
  let cabin=if mode=="drive"{t>=22. && t<27.}else{t>=16. && t<18.};
  if mode=="drive"{
    let (gas,brake)=if t<2.5{(0.,0.)}else if t<6.5{(0.20,0.)}else if t<8.{(0.,0.38)}else if t<16.{(1.,0.)}else if t<20.{(0.,0.)}else if t<22.{(0.,0.75)}else if t<26.6{(0.87,0.)}else if t<27.2{(0.,0.55)}else{(0.,0.)};
    for _ in 0..2{car.step(&world,Input{gas,brake,..Input::default()});}
  }else{
    // Matched operating-point tests: idle/slow, load at same RPM, sweep, cut, overrun, cabin.
    let lerp=|a:f32,b:f32,x:f32|a+(b-a)*x.clamp(0.,1.);
    let rpm_max=if mode=="x6"{6900.}else{8150.};
    let (rpm,th,load,speed,cut)=if t<2.5{(930.,0.,0.,0.,0.)}
      else if t<5.{(lerp(1000.,2600.,(t-2.5)/2.5),0.23,0.23,lerp(0.,7.,(t-2.5)/2.5),0.)}
      else if t<7.{(4200.,0.08,0.04,0.,0.)}
      else if t<9.{(4200.,0.85,0.85,0.,0.)}
      else if t<12.5{(lerp(4200.,rpm_max,(t-9.)/3.5),1.,0.92,lerp(12.,37.,(t-9.)/3.5),0.)}
      else if t<12.64{(lerp(rpm_max,5100.,(t-12.5)/0.14),0.97,0.03,37.,(1.-(t-12.5)/0.14).max(0.))}
      else if t<14.6{(lerp(5100.,rpm_max,(t-12.64)/1.96),0.95,0.88,lerp(37.,44.,(t-12.64)/1.96),0.)}
      else if t<16.{(lerp(rpm_max,5100.,(t-14.6)/1.4),0.,0.,44.,0.)}
      else if t<18.{(lerp(5100.,rpm_max,(t-16.)/2.),0.85,0.75,45.,0.)}
      else{(930.,0.,0.,0.,0.)};
    car.rpm=rpm;car.throttle=th;car.engine_load=load;car.vel=Vec2::new(speed,0.);car.shift_pulse=cut;car.road_noise=(speed/35.).min(1.)*0.2;
  }
  if gear!=car.gear{println!("shift {:0.2}s: {} -> {}, rpm {:0.0}",t,gear,car.gear,car.rpm);gear=car.gear;}
  a.update(&car,t>=duration as f32-0.5,cabin,false);
  let began=Instant::now();synth.fill_stereo(&mut buf,RATE as f32);let d=began.elapsed();dsp+=d;max_call=max_call.max(d);
  for(i,&v)in buf.iter().enumerate(){assert!(v.is_finite()&&v.abs()<=1.);peak=peak.max(v.abs());sum+=(v*v)as f64;n+=1;let b=(v*32767.)as i16;pcm[2*i..2*i+2].copy_from_slice(&b.to_le_bytes());}
  file.write_all(&pcm)?;
  if frame%60==0{println!("{:02}s rpm {:4.0} gear {} speed {:5.1}km/h pedal {:0.2} load {:0.2}",t,car.rpm,car.gear,car.speed()*3.6,car.throttle,car.engine_load);}
 }
 println!("{}: rendered {duration}s, peak {:0.2}dBFS RMS {:0.2}dBFS DSP {:0.3} sec ({:0.2}% real-time), max callback {:0.3}ms",mode,20.*peak.log10(),10.*(sum/n as f64).log10(),dsp.as_secs_f64(),100.*dsp.as_secs_f64()/duration as f64,max_call.as_secs_f64()*1000.);
 Ok(())
}
