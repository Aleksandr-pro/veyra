use crate::{mesh::*, physics::*, road::*};
use glam::{Vec3, Vec3Swizzles};
use std::collections::VecDeque;
struct Mark {
    corners: [Vec3; 4],
    life: f32,
    amount: f32,
}
struct Puff {
    p: Vec3,
    age: f32,
    amount: f32,
    dust: bool,
}
pub struct Effects {
    marks: VecDeque<Mark>,
    smoke: VecDeque<Puff>,
    last: [Option<Vec3>; 2],
    pub mesh: Mesh,
    cool: f32,
    rng: Rng,
}
impl Default for Effects {
    fn default() -> Self {
        Self {
            marks: VecDeque::with_capacity(420),
            smoke: VecDeque::with_capacity(48),
            last: [None; 2],
            mesh: Mesh::default(),
            cool: 0.,
            rng: Rng(38534),
        }
    }
}
impl Effects {
    pub fn tick(&mut self, world: &World, car: &Car) {
        let f = forward(car.yaw);
        let r = right(f);
        for p in &mut self.marks {
            p.life -= DT;
        }
        while self.marks.front().is_some_and(|m| m.life <= 0.) {
            self.marks.pop_front();
        }
        for p in &mut self.smoke {
            p.age += DT;
            p.p.y += DT * if p.dust {0.39}else{0.91};
            p.p.x += DT * 0.48;
        }
        while self.smoke.front().is_some_and(|p| p.age > 1.18) {
            self.smoke.pop_front();
        }
        self.cool -= DT;
        for i in 0..2 {
            let (x, y) = AXLES[i + 2];
            let pos = car.pos + f * y + r * x;
            let p = lift(pos, world.terrain(pos) + 0.076);
            let amount = car.wheels[i + 2].rubber;
            let gravel=world.gravel_at(pos);
            if gravel>0.22 {
                self.last[i]=None;
                if !world.wet&&self.cool<=0.&&car.speed()>3. {
                    if self.smoke.len()==48 {self.smoke.pop_front();}
                    self.smoke.push_back(Puff{p:p+Vec3::Y*0.13,age:self.rng.range(0.,0.062),
                        amount:gravel*smooth((car.speed()-3.)/15.)*(0.48+amount*0.38),dust:true});
                }
                continue;
            }
            if amount < 0.225 || world.road_distance(pos) > WIDTH {
                self.last[i] = None;
                continue;
            }
            if self.cool <= 0. {
                if self.smoke.len() == 48 {
                    self.smoke.pop_front();
                }
                self.smoke.push_back(Puff {
                    p: p + Vec3::Y * 0.19,
                    amount,
                    age: self.rng.range(0., 0.074),dust:false,
                });
            }
            if let Some(last) = self.last[i] {
                let dir = p - last;
                if dir.length_squared() < 0.19 {
                    continue;
                }
                let side = lift(right(dir.xz().normalize_or_zero()), 0.) * 0.132;
                if self.marks.len() == 420 {
                    self.marks.pop_front();
                }
                self.marks.push_back(Mark {
                    corners: [last - side, last + side, p + side, p - side],
                    life: 21.,
                    amount,
                });
            }
            self.last[i] = Some(p);
        }
        if self.cool <= 0. {
            self.cool = 0.054;
        }
    }
    pub fn mesh(&mut self, dir: Vec3) {
        self.mesh.0.clear();
        for mark in &self.marks {
            let alpha = (mark.amount * 143. * smooth(mark.life * 0.28)) as u32;
            self.mesh
                .smooth(mark.corners, [Vec3::Y; 4], TIREMARK | (alpha << 16));
        }
        let right = dir.cross(Vec3::Y).normalize_or_zero();
        for particle in &self.smoke {
            let p = particle.p;
            let size = if particle.dust{0.27+particle.age*1.75}else{0.33+particle.age*1.38};
            let (a, b) = (right * size, Vec3::Y * size);
            let alpha = (particle.amount * 235. * (1. - smooth(particle.age / 1.18))) as u32;
            let u = Vec3::X;
            let v = Vec3::Y;
            self.mesh.smooth(
                [p - a - b, p + a - b, p + a + b, p - a + b],
                [-u - v, u - v, u + v, -u + v],
                (if particle.dust{41<<24}else{SMOKE}) | (alpha << 16),
            );
        }
    }
}
