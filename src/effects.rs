use crate::{mesh::*, physics::*, road::*};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::collections::VecDeque;
struct Mark {
    corners: [Vec3; 4],
    life: f32,
    total: f32,
    amount: f32,
    soil: bool,
    snow:bool,
    mud: f32,
}
#[derive(Clone, Copy, PartialEq)]
enum Kind { Smoke, Dust, Water, Stone, Powder, SnowClump }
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
struct Flake {p:Vec3,v:Vec3,size:f32,phase:f32}
pub struct Effects {
    marks: VecDeque<Mark>,
    puffs: VecDeque<Puff>,
    last: [Option<Vec3>; 4],
    pub mesh: Mesh,
    cool: [f32;4],
    rng: Rng,
    flakes:Vec<Flake>, flake_rng:Rng, weather_clock:f32,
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
            flakes:Vec::with_capacity(280),flake_rng:Rng(0x88c194),weather_clock:0.,
        }
    }
}
impl Effects {
    fn add(&mut self,p:Puff) {
        if self.puffs.len()==120 {self.puffs.pop_front();}
        self.puffs.push_back(p);
    }
    fn snowfall(&mut self,world:&World,car:&Car){
        let cold=crate::winter::climate(car.pos);
        if cold<0.025{self.flakes.clear();return;}
        self.weather_clock+=DT;
        let storm=world.wet;
        let count=((if storm{280.}else{112.})*cold)as usize;
        let gust=if storm{6.2+2.3*(self.weather_clock*0.72).sin()}else{1.20+0.55*(self.weather_clock*0.64).sin()};
        // Local, recirculated volume (not a map-wide particle field). Depth
        // testing hides flakes behind trees and the chassis.
        let center=lift(car.pos,car.ride.height+5.7);
        let rng=&mut self.flake_rng;
        let spawn=|r:&mut Rng,top:bool|Flake{
            p:center+glam::vec3(r.range(-17.,17.),if top{r.range(6.,10.)}else{r.range(-5.,10.)},r.range(-17.,17.)),
            v:glam::vec3(gust*r.range(0.65,1.2),-r.range(0.8,2.0),gust*0.27+r.range(-0.4,0.4)),
            size:r.range(0.022,0.063),phase:r.range(0.,6.283)};
        self.flakes.truncate(count);
        while self.flakes.len()<count{self.flakes.push(spawn(rng,false));}
        for flake in &mut self.flakes{
            let wiggle=(self.weather_clock*2.1+flake.phase).sin()*0.25;
            flake.v.x+=(gust-flake.v.x)*DT*0.65;
            flake.p+=(flake.v+Vec3::new(0.,0.,wiggle))*DT;
            let rel=flake.p-center;
            if rel.y< -7.||rel.x.abs()>19.||rel.z.abs()>19.||rel.y>13.{*flake=spawn(rng,true);}
        }
    }
    pub fn tick(&mut self, world: &World, car: &Car) {
        self.snowfall(world,car);
        let f = forward(car.yaw);
        let r = right(f);
        for p in &mut self.marks { p.life-=DT; }
        self.marks.retain(|p|p.life>0.);
        for p in &mut self.puffs {
            p.age+=DT;
            match p.kind {
                Kind::Water|Kind::Stone|Kind::SnowClump => {
                    p.velocity.y-=DT*9.81;
                    p.velocity*=1.-DT*if p.kind==Kind::Water{2.0}else{0.3};
                }
                Kind::Dust|Kind::Smoke|Kind::Powder=>{
                    p.velocity*=1.-DT*1.15;
                    p.velocity.y+=DT*0.23;
                    if p.kind==Kind::Powder{p.velocity.x+=DT*if world.wet{2.3}else{0.5};}
                }
            }
            p.p+=p.velocity*DT;
        }
        self.puffs.retain(|p|p.age<p.life&&(p.kind==Kind::Dust||p.kind==Kind::Smoke||p.kind==Kind::Powder||p.p.y>world.terrain(p.p.xz())+0.008));
        let speed=car.speed();
        for (i,(x,y)) in car.model.axles().iter().copied().enumerate() {
            self.cool[i]-=DT;
            let pos=car.pos+f*y+r*x;
            let d=world.road_distance(pos);
            let surface=if car.wheels[i].surface.winter>0.001{car.wheels[i].surface}else{world.surface_at(pos,d)};
            let p=lift(pos,world.wheel_height(pos,d,car.ride.height)+0.061);
            let tire=car.wheels[i];
            let slip=tire.slip.abs().min(1.);
            let rubber=tire.rubber;
            let soil=surface.soil>0.15 || surface.grass>0.68;
            let snow=surface.snow>0.035||surface.ice>0.05;
            let moving=smooth((speed-1.5)/8.);
            let load=smooth(tire.load/1500.);
            let event=self.cool[i]<=0.&&moving*load>0.02;
            let rear=i>=2;
            if event {
                if snow {
                    // Available powder, actual contact load and longitudinal
                    // and rear/side slip drive the cloud. Bare polished ice
                    // alone creates tracks, not clouds of fictitious snow.
                    let spin=smooth(slip*2.5);let slide=smooth((car.rear_slip_angle().abs()-0.035)/0.18);
                    let amount=surface.snow*moving*load*(0.60+0.95*spin+0.95*slide);
                    if amount>0.025 {
                        let count=if amount>0.75{3}else if amount>0.25{2}else{1};
                        for _ in 0..count{
                            let side=r*x.signum()*self.rng.range(0.6,1.5);
                            let throw=0.8+speed*(0.08+spin*0.08)+slide*1.4;
                            let velocity=lift(car.vel*0.09-f*throw+side,self.rng.range(0.4,1.15)+spin*0.6);
                            let scale=self.rng.range(0.68,1.18);let life=self.rng.range(0.85,1.55);
                            self.add(Puff{p:p+Vec3::Y*0.08,velocity,age:0.,life,amount:amount.min(1.),mud:0.,scale,kind:Kind::Powder});
                        }
                        if amount>0.19&&self.rng.next_f()<0.48{
                            let velocity=lift(car.vel*0.12-f*self.rng.range(1.5,4.0)+r*x.signum()*self.rng.range(0.5,2.2),self.rng.range(0.5,2.4));
                            let scale=self.rng.range(0.7,1.28);
                            self.add(Puff{p:p+Vec3::Y*0.055,velocity,age:0.,life:0.69,amount:0.86,mud:0.,scale,kind:Kind::SnowClump});
                        }
                    }
                }else if soil && surface.dust>0.08 {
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
                }else if world.wetness(pos)>0. && (surface.water>0.005||surface.mud>0.24) && speed>3. {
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
                self.cool[i]=if snow{0.048+0.04*(1.-moving)}else if soil{0.045+0.035*(1.-moving)}else{0.054};
            }
            let amount=if snow {moving*load*(0.30+0.35*surface.snow+0.15*slip+0.12*rubber)}else if soil {
                moving*load*(0.15+0.24*surface.mud+0.20*slip+0.10*rubber)
            }else if rear&&d<=WIDTH{rubber}else{0.};
            if amount<(if snow||soil{0.08}else{0.225}) {
                self.last[i]=None;continue;
            }
            if let Some(last)=self.last[i] {
                let dir=p-last;
                if dir.length_squared()<0.12 {continue;}
                // Don't draw a line across a teleport or after leaving a patch.
                if dir.length_squared()<9. {
                    let side=right(dir.xz().normalize_or_zero())*if car.model.is_x6(){(if i<2{0.1475}else{0.1575})*if snow{1.13}else{1.}}else if snow{0.172}else if soil{0.154}else{0.132};
                    let corner=|p:Vec2|lift(p,world.wheel_height(p,world.road_distance(p),car.ride.height)+0.060);
                    let corners=[corner(last.xz()-side),corner(last.xz()+side),corner(p.xz()+side),corner(p.xz()-side)];
                    if self.marks.len()==620{self.marks.pop_front();}
                    let life=if snow{if world.wet{24.}else{62.}}else if soil{44.}else{21.};
                    self.marks.push_back(Mark{corners,life,total:life,amount,soil,snow,mud:if snow{surface.ice}else{surface.mud}});
                }
            }
            self.last[i]=Some(p);
        }
    }
    #[cfg(test)]
    pub fn mesh(&mut self, dir: Vec3) { self.mesh_quality(dir,1); }
    pub fn mesh_quality(&mut self, dir: Vec3,quality:i32) {
        self.mesh.0.clear();
        for mark in &self.marks {
            let fade=smooth(mark.life/(mark.total*0.19));
            let alpha=(mark.amount*if mark.snow{176.}else if mark.soil{102.}else{143.}*fade).clamp(0.,255.) as u32;
            let color=if mark.snow{(105<<24)|(alpha<<16)|((mark.mud.clamp(0.,1.)*255.) as u32)<<8}else if mark.soil{(44<<24)|(alpha<<16)|((mark.mud.clamp(0.,1.)*255.) as u32)<<8}else{TIREMARK|(alpha<<16)};
            if mark.snow {
                // UV-like cross-section/longitudinal coordinates fit the
                // existing packed vertex without allocating a decal texture.
                self.mesh.smooth(mark.corners,[-Vec3::X-Vec3::Y,Vec3::X-Vec3::Y,Vec3::X+Vec3::Y,-Vec3::X+Vec3::Y],color);
            }else{self.mesh.smooth(mark.corners,[Vec3::Y;4],color);}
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
                Kind::Powder=>(0.22+particle.age*1.18,0.18+particle.age*0.72,102<<24),
                Kind::SnowClump=>(0.035,0.025,103<<24),
            };
            let a=right*width*particle.scale;let b=Vec3::Y*height*particle.scale;
            let u=Vec3::X;let v=Vec3::Y;
            self.mesh.smooth([p-a-b,p+a-b,p+a+b,p-a+b],[-u-v,u-v,u+v,-u+v],
                mat|(alpha<<16)|((particle.mud*255.) as u32)<<8);
        }
        let cap=match quality{0=>96,1=>185,_=>280};
        for flake in self.flakes.iter().take(cap){
            let p=flake.p;let a=right*flake.size;let b=Vec3::Y*flake.size*(1.+flake.v.x.abs()*0.21);
            let drift=right*flake.v.x*flake.size*0.14;let u=Vec3::X;let v=Vec3::Y;
            self.mesh.smooth([p-a-b-drift,p+a-b-drift,p+a+b+drift,p-a+b+drift],[-u-v,u-v,u+v,-u+v],(104<<24)|(192<<16));
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn winter_contact_powder_and_local_flakes_are_bounded(){
        let mut w=World::new();
        let p=crate::winter::PIN+glam::vec2(36.,44.);
        let mut c=Car::on_surface(&w,p,0.);
        let mut fx=Effects::default();
        c.vel=Vec2::NEG_Y*12.;
        for tire in &mut c.wheels{tire.load=3500.;tire.slip=0.45;}
        for _ in 0..240{fx.tick(&w,&c);}
        assert!(fx.puffs.iter().any(|p|p.kind==Kind::Powder));
        assert!(fx.puffs.len()<=120&&fx.flakes.len()==112);
        w.wet=true;for _ in 0..240{fx.tick(&w,&c);}
        assert!(fx.flakes.len()==280);
        fx.mesh_quality(Vec3::Z,0);
        let lo=fx.mesh.0.len();fx.mesh_quality(Vec3::Z,2);assert!(fx.mesh.0.len()>lo);
        c.vel=Vec2::ZERO;for tire in &mut c.wheels{tire.load=0.;}
        fx.puffs.clear();for _ in 0..180{fx.tick(&w,&c);}
        assert!(fx.puffs.is_empty());
    }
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

// Exact original mark material/geometry stream, excluding legacy puff/flake
// geometry because Engine 2 has its own physical particle system. Existing
// gameplay continues to use mesh_quality as before.
#[cfg(feature="vulkan-lab")]
impl Effects{
    pub(crate) fn engine2_marks(&self)->Mesh{
        let mut mesh=Mesh::default();
        for mark in &self.marks{
            let fade=smooth(mark.life/(mark.total*0.19));
            let alpha=(mark.amount*if mark.snow{176.}else if mark.soil{102.}else{143.}*fade).clamp(0.,255.)as u32;
            let color=if mark.snow{(105<<24)|(alpha<<16)|((mark.mud.clamp(0.,1.)*255.)as u32)<<8}
                else if mark.soil{(44<<24)|(alpha<<16)|((mark.mud.clamp(0.,1.)*255.)as u32)<<8}
                else{TIREMARK|(alpha<<16)};
            if mark.snow{mesh.smooth(mark.corners,[-Vec3::X-Vec3::Y,Vec3::X-Vec3::Y,Vec3::X+Vec3::Y,-Vec3::X+Vec3::Y],color);}
            else{mesh.smooth(mark.corners,[Vec3::Y;4],color);}
        }
        mesh
    }
}
