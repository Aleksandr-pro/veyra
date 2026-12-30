//! Deterministic 18 s stereo demonstration of the actual device mixer.
//! cargo run --release --example audio_demo -- demo.wav
use std::{fs::File, io::{self, Write}, time::Instant};
use glam::Vec2;
use veyra::{physics::Car, road::Material, sound::{Audio, Synth}};
fn main() -> io::Result<()> {
    const RATE: u32 = 48000;
    const SECONDS: u32 = 18;
    const BLOCK: usize = 480;
    let path = std::env::args().nth(1).unwrap_or_else(|| "veyra-audio-demo.wav".into());
    let mut file = File::create(&path)?;
    let bytes = RATE * SECONDS * 2 * 2;
    file.write_all(b"RIFF")?;
    file.write_all(&(bytes + 36).to_le_bytes())?;
    file.write_all(b"WAVEfmt ")?;
    file.write_all(&16u32.to_le_bytes())?;
    file.write_all(&1u16.to_le_bytes())?;
    file.write_all(&2u16.to_le_bytes())?;
    file.write_all(&RATE.to_le_bytes())?;
    file.write_all(&(RATE * 4).to_le_bytes())?;
    file.write_all(&4u16.to_le_bytes())?;
    file.write_all(&16u16.to_le_bytes())?;
    file.write_all(b"data")?;
    file.write_all(&bytes.to_le_bytes())?;
    let start = Instant::now();
    let mut car = Car::new(Vec2::ZERO, 0.);
    let mut a = Audio::new();
    let mut synth = Synth::default();
    let mut block = [0.; BLOCK * 2];
    for i in 0..SECONDS * RATE / BLOCK as u32 {
        let t = i as f32 * BLOCK as f32 / RATE as f32;
        let lerp = |a:f32,b:f32,x:f32| a + (b-a)*x.clamp(0.,1.);
        let (rpm, throttle, load, speed, shift, skid, dirt, wet, cabin, impact) =
            if t < 1.4 {
                (930., 0., 0.04, 0., 0., 0., 0., false, false, 0.)
            } else if t < 4.9 {
                let x=(t-1.4)/3.5; (lerp(2100., 8100., x),1.,0.86,lerp(2., 29., x),0.,0.,0.,false,false,0.)
            } else if t < 5.09 {
                let x=(t-4.9)/0.19; (lerp(8100.,4900.,x),1.,0.05,29.,(1.-x*1.3).max(0.),0.,0.,false,false,0.)
            } else if t < 7.7 {
                let x=(t-5.09)/2.61; (lerp(4900.,8100.,x),0.98,0.94,lerp(29.,53.,x),0.,0.,0.,false,false,0.)
            } else if t < 9.5 {
                let x=(t-7.7)/1.8; (lerp(8100.,5700.,x),0.,0.,lerp(53.,43.,x),0.,0.,0.,false,false,0.)
            } else if t < 12.2 {
                let x=(t-9.5)/2.7; (lerp(5700.,7500.,x),0.86,0.65,lerp(43.,31.,x),0.,(x*5.).min(0.9),0.,true,false,0.)
            } else if t < 14.8 {
                let x=(t-12.2)/2.6; (lerp(5400.,3600.,x),0.32,0.24,lerp(31.,16.,x),0.,0.2,0.95,true,true,0.)
            } else if t < 15.0 {
                let x=(t-14.8)/0.2; (lerp(3600.,1300.,x),0.,0.,lerp(16.,0.,x),0.,0.5,0.95,true,true,(1.-x).max(0.))
            } else {
                (930.,0.,0.03,0.,0.,0.,0.,false,false,0.)
            };
        car.rpm = rpm;
        car.throttle = throttle;
        car.engine_load = load;
        car.vel = Vec2::new(speed,0.);
        car.road_noise = (speed/35.).min(1.)*(0.2+0.7*dirt);
        car.shift_pulse = shift;
        car.skid = skid;
        car.roughness = dirt;
        car.hit_kind = Material::Rail;
        car.impact = impact;
        a.update(&car, t >= 17., cabin, wet);
        synth.fill_stereo(&mut block, RATE as f32);
        let mut pcm = [0; BLOCK * 4];
        for (i, &v) in block.iter().enumerate() {
            let b = ((v.clamp(-1.,1.) * 32767.) as i16).to_le_bytes();
            pcm[i*2] = b[0];
            pcm[i*2+1] = b[1];
        }
        file.write_all(&pcm)?;
    }
    println!("{} s of stereo game sound rendered to {} in {:.3}s", SECONDS, path, start.elapsed().as_secs_f32());
    Ok(())
}
