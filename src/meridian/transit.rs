//! Native Meridian city transit. Distances are metric arclength, not frame
//! indices. Each route uses its own road loop and the *same* shelter layout
//! used by the street renderer. The system is independent of simulation FPS.
use super::*;
use std::f32::consts::FRAC_PI_2;
pub const NUMBERS:[u8;3]=[7,12,24];
pub const COLORS:[u32;3]=[0x266c70,0x345b8c,0x967148];
pub const WHEEL:[f32;5]=include!("../../assets/meridian/transit/wheel_data.rs");
pub const HALF_LENGTH:f32=5.88;
pub const HALF_WIDTH:f32=1.275;
const LANE:f32=2.75;
const DWELL:f32=10.;
const LIMIT:f32=12.3;
const MAX_RENDER_DISTANCE:f32=260.;

#[derive(Clone,Copy,Debug)]
pub(crate) struct Stop {
    pub curb:Vec2,
    pub forward:Vec2,
}

#[derive(Clone,Copy,Debug)]
pub(crate) struct Visible {
    pub pos:Vec2,
    pub yaw:f32,
    pub route:usize,
    pub wheel:f32,
    pub brake:f32,
    pub doors:f32,
    pub speed:f32,
}
#[derive(Clone,Copy,Debug)]
struct Mark {
    distance:f32,
    stop:Stop,
}
#[derive(Clone,Copy,Debug)]
struct Signal { distance:f32, ns:bool }
#[derive(Clone,Copy,Debug)]
struct Driver {
    d:f32,
    speed:f32,
    next:usize,
    wait:f32,
    travel:f32,
    brake:f32,
}
struct Route {
    path:Vec<Vec2>,
    lengths:Vec<f32>,
    len:f32,
    stops:Vec<Mark>,
    signals:Vec<Signal>,
    buses:[Driver;2],
}
impl Route {
    fn pose(&self,d:f32)->(Vec2,Vec2) {
        let d=d.rem_euclid(self.len);
        let i=self.lengths.partition_point(|&v|v<=d).saturating_sub(1).min(self.path.len()-1);
        let a=self.path[i];
        let b=self.path[(i+1)%self.path.len()];
        let seg=(b-a).length();
        (a.lerp(b,((d-self.lengths[i])/seg.max(0.0001)).clamp(0.,1.)),(b-a).normalize_or_zero())
    }
    fn new(route:usize,available:&[Stop])->Self {
        // Western residential/port arc, central downtown loop, eastern arc.
        // Existing ordinary traffic circuits use roads -3,0,3 and j=-5,6.
        // None of these buses shares those longitudinal road centrelines.
        let (west,east,top,bottom)= [(-7,-5,-6,5),(-1,1,-4,5),(4,7,-6,4)][route];
        let blocks=[(west,bottom),(west,top),(east,top),(east,bottom)];
        let points=blocks.map(|(i,j)| node(i,j)+vec2(if i==west{LANE}else{-LANE},if j==bottom{-LANE}else{LANE}));
        let mut path=Vec::with_capacity(4200);
        let mut lengths=Vec::with_capacity(4200);
        let mut stops=Vec::new();
        let mut signals=Vec::new();
        let mut walked=0.;
        let push=|p:Vec2,path:&mut Vec<Vec2>, lengths:&mut Vec<f32>, walked:&mut f32|{
            if let Some(&last)=path.last(){
                let d=p.distance(last);
                if d<0.0001{return;}
                *walked+=d;
            }
            path.push(p);lengths.push(*walked);
        };
        let radius=7.8;
        for k in 0..4 {
            let next=(k+1)%4;
            let f=(points[next]-points[k]).normalize();
            let r=right(f);
            let start=points[k]+f*radius;
            let end=points[next]-f*radius;
            let len=start.distance(end);
            let ns=f.x.abs()<0.5;
            let (bi,bj)=blocks[k];
            let road_i=if ns {bi}else{bj};
            let outer=width(road_i)-1.72;
            // Reject the opposite curb, road crossings and very short pull-
            // ins. No fabricated stop is inserted into the network.
            let mut served=available.iter().filter_map(|&stop|{
                if stop.forward.dot(f)<0.99{return None;}
                let delta=stop.curb-start;
                let t=delta.dot(f);
                let lat=delta.dot(r);
                (t>38.&&t<len-38.&&(lat-(width(road_i)-LANE)).abs()<0.1).then_some((t,stop))
            }).collect::<Vec<_>>();
            served.sort_by(|a,b|a.0.total_cmp(&b.0));
            // Every appropriate shelter remains part of the scenery; a bus
            // serves a deterministic non-overlapping subset of stops.
            served.dedup_by(|a,b|(a.0-b.0).abs()<75.);
            let (i,j)=blocks[k];
            let steps=if ns {(blocks[next].1-j).abs()} else {(blocks[next].0-i).abs()};
            let mut control=Vec::new();
            for n in 1..=steps{
                let q=node(i+(f.x.round() as i32)*n,j+(f.y.round() as i32)*n);
                let along=(q-start).dot(f)-width(if ns{j+(f.y.round()as i32)*n}else{i+(f.x.round()as i32)*n})-5.6-HALF_LENGTH;
                if along>0.&&along<len{control.push((along,ns));}
            }
            let mut events=served.iter().map(|&(t,s)|(t,Some(s),None)).chain(control.iter().map(|&(t,ns)|(t,None,Some(ns)))).collect::<Vec<_>>();
            events.sort_by(|a,b|a.0.total_cmp(&b.0));
            let mut samples=(0..=(len.ceil()as usize)).map(|n|(n as f32).min(len)).collect::<Vec<_>>();
            samples.extend(events.iter().map(|x|x.0)); samples.sort_by(f32::total_cmp); samples.dedup_by(|a,b|(*a-*b).abs()<0.0002);
            for t in samples {
                let pull=served.iter().map(|&(at,_)|1.-smooth(((t-at).abs()-7.)/28.)).fold(0.,f32::max);
                let p=start+f*t+r*(outer-LANE)*pull;
                push(p,&mut path,&mut lengths,&mut walked);
                for &(ev,st,sg) in &events {
                    if (t-ev).abs()<0.0003{
                        if let Some(stop)=st{stops.push(Mark{distance:walked,stop});}
                        if let Some(ns)=sg{signals.push(Signal{distance:walked,ns});}
                    }
                }
            }
            for i in 1..=16 {
                let (s,c)=(i as f32*FRAC_PI_2/16.).sin_cos();
                // Exclude final point at closing seam; closure contributes
                // exact chord length below.
                if k==3&&i==16{continue;}
                let p=end+(f*s+r*(1.-c))*radius;
                push(p,&mut path,&mut lengths,&mut walked);
            }
        }
        let len=walked+path.last().unwrap().distance(path[0]);
        assert!(!stops.is_empty(), "route has no authored stop");
        let buses=std::array::from_fn(|n|{
            let next=(n*stops.len()/2)%stops.len();
            Driver{d:(stops[next].distance-23.).rem_euclid(len),speed:4.5,next,wait:0.,travel:0.,brake:0.}
        });
        Self{path,lengths,len,stops,signals,buses}
    }
    fn door_open(driver:&Driver)->f32{
        // The paired sliding leaves only move while the bus is stopped.
        smooth((DWELL-driver.wait)/0.8)*smooth(driver.wait/0.9)
    }
    fn tick(&mut self, p:Vec2,h:f32,clock:f32,dt:f32,obstacles:&[super::traffic::Visible]){
        let len=self.len;
        let old=self.buses;
        for i in 0..self.buses.len(){
            let mut b=old[i];
            let (pos,f)=self.pose(b.d);
            if b.wait>0.{
                b.wait=(b.wait-dt).max(0.);
                b.speed=0.;b.brake=1.;
                if b.wait<=0.{b.next=(b.next+1)%self.stops.len();}
                self.buses[i]=b;continue;
            }
            let stop=(self.stops[b.next].distance-b.d).rem_euclid(len);
            // Stop within a centimetre of the scheduled curb position,
            // even when the simulation uses an irregular sequence of dt.
            let next_gap=(old[(i+1)%2].d-b.d).rem_euclid(len)-16.;
            let mut gap=stop.min(next_gap);
            let sig=self.signals.partition_point(|s|s.distance<b.d-0.15);
            if let Some(s)=self.signals.get(sig%self.signals.len().max(1)){
                let dist=(s.distance-b.d).rem_euclid(len);
                let phase=(clock+if s.ns{0.}else{16.}).rem_euclid(32.);
                // Same signal offsets as existing traffic. Avoid abruptly
                // stopping a vehicle already committed to an intersection.
                if phase>=12.&&(dist>4.||b.speed<4.){gap=gap.min(dist);}
            }
            if h<9.5{
                let q=p-pos;
                if q.dot(f)>-0.25&&q.dot(right(f)).abs()<2.55{gap=gap.min(q.dot(f)-HALF_LENGTH-3.25);}
            }
            // Near junctions, yield to cars already intersecting the lane.
            for c in obstacles {
                let q=c.pos-pos;
                let ahead=q.dot(f);
                if ahead > 0.&&ahead < 22.&&q.dot(right(f)).abs()<2.5{
                    gap=gap.min(ahead-HALF_LENGTH-3.1);
                }
            }
            let (_,ahead_f)=self.pose(b.d+8.);
            let turn=(1.-f.dot(ahead_f)).clamp(0.,1.);
            let target=(gap.max(0.)*3.2).sqrt().min(LIMIT*(1.-0.52*turn));
            let before=b.speed;
            b.speed=(b.speed+(target-b.speed).clamp(-2.6*dt,1.15*dt)).min(gap.max(0.)/dt.max(0.001));
            let step=(b.speed*dt).max(0.);
            if stop<=step+0.012&&stop<0.3{
                b.d=self.stops[b.next].distance;
                b.speed=0.;b.wait=DWELL;
            }else{b.d=(b.d+step).rem_euclid(len);}
            b.travel=(b.travel+step).rem_euclid(TAU*WHEEL[4]);
            b.brake=((before-b.speed)/dt.max(0.001)/2.4).clamp(0.,1.).max(if b.speed<0.1{0.85}else{0.});
            self.buses[i]=b;
        }
    }
}
#[derive(Default)]
pub(crate) struct Transit {
    routes:Vec<Route>,
    pub visible:Vec<Visible>,
    #[cfg(target_os="linux")]
    pub(crate) diagnostic_hidden:bool,
}
impl Transit{
    pub(crate) fn tick(&mut self,p:Vec2,h:f32,clock:f32,dt:f32,cars:&[super::traffic::Visible],local:&mut Vec<Barrier>){
        self.visible.clear();
        if p.y> -1405.||!island(p){return;}
        if self.routes.is_empty(){
            let stops=super::street::transit_stops();
            self.routes=(0..NUMBERS.len()).map(|n|Route::new(n,&stops)).collect();
        }
        for (route,r) in self.routes.iter_mut().enumerate(){
            r.tick(p,h,clock,dt,cars);
            for b in &r.buses{
                let (pos,f)=r.pose(b.d);
                let d=p.distance_squared(pos);
                if d<MAX_RENDER_DISTANCE*MAX_RENDER_DISTANCE{
                    self.visible.push(Visible{pos,yaw:heading(f),route,wheel:b.travel/WHEEL[4],brake:b.brake,doors:Route::door_open(b),speed:b.speed});
                }
                if h<10. &&d<26.*26.{
                    // A continuous 12m capsule follows the real body; the
                    // ordinary player collision system already resolves it.
                    local.push(Barrier{a:pos-f*(HALF_LENGTH-HALF_WIDTH),b:pos+f*(HALF_LENGTH-HALF_WIDTH),radius:HALF_WIDTH,kind:Material::Rail,upper:false});
                }
            }
        }
    }
    pub(crate) fn snapshot(&self)->Vec<Visible>{
        #[cfg(target_os="linux")]
        if self.diagnostic_hidden{return Vec::new();}
        self.visible.clone()
    }
    #[cfg(target_os="linux")]
    pub(crate) fn previews(&mut self,route:usize,doors:bool,front:bool)->(Vec2,f32){
        if self.routes.is_empty(){
            let stops=super::street::transit_stops();
            self.routes=(0..NUMBERS.len()).map(|n|Route::new(n,&stops)).collect();
        }
        let r=&mut self.routes[route];
        let mark=r.stops.iter().find(|s|s.stop.curb.distance(PIN)<600.).copied().unwrap_or(r.stops[0]);
        let (pos,f)=r.pose(mark.distance);
        let idx=r.stops.iter().position(|x|x.distance==mark.distance).unwrap();
        r.buses[0]=Driver{d:mark.distance,speed:0.,next:idx,wait:if doors{DWELL/2.}else{DWELL},travel:0.,brake:1.};
        // Diagnostic positions one bus at its real station and the second at
        // half a circuit, preventing an accidental camera clipping a bus.
        let d=(mark.distance+r.len*0.5).rem_euclid(r.len);
        let next=r.stops.partition_point(|st|st.distance<d)%r.stops.len();
        r.buses[1]=Driver{d,speed:4.5,next,wait:0.,travel:0.,brake:0.};
        let player=if front{pos+f*15.-right(f)*4.1}else if doors{pos-f*9.+right(f)*1.0}else{pos-f*13.-right(f)*2.2};
        let view=(pos-player).normalize();
        (player,heading(view))
    }
}
/// Static timetable labels use precisely the same served-stop IDs as
/// the route builder. The immutable table is created once, not per sector.
pub(crate) fn served_route(curb:Vec2)->Option<usize>{
    static SERVED:std::sync::OnceLock<Vec<(Vec2,usize)>>=std::sync::OnceLock::new();
    let stops=SERVED.get_or_init(||{
        let available=super::street::transit_stops();
        (0..NUMBERS.len()).flat_map(|route|Route::new(route,&available).stops.into_iter().map(move|x|(x.stop.curb,route))).collect()
    });
    stops.iter().find_map(|&(at,route)|(at.distance_squared(curb)<0.0005).then_some(route))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn numbered_routes_follow_actual_shelters_and_clear_road(){
        let stops=super::street::transit_stops();
        assert!(stops.len()>40);
        for i in 0..NUMBERS.len(){
            let r=Route::new(i,&stops);
            println!("route {} length {:.1} stops {} signals {}",NUMBERS[i],r.len,r.stops.len(),r.signals.len());
            assert!(r.stops.len()>=3&&r.len>2000.);
            for s in &r.stops {
                let (p,f)=r.pose(s.distance);
                assert!(f.dot(s.stop.forward)>0.99);
                assert!((p+right(f)*1.72-s.stop.curb).length()<0.05);
                assert!(stops.iter().any(|st|(st.curb-s.stop.curb).length()<0.001));
            }
            let mut prev=r.pose(0.).0;
            let current=|p:Vec2| {let q=(p-ORIGIN)/BLOCK;let k=q.round();let a=(q-k)*BLOCK;a.x.abs()<=width(k.x as i32)+0.16||a.y.abs()<=width(k.y as i32)+0.16};
            for d in 1..=r.len as usize{
                let (p,f)=r.pose(d as f32);
                assert!(f.is_finite()&&f.length()>0.99&&island(p));
                assert!(p.distance(prev)<1.02);
                for x in [-HALF_WIDTH,HALF_WIDTH]{for z in [-HALF_LENGTH,0.,HALF_LENGTH]{
                    assert!(current(p+right(f)*x+f*z),"route {i} d={d} p={p:?} f={f:?} x={x} z={z}");
                }}
                prev=p;
            }
        }
    }
    #[test]
    fn transit_dwell_and_restart_are_simulated(){
        let stops=super::street::transit_stops();
        let mut r=Route::new(1,&stops);
        let stop=r.stops[0];
        r.buses[0]=Driver{d:stop.distance-15.,speed:5.,next:0,wait:0.,travel:0.,brake:0.};
        let mut opened=false;let mut restarted=false;let mut visits=0;
        for t in 0..18000 {
            let dt=1./30.;
            r.tick(Vec2::ZERO,0.,t as f32*dt,dt,&[]);
            let b=r.buses[0];
            assert!(b.speed.is_finite()&&b.speed<=LIMIT+0.01&&b.speed>=0.);
            assert!(b.travel.is_finite()&&(0.0..=TAU).contains(&(b.travel/WHEEL[4])));
            if b.wait>0.{
                assert!(b.speed==0.&&b.brake>=0.85);
                assert!((b.d-r.stops[b.next].distance).abs()<0.001);
                if Route::door_open(&b)>0.8{opened=true;}
            }
            if opened&&b.speed>2.&&b.next>0{restarted=true;}
            if b.wait>DWELL-dt{visits+=1;}
        }
        assert!(opened&&restarted&&visits>=2, "visits {visits}");
    }
    #[test]
    fn sweeps_do_not_touch_static_city_obstructions(){
        let available=super::street::transit_stops();
        let world=World::new();
        for id in 0..NUMBERS.len(){
            let r=Route::new(id,&available);
            for step in (0..r.len as usize).step_by(2){
                let (p,f)=r.pose(step as f32);
                for q in [-HALF_LENGTH,-HALF_LENGTH*0.5,0.,HALF_LENGTH*0.5,HALF_LENGTH]{
                    for side in [-HALF_WIDTH,0.,HALF_WIDTH]{
                        let v=p+f*q+right(f)*side;
                        for b in world.barriers(v){
                            if b.upper{continue;}
                            let ab=b.b-b.a;
                            let k=((v-b.a).dot(ab)/ab.length_squared().max(0.0001)).clamp(0.,1.);
                            let d=v.distance(b.a+k*ab);
                            assert!(d+0.05>=b.radius, "route {id} at {step}, body {v:?} static object {:?} -> {:?} clearance {d}",b.a,b.b);
                        }
                        assert!(!world.nearby(v).iter().any(|b|v.distance(b.center)+0.05<b.radius), "route {id} touches static obstacle at {v:?}");
                    }
                }
            }
        }
    }
    #[test]
    fn buses_are_not_spawned_on_other_islands(){
        let mut transit=Transit::default();let mut local=vec![];
        for p in [crate::road::START,crate::road::VILLAGE_PIN,crate::taiga::PIN,crate::winter::PIN]{
            transit.tick(p,6.,12.,1./60.,&[],&mut local);
            assert!(transit.visible.is_empty()&&local.is_empty()&&transit.routes.is_empty());
        }
    }
}
