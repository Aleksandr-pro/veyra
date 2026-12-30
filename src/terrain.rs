// Deterministic mobile soil model. This is a bounded, handling-tire
// approximation, not a finite-element or permanent-deformation SCM solver.
// Source inspiration: FHWA Gravel Roads Guide; Chrono SCM soil parameters.
use crate::road::{smooth, DIRT_WIDTH};
use glam::Vec2;
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, Default)]
pub struct Relief {
    pub height: f32,
    pub loose: f32,         // compacted soil -> loose stones
    pub moisture: f32,      // spatial drainage susceptibility
    pub pool: f32,          // potential water coverage, even in dry weather
    pub corrugation: f32,
    pub rut: f32,
    pub pothole: f32,
}
#[derive(Clone, Copy, Debug)]
pub struct Surface {
    pub soil: f32,
    pub grass: f32,
    pub loose: f32,
    pub mud: f32,
    pub water: f32,
    pub roughness: f32,
    pub mu_loss: f32,
    pub rain: f32,
    pub rolling: f32,
    pub longitudinal: f32,
    pub lateral: f32,
    pub tcs: f32,
    pub abs: f32,
    pub softness: f32,
    pub dust: f32,
    pub corrugation: f32,
}
impl Default for Surface {
    fn default() -> Self {
        Self::legacy(0.)
    }
}
impl Surface {
    // Exact old values on clean tarmac (including the calibration fixture).
    pub fn legacy(roughness: f32) -> Self {
        Self {soil:0.,grass:roughness,loose:0.,mud:0.,water:0.,
              roughness,mu_loss:0.59*roughness,rain:0.,rolling:0.013+0.114*roughness,
              longitudinal:12.5,lateral:9.8,tcs:0.105,abs:0.11,
              softness:0.,dust:0.,corrugation:0.}
    }
    pub fn soil(gravel: f32, grass: f32, relief: Relief, wet: bool) -> Self {
        let soil=gravel.clamp(0.,1.);
        let grass=(grass*(1.-soil)).clamp(0.,1.);
        let loose=relief.loose*soil;
        let moisture=if wet {0.42+0.58*relief.moisture}else{0.};
        let mud=moisture*(soil-loose*0.56+grass*0.62);
        let water=if wet {relief.pool*soil*0.027}else{0.};
        let roughness=(soil*(0.63+0.22*relief.loose)+grass).clamp(0.,1.);
        let longitudinal=12.5-3.25*soil-1.95*loose-3.0*grass-1.2*mud;
        let lateral=9.8-2.35*soil-1.25*loose-2.8*grass-1.1*mud;
        // These are explicit game calibration coefficients, not measured
        // Huracán traction data. Friction ellipse preserves combined slip.
        let mu_loss=0.30*soil+0.23*loose+0.55*grass+0.14*mud;
        let rolling=0.013+0.025*soil+0.042*loose+0.072*grass+0.056*mud+water*0.55;
        Self {soil,grass,loose,mud,water,roughness,mu_loss,rain:0.17*mud,
              rolling,longitudinal,lateral,
              tcs:(0.105*12.5/longitudinal).clamp(0.105,0.245),
              abs:(0.11*12.5/longitudinal).clamp(0.11,0.255),
              softness:0.002*soil+0.005*loose+0.005*grass+0.020*mud,
              dust:if wet {0.}else{(soil*0.40+loose*0.60+grass*0.12).clamp(0.,1.)},
              corrugation:relief.corrugation*soil}
    }
    // Effective contact deflection; does not falsely claim that the world
    // heightfield is permanently deformed. Load is bounded to avoid feedback.
    pub fn sinkage(self, load: f32) -> f32 {
        self.softness*(load.max(0.)/3750.).sqrt().min(1.45)
    }
}
fn hash(mut x:u32)->f32 {
    x ^= x >> 16; x=x.wrapping_mul(0x7feb352d);x^=x>>15;
    x=x.wrapping_mul(0x846ca68b);x^=x>>16;
    (x>>8) as f32/16777216.
}
pub fn relief(p:Vec2, lateral:f32, station:f32, route:usize, blend:f32)->Relief {
    let blend=blend.clamp(0.,1.);
    if blend<0.00001{return Relief::default();}
    let seed=route as f32*1.93;
    let wav=0.5+0.5*(station*0.084+seed).sin()*(station*0.033-seed).cos();
    let drainage=0.5+0.5*(p.x*0.064+p.y*0.047).sin()*(p.y*0.071-p.x*0.035).cos();
    let distance=lateral.abs();
    let edge=smooth((distance-2.15)/1.2);
    let packed=1.-smooth((distance-1.03).abs()/0.50);
    let loose=(0.18+0.46*wav+0.22*edge-0.30*packed).clamp(0.06,0.94);
    // Natural double-track wear, with differing lateral centre and depth.
    let wheel_track=0.92+0.07*(station*0.13+seed).sin();
    let rut=1.-smooth((distance-wheel_track).abs()/0.39);
    let rut_depth=(0.019+0.034*wav+0.009*drainage)*rut;
    // Crown is lower at the shoulders, keeping cross drainage visible.
    let crown=0.025*(1.-(distance/DIRT_WIDTH).min(1.).powi(2));
    // On a few stretches loose gravel forms short washboard corrugations.
    let corrugation=smooth((wav-0.55)/0.34)*smooth((1.-edge)*1.7);
    let wash=(station*TAU/(0.78+0.055*seed)+lateral*0.44).sin()*0.018*corrugation;
    // Unevenly spaced elliptical potholes. Smooth skirts, not sharp holes
    // which would alias into jumps at 120 Hz or trap a low sports car.
    let cell=(station/11.).floor() as i32;let mut pothole=0.;let mut hole=0.;
    for i in cell-1..=cell+1 {
        let key=(i as u32).wrapping_mul(9277).wrapping_add(route as u32*3329);
        if hash(key.wrapping_add(13))<0.42 {continue;}
        let at=i as f32*11.+1.6+7.8*hash(key.wrapping_add(29));
        let side=(hash(key.wrapping_add(71))*2.-1.)*2.35;
        let rs=0.55+0.69*hash(key.wrapping_add(43));
        let rx=0.28+0.38*hash(key.wrapping_add(53));
        let q=((station-at)/rs).powi(2)+((lateral-side)/rx).powi(2);
        let bowl=1.-smooth(q.sqrt());
        let depth=(0.032+0.050*hash(key.wrapping_add(17)))*bowl;
        pothole=f32::max(pothole,depth);hole=f32::max(hole,bowl);
    }
    let broad=(p.x*0.24+p.y*0.47).sin()*(p.x*0.19-p.y*0.36).cos()*0.014;
    let pool=(rut*drainage*0.76+hole*0.95).clamp(0.,1.);
    Relief{height:(crown-rut_depth+wash+broad-pothole).clamp(-0.118,0.060)*blend,
        loose,moisture:drainage,pool:pool*blend,corrugation,rut:rut*blend,pothole:hole*blend}
}
