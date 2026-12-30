use crate::{mesh::*, physics::*, road::*};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::collections::VecDeque;
struct Mark {
    corners: [Vec3; 4],
    life: f32,
    total: f32,
    amount: f32,
    soil: bool,
    mud: f32,
}
#[derive(Clone, Copy, PartialEq)]
enum Kind { Smoke, Dust, Water, Stone }
struct Puff {
    p: Vec3,
    velocity: Vec3,
    age: f32,
    life: f32,
    amount: f32,
    mud: f32,
    scale: f32,
    kind:Kind,
}
pub struct Effects {
    marks: VecDeque<Mark>,
    puffs: VecDeque<Puff>,
    last: [Option<Vec3>; 4],
    pub mesh: Mesh,
    cool: [f32;4],
    rng: Rng,
}
impl Default for Effects {
    fn default() -> Self {
        Self {
            marks: VecDeque::with_capacity(620),
            puffs: VecDeque::with_capacity(120),
            last: [None; 4],
            mesh: Mesh::default(),
            cool: [0.;4],
            rng: Rng(38534),
        }
    }
}
impl Effects {
    fn add(&mut self,p:Puff) {
        if self.puffs.len()==120 {self.puffs.pop_front();}
        self.puffs.push_back(p);
    }
    pub fn tick(&mut self, world: &World, car: &Car) {
        let f = forward(car.yaw);
        let r = right(f);
        for p in &mut self.marks { p.life-=DT; }
        self.marks.retain(|p|p.life>0.);
        for p in &mut self.puffs {
            p.age+=DT;
            match p.kind {
                Kind::Water|Kind::Stone => {
                    p.velocity.y-=DT*9.81;
                    p.velocity*=1.-DT*if p.kind==Kind::Water{2.0}else{0.3};
                }
                Kind::Dust|Kind::Smoke=>{
                    p.velocity*=1.-DT*1.15;
                    p.velocity.y+=DT*0.23;
                }
            }
            p.p+=p.velocity*DT;
        }
        self.puffs.retain(|p|p.age<p.life&&(p.kind==Kind::Dust||p.kind==Kind::Smoke||p.p.y>world.terrain(p.p.xz())+0.008));
        let speed=car.speed();
        for (i,(x,y)) in car.axles().iter().copied().enumerate() {
            self.cool[i]-=DT;
            let pos=car.pos+f*y+r*x;
            let d=world.road_distance(pos);
            let surface=world.surface_at(pos,d);
            let p=lift(pos,world.terrain_at(pos,d)+0.061);
            let tire=car.wheels[i];
            let slip=tire.slip.abs().min(1.);
            let rubber=tire.rubber;
            let soil=surface.soil>0.15 || surface.grass>0.68;
            let moving=smooth((speed-1.5)/8.);
            let load=smooth(tire.load/1500.);
            let event=self.cool[i]<=0.&&moving*load>0.02;
            let rear=i>=2;
            if event {
                if soil && surface.dust>0.08 {
                    let amount=surface.dust*moving*load*(0.43+0.48*slip+rubber*0.24);
                    let velocity=lift(car.vel*0.10-f*(0.7+speed*0.09)+r*x.signum()*0.45,0.40);
                    let scale=self.rng.range(0.75,1.28);
                    let life=self.rng.range(0.95,1.7);
                    self.add(Puff{p:p+Vec3::Y*0.13,velocity,age:0.,life,amount,mud:0.,scale,kind:Kind::Dust});
                    if surface.loose>0.28&&speed>5.&&self.rng.next_f()<surface.loose*0.7 {
                        let velocity=lift(car.vel*0.08-f*self.rng.range(1.3,4.1)+r*x.signum()*self.rng.range(0.5,1.7),self.rng.range(0.6,2.4));
                        let scale=self.rng.range(0.75,1.25);
                        self.add(Puff{p:p+Vec3::Y*0.025,velocity,age:0.,life:0.55,amount:0.80,mud:0.,scale,kind:Kind::Stone});
                    }
                }else if world.wet && (surface.water>0.005||surface.mud>0.24) && speed>3. {
                    let wetness=(surface.water*37.+surface.mud*0.62).clamp(0.,1.);
                    for _ in 0..2{
                        let lateral=r*x.signum()*self.rng.range(0.8,2.6)*moving;
                        let velocity=lift(car.vel*0.15-f*self.rng.range(1.,3.5)+lateral,self.rng.range(0.7,2.1)*moving);
                        let scale=self.rng.range(0.75,1.45);let life=self.rng.range(0.38,0.75);
                        self.add(Puff{p:p+Vec3::Y*0.08,velocity,age:0.,life,amount:wetness*moving*load,mud:surface.mud.clamp(0.,1.),scale,kind:Kind::Water});
                    }
                }else if rear && rubber>0.225 && d<=WIDTH && !soil {
                    self.add(Puff{p:p+Vec3::Y*0.19,velocity:Vec3::new(0.48,0.91,0.),age:0.,life:1.18,
                        amount:rubber,mud:0.,scale:1.,kind:Kind::Smoke});
                }
                self.cool[i]=if soil{0.045+0.035*(1.-moving)}else{0.054};
            }
            let amount=if soil {
                moving*load*(0.15+0.24*surface.mud+0.20*slip+0.10*rubber)
            }else if rear&&d<=WIDTH{rubber}else{0.};
            if amount<(if soil{0.08}else{0.225}) {
                self.last[i]=None;continue;
            }
            if let Some(last)=self.last[i] {
                let dir=p-last;
                if dir.length_squared()<0.12 {continue;}
                // Don't draw a line across a teleport or after leaving a patch.
                if dir.length_squared()<9. {
                    let side=right(dir.xz().normalize_or_zero())*if soil{0.154}else{0.132};
                    let corner=|p:Vec2|lift(p,world.terrain(p)+0.060);
                    let corners=[corner(last.xz()-side),corner(last.xz()+side),corner(p.xz()+side),corner(p.xz()-side)];
                    if self.marks.len()==620{self.marks.pop_front();}
                    let life=if soil{44.}else{21.};
                    self.marks.push_back(Mark{corners,life,total:life,amount,soil,mud:surface.mud});
                }
            }
            self.last[i]=Some(p);
        }
    }
    pub fn mesh(&mut self, dir: Vec3) {
        self.mesh.0.clear();
        for mark in &self.marks {
            let fade=smooth(mark.life/(mark.total*0.19));
            let alpha=(mark.amount*if mark.soil{102.}else{143.}*fade).clamp(0.,255.) as u32;
            let color=if mark.soil{(44<<24)|(alpha<<16)|((mark.mud.clamp(0.,1.)*255.) as u32)<<8}else{TIREMARK|(alpha<<16)};
            self.mesh.smooth(mark.corners,[Vec3::Y;4],color);
        }
        let right=dir.cross(Vec3::Y).normalize_or_zero();
        // Bounded camera-sorted transient particles. Decals are always drawn
        // first; dust and spray use alpha blending instead of opaque smoke.
        let mut order:Vec<_>=self.puffs.iter().collect();
        order.sort_unstable_by(|a,b|b.p.dot(dir).total_cmp(&a.p.dot(dir)));
        for particle in order {
            let p=particle.p;
            let t=(particle.age/particle.life).clamp(0.,1.);
            let alpha=(particle.amount*235.*(1.-smooth(t))).clamp(0.,255.) as u32;
            let (width,height,mat)=match particle.kind {
                Kind::Dust=>(0.29+particle.age*1.45,0.18+particle.age*0.78,41<<24),
                Kind::Smoke=>(0.33+particle.age*1.38,0.33+particle.age*1.38,SMOKE),
                Kind::Water=>(0.085+t*0.22,0.19+t*0.28,42<<24),
                Kind::Stone=>(0.022,0.018,43<<24),
            };
            let a=right*width*particle.scale;let b=Vec3::Y*height*particle.scale;
            let u=Vec3::X;let v=Vec3::Y;
            self.mesh.smooth([p-a-b,p+a-b,p+a+b,p-a+b],[-u-v,u-v,u+v,-u+v],
                mat|(alpha<<16)|((particle.mud*255.) as u32)<<8);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dust_and_spray_are_exclusive_bounded_and_move_with_contact() {
        let mut w=World::new();
        let q=w.nearest(glam::vec2(665.,337.));let mut car=Car::on_surface(&w,q.pos,heading(q.dir));
        car.vel=q.dir*14.;
        for (i,tire) in car.wheels.iter_mut().enumerate(){tire.load=car.ride.loads[i].max(1800.);}
        let mut fx=Effects::default();
        for _ in 0..360{fx.tick(&w,&car);}
        assert!(fx.puffs.iter().any(|p|p.kind==Kind::Dust));
        assert!(!fx.puffs.iter().any(|p|p.kind==Kind::Water));assert!(fx.puffs.len()<=120);
        w.wet=true;let mut fx=Effects::default();
        for _ in 0..360{fx.tick(&w,&car);}
        assert!(!fx.puffs.iter().any(|p|p.kind==Kind::Dust));
        assert!(fx.puffs.iter().any(|p|p.kind==Kind::Water));
        fx.mesh(Vec3::Z);assert!(fx.mesh.0.iter().all(|p|p.p.iter().all(|x|x.is_finite())));
    }
}
