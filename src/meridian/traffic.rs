//! Two clockwise busier corridors. Agents follow lane centre-lines with
//! circular corners and stop at the same signal phases as the rendered heads.
use super::*;
use std::f32::consts::FRAC_PI_2;
struct Circuit {
    path: Vec<Vec2>,
    stops: Vec<(f32, bool)>,
    cars: Vec<Driver>,
}
struct Driver {
    distance: f32,
    speed: f32,
    travel:f32,
}
impl Circuit {
    fn new(west: i32, east: i32, phase: f32) -> Self {
        let mut path = vec![];
        let mut stops = vec![];
        let corners = [(west, 6), (west, -5), (east, -5), (east, 6)];
        let points = corners.map(|(i, j)| {
            node(i, j)
                + vec2(
                    if i == west { 2.5 } else { -2.5 },
                    if j == 6 { -2.5 } else { 2.5 },
                )
        });
        let r = 7.5;
        for a in 0..4 {
            let b = (a + 1) % 4;
            let f = (points[b] - points[a]).normalize();
            let t = right(f);
            let start = points[a] + f * r;
            let end = points[b] - f * r;
            let len = start.distance(end) as usize;
            let ns = f.x.abs() < 0.5;
            let (i, j) = corners[a];
            let blocks = if ns { 11 } else { east - west };
            for k in 1..=blocks {
                let x = i + f.x as i32 * k;
                let z = j + f.y as i32 * k;
                let d = (node(x, z) - start).dot(f) - width(if ns { z } else { x }) - 7.6;
                stops.push((path.len() as f32 + d, ns));
            }
            for k in 0..len {
                path.push(start + f * k as f32);
            }
            for k in 0..12 {
                let (s, c) = (k as f32 * FRAC_PI_2 / 12.).sin_cos();
                path.push(end + (f * s + t * (1. - c)) * r);
            }
        }
        let cars = (0..27)
            .map(|n| Driver {
                distance: (phase + n as f32 * path.len() as f32 / 27.) % path.len() as f32,
                speed: 6.,
                travel:0.,
            })
            .collect();
        Self { path, stops, cars }
    }
    fn pose(&self, d: f32) -> (Vec2, Vec2) {
        let i = d as usize % self.path.len();
        let a = self.path[i];
        let b = self.path[(i + 1) % self.path.len()];
        (a.lerp(b, d.fract()), (b - a).normalize())
    }
}
#[derive(Clone,Copy)]
pub(crate) struct Visible{pub pos:Vec2,pub yaw:f32,pub id:usize,pub angle:f32,pub brake:f32}
#[derive(Default)]
pub(crate) struct Traffic {
    circuits: Vec<Circuit>,
    pub local: Vec<Barrier>,
    pub visible: Vec<Visible>,
    #[cfg(feature="meridian-transit")]
    pub(crate) transit:super::transit::Transit,
}
impl Traffic {
    pub(crate) fn tick(&mut self, p: Vec2, h: f32, clock: f32, dt: f32) {
        self.local.clear();
        self.visible.clear();
        if p.y > -1200. {
            #[cfg(feature="meridian-transit")]
            self.transit.visible.clear();
            return;
        }
        if self.circuits.is_empty() {
            self.circuits = vec![Circuit::new(0, 3, 27.), Circuit::new(-3, 0, 92.)];
        }
        for (route, c) in self.circuits.iter_mut().enumerate() {
            let len = c.path.len() as f32;
            let first = c.cars[0].distance;
            for i in 0..c.cars.len() {
                let d = c.cars[i].distance;
                let (pos, f) = c.pose(d);
                let ahead = c.cars.get(i + 1).map_or(first, |v| v.distance);
                let mut gap = (ahead - d).rem_euclid(len) - 6.4;
                let k = c.stops.partition_point(|&(s, _)| s <= d - 0.4);
                let (s, ns) = c.stops[k % c.stops.len()];
                let stop = if k == c.stops.len() {
                    s + len - d
                } else {
                    s - d
                };
                let phase = (clock + if ns { 0. } else { 16. }) % 32.;
                if phase >= 12. && (stop > 4. || c.cars[i].speed < 5.) {
                    gap = gap.min(stop);
                }
                let delta = p - pos;
                if h < 9. && delta.dot(f) > -0.2 && delta.dot(right(f)).abs() < 2.42 {
                    gap = gap.min(delta.dot(f) - 5.8);
                }
                #[cfg(feature="meridian-transit")]
                for bus in &self.transit.visible {
                    let q=bus.pos-pos;let ahead=q.dot(f);
                    if ahead>0.&&ahead<25.&&q.dot(right(f)).abs()<3.2 {
                        let same_axis=crate::road::forward(bus.yaw).dot(f).abs();
                        let rear=super::transit::HALF_LENGTH*same_axis+super::transit::HALF_WIDTH*(1.-same_axis);
                        gap=gap.min(ahead-rear-3.5);
                    }
                }
                let target = (gap.max(0.) * 5.6).sqrt().min(10.4 + (i % 4) as f32);
                let driver = &mut c.cars[i];
                let previous=driver.speed;
                driver.speed += (target - driver.speed).clamp(-5.8 * dt, 2.2 * dt);
                driver.speed = driver.speed.min(gap.max(0.) / dt);
                driver.distance = (d + driver.speed * dt) % len;
                let id=(i+route*4)%automobiles::MODELS;
                let radius=traffic_models::wheel(id)[4];
                let circumference=TAU*radius;
                driver.travel=(driver.travel+driver.speed*dt).rem_euclid(circumference);
                let angle=driver.travel/radius;
                let brake=((previous-driver.speed)/dt/4.).clamp(0.,1.).max(if driver.speed<0.12{0.85}else{0.});
                if delta.length_squared() > 330. * 330. {
                    continue;
                }
                let (pos, f) = c.pose(c.cars[i].distance);
                self.visible.push(Visible{pos,yaw:heading(f),id,angle,brake});
                if delta.length_squared() < 12. * 12. {
                    self.local.push(Barrier {
                        a: pos - f * 1.34,
                        b: pos + f * 1.34,
                        radius: 0.91,
                        kind: Material::Rail,
                        upper: false,
                    });
                }
            }
        }
        #[cfg(feature="meridian-transit")]
        self.transit.tick(p,h,clock,dt,&self.visible,&mut self.local);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn continuous_lanes_and_signal_stops() {
        let mut traffic = Traffic::default();
        let mut stopped = false;
        for n in 0..3900 {
            traffic.tick(PIN, 6., n as f32 / 30., 1. / 30.);
            for v in &traffic.visible {assert!(v.angle.is_finite()&&(0.0..=TAU).contains(&v.angle)&&(0.0..=1.0).contains(&v.brake));}
            for c in &traffic.circuits {
                for (j, d) in c.cars.iter().enumerate() {
                    let next = &c.cars[(j + 1) % c.cars.len()];
                    assert!((next.distance - d.distance).rem_euclid(c.path.len() as f32) > 5.9);
                    stopped |= d.speed < 0.01;
                    let (pos, f) = c.pose(d.distance);
                    assert!(f.is_finite() && island(pos) && ground(pos) == Some(6.));
                }
            }
        }
        assert!(stopped);
    }
}

// Read-only lab emitter snapshot: actual simulated speed, pose and the
// original licensed model axle geometry. Stable traffic structures and
// behaviour remain untouched.
#[cfg(feature="vulkan-lab")]
#[derive(Clone, Copy)]
pub(crate) struct EffectContact {
    pub slot: usize,
    pub pos: Vec2,
    pub forward: Vec2,
    pub speed: f32,
    pub rear: f32,
    pub half_width: f32,
}
#[cfg(feature="vulkan-lab")]
impl Traffic {
    pub(crate) fn effect_contacts(&self,eye:Vec2)->Vec<EffectContact>{
        let mut out=Vec::with_capacity(8);
        for (route,c) in self.circuits.iter().enumerate(){
            for (i,driver) in c.cars.iter().enumerate(){
                if driver.speed<3.0{continue;}
                let (pos,forward)=c.pose(driver.distance);
                if pos.distance_squared(eye)>48.*48.{continue;}
                let id=(i+route*4)%automobiles::MODELS;
                let rear=traffic_models::wheel(id)[2];
                let half_width=(automobiles::body(id).half-0.12).clamp(0.66,1.02);
                out.push(EffectContact{slot:route*27+i,pos,forward,speed:driver.speed,rear,half_width});
            }
        }
        out.sort_by(|a,b|a.pos.distance_squared(eye).total_cmp(&b.pos.distance_squared(eye)));
        out.truncate(6);
        out
    }
}
