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
const TURN_SETBACK:f32=7.55;
const TURN_RAMP:f32=0.12;
const LAT_ACCEL:f32=1.15;
const COMFORT_BRAKE:f32=1.45;
const ACCEL:f32=1.05;
const MAX_BRAKE:f32=2.35;
const JERK:f32=1.6;
const WHEELBASE:f32=WHEEL[0]-WHEEL[2];

// Symmetric curvature ramp, constant-radius middle, zero curvature at
// the straight junctions. Integrated/normalized once per route.
fn corner_heading(t:f32)->f32{
    let x=t.clamp(0.,1.);
    let q=if x<TURN_RAMP{x*x/(2.*TURN_RAMP)}
          else if x>1.-TURN_RAMP{1.-TURN_RAMP-(1.-x)*(1.-x)/(2.*TURN_RAMP)}
          else{x-TURN_RAMP*0.5};
    FRAC_PI_2*q/(1.-TURN_RAMP)
}
fn corner_vector(t:f32)->Vec2{let (s,c)=corner_heading(t).sin_cos();vec2(c,s)}
fn quintic(t:f32)->(f32,f32){
    let u=t.clamp(0.,1.);
    (u*u*u*(10.+u*(-15.+6.*u)),30.*u*u*(1.-u)*(1.-u))
}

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
    pub steer:f32,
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
    accel:f32,
}
struct Route {
    path:Vec<Vec2>,
    tangents:Vec<Vec2>,
    lengths:Vec<f32>,
    speed_caps:Vec<f32>,
    len:f32,
    stops:Vec<Mark>,
    signals:Vec<Signal>,
    buses:[Driver;2],
}
impl Route {
    /// Cubic Hermite arclength table; exact analytical unit tangents at
    /// shared nodes remove the old one-metre and 5.625-degree yaw steps.
    fn track(&self,d:f32)->(Vec2,Vec2) {
        let d=d.rem_euclid(self.len);
        let i=self.lengths.partition_point(|&v|v<=d).saturating_sub(1).min(self.path.len()-1);
        let j=(i+1)%self.path.len();
        let a=self.path[i];let delta=self.path[j]-a;
        let seg=(if j==0{self.len}else{self.lengths[j]})-self.lengths[i];
        let t=((d-self.lengths[i])/seg.max(0.0001)).clamp(0.,1.);
        let t2=t*t;let t3=t2*t;
        let u=self.tangents[i]*seg;let v=self.tangents[j]*seg;
        let p=a+delta*(3.*t2-2.*t3)+u*(t3-2.*t2+t)+v*(t3-t2);
        let f=(delta*(6.*t-6.*t2)+u*(3.*t2-4.*t+1.)+v*(3.*t2-2.*t)).normalize_or_zero();
        (p,f)
    }
    /// Kinematic bicycle: the real rear axle follows the route tangent
    /// without lateral sliding; the rigid body and front axle are offset by
    /// the source wheelbase. Inner/outer steering is derived in the shader.
    fn axles(&self,d:f32)->(Vec2,Vec2,f32) {
        let rear_d=d+WHEEL[2];
        let (rear,f)=self.track(rear_d);
        let steer=(WHEELBASE*self.signed_curvature(rear_d)).atan().clamp(-0.77,0.77);
        (rear-f*WHEEL[2],f,steer)
    }
    fn pose(&self,d:f32)->(Vec2,Vec2){let(p,f,_)=self.axles(d);(p,f)}
    fn signed_curvature(&self,d:f32)->f32{
        let a=self.track(d-0.75).1;let b=self.track(d+0.75).1;
        crate::road::wrap(heading(b)-heading(a))/1.5
    }
    fn curvature(&self,d:f32)->f32{self.signed_curvature(d).abs()}
    fn turn_limit(&self,d:f32)->f32{
        // Speed plan is built once from the exact curvature, then propagated
        // backward using a gentle 0.65 m/s² braking envelope. Ten metres
        // preview gives the jerk-limited longitudinal controller room to act.
        [0.,5.,10.].into_iter().fold(LIMIT,|cap,preview|{
            let d=(d+WHEEL[2]+preview).rem_euclid(self.len);
            let i=self.lengths.partition_point(|&v|v<=d).saturating_sub(1).min(self.path.len()-1);
            let j=(i+1)%self.path.len();
            let span=if j==0{self.len-self.lengths[i]}else{self.lengths[j]-self.lengths[i]};
            let t=((d-self.lengths[i])/span.max(0.0001)).clamp(0.,1.);
            cap.min(self.speed_caps[i]*(1.-t)+self.speed_caps[j]*t)
        })
    }
    fn new(route:usize,available:&[Stop])->Self {
        // Western residential/port arc, central downtown loop, eastern arc.
        // Existing ordinary traffic circuits use roads -3,0,3 and j=-5,6.
        // None of these buses shares those longitudinal road centrelines.
        let (west,east,top,bottom)= [(-7,-5,-6,5),(-1,1,-4,5),(4,7,-6,4)][route];
        let blocks=[(west,bottom),(west,top),(east,top),(east,bottom)];
        let points=blocks.map(|(i,j)| node(i,j)+vec2(if i==west{LANE}else{-LANE},if j==bottom{-LANE}else{LANE}));
        let mut path=Vec::with_capacity(4200);
        let mut lengths=Vec::with_capacity(8200);
        let mut tangents=Vec::with_capacity(8200);
        let mut stops=Vec::new();
        let mut signals=Vec::new();
        let mut walked=0.;
        let push=|p:Vec2,f:Vec2,path:&mut Vec<Vec2>, tangents:&mut Vec<Vec2>,lengths:&mut Vec<f32>, walked:&mut f32|{
            if let Some(&last)=path.last(){
                let d=p.distance(last);
                if d<0.0001{return;}
                *walked+=d;
            }
            path.push(p);tangents.push(f);lengths.push(*walked);
        };
        let radius=TURN_SETBACK;
        // A 48-step Simpson integral gives the normalized, symmetric turn.
        // Its terminal x and y match; scale to the exact road endpoints.
        let turn:Vec<(Vec2,Vec2)>={
            let mut q=Vec2::ZERO;let mut v=vec![(q,Vec2::X)];
            for i in 0..48{
                let a=i as f32/48.;let b=(i+1)as f32/48.;
                q+=(corner_vector(a)+corner_vector((a+b)*0.5)*4.+corner_vector(b))/(6.*48.);
                v.push((q,corner_vector(b)));
            }
            let scale=radius*2./(q.x+q.y);
            for pair in &mut v{pair.0*=scale;}
            v[48]=(Vec2::splat(radius),Vec2::Y);
            v
        };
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
            let mut samples=(0..=((len*2.).ceil()as usize)).map(|n|(n as f32*0.5).min(len)).collect::<Vec<_>>();
            samples.extend(events.iter().map(|x|x.0)); samples.sort_by(f32::total_cmp); samples.dedup_by(|a,b|(*a-*b).abs()<0.0002);
            for t in samples {
                let (pull,slope)=served.iter().enumerate().map(|(idx,&(at,_))|{
                    // Longer transitions keep the front overhang inside the
                    // road. Adjacent stops and corner endpoints remain C2,
                    // because each taper ends before the next begins.
                    let left=if idx==0{at}else{(at-served[idx-1].0)*0.5};
                    let right=if idx+1==served.len(){len-at}else{(served[idx+1].0-at)*0.5};
                    let taper=(left.min(right)-6.).clamp(24.,42.);
                    let delta=t-at;let (q,dq)=quintic((delta.abs()-6.)/taper);
                    (1.-q,-dq*delta.signum()/taper)
                }).max_by(|a,b|a.0.total_cmp(&b.0)).unwrap_or((0.,0.));
                let p=start+f*t+r*(outer-LANE)*pull;
                let tangent=(f+r*(outer-LANE)*slope).normalize();
                push(p,tangent,&mut path,&mut tangents,&mut lengths,&mut walked);
                for &(ev,st,sg) in &events {
                    if (t-ev).abs()<0.0003{
                        if let Some(stop)=st{stops.push(Mark{distance:walked,stop});}
                        if let Some(ns)=sg{signals.push(Signal{distance:walked,ns});}
                    }
                }
            }
            for (i,&(offset,tangent)) in turn.iter().enumerate().skip(1) {
                if k==3&&i==48{continue;}
                let p=end+f*offset.x+r*offset.y;
                push(p,f*tangent.x+r*tangent.y,&mut path,&mut tangents,&mut lengths,&mut walked);
            }
        }
        let len=walked+path.last().unwrap().distance(path[0]);
        assert!(!stops.is_empty(), "route has no authored stop");
        let buses=std::array::from_fn(|n|{
            let next=(n*stops.len()/2)%stops.len();
            Driver{d:(stops[next].distance-23.).rem_euclid(len),speed:4.5,next,wait:0.,travel:0.,accel:0.,brake:0.}
        });
        let mut result=Self{path,tangents,lengths,speed_caps:Vec::new(),len,stops,signals,buses};
        let mut caps=result.lengths.iter().map(|&d|(LAT_ACCEL/result.curvature(d).max(0.0001)).sqrt().min(LIMIT)).collect::<Vec<_>>();
        let n=caps.len();
        for _ in 0..2{for i in (0..n).rev(){
            let j=(i+1)%n;
            let span=if j==0{len-result.lengths[i]}else{result.lengths[j]-result.lengths[i]};
            caps[i]=caps[i].min((caps[j]*caps[j]+2.*0.65*span).sqrt());
        }}
        result.speed_caps=caps;
        result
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
                b.speed=0.;b.accel=0.;b.brake=1.;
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
                let difference=s.distance-b.d;let dist=if difference.abs()<0.15{0.}else{difference.rem_euclid(len)};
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
            // Look through the bend or pull-in as well as directly ahead.
            // Only nearby candidate bodies participate, so there is no city-
            // wide scan or extra collision mesh. The stopped vehicle remains
            // outside the predicted swept nose of the turning bus.
            if self.turn_limit(b.d)<LIMIT-0.5{
                let close_player=h<9.5&&p.distance_squared(pos)<36.*36.&&((p-pos).dot(f)>-1.);
                let nearby=obstacles.iter().filter(|c|c.pos.distance_squared(pos)<36.*36.&&(c.pos-pos).dot(f)>-1.).collect::<Vec<_>>();
                if close_player||!nearby.is_empty(){
                    for offset in [4.,8.,12.,17.,23.]{
                        let (q,dir)=self.pose(b.d+offset);
                        let hit=|at:Vec2|{
                            let a=at-q;let along=a.dot(dir);
                            along> -0.5&&along<HALF_LENGTH+3.1&&a.dot(right(dir)).abs()<2.62
                        };
                        if (close_player&&hit(p))||nearby.iter().any(|c|hit(c.pos)){
                            gap=gap.min(offset-2.0);
                            break;
                        }
                    }
                }
            }
            let target=(gap.max(0.)*2.*COMFORT_BRAKE).sqrt().min(self.turn_limit(b.d));
            let before=b.speed;
            let desired=((target-b.speed)*1.55).clamp(-MAX_BRAKE,ACCEL);
            b.accel+=(desired-b.accel).clamp(-JERK*dt,JERK*dt);
            b.speed=(b.speed+b.accel*dt).clamp(0.,LIMIT);
            if b.speed<=0.001&&b.accel<0.{b.accel=0.;}
            let nominal=(before+b.speed)*0.5*dt;
            // Hard safety is used only when an unexpected obstruction is
            // already inside the available stopping distance.
            let step=nominal.min(gap.max(0.));
            if step+0.0001<nominal{
                b.speed=0.;b.accel=0.;
            }
            if stop<=step+0.012&&stop<0.3 {
                b.d=self.stops[b.next].distance;
                b.speed=0.;b.accel=0.;b.wait=DWELL;
            }else{b.d=(b.d+step).rem_euclid(len);}
            b.travel=(b.travel+step).rem_euclid(TAU*WHEEL[4]);
            b.brake=(-b.accel/2.4).clamp(0.,1.).max(if b.speed<0.1{0.85}else{0.});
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
                let (pos,f,steer)=r.axles(b.d);
                let d=p.distance_squared(pos);
                if d<MAX_RENDER_DISTANCE*MAX_RENDER_DISTANCE{
                    self.visible.push(Visible{pos,yaw:heading(f),route,wheel:b.travel/WHEEL[4],brake:b.brake,doors:Route::door_open(b),speed:b.speed,steer});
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
    pub(crate) fn preview_turn(&mut self)->(Vec2,f32,Vec3,Vec3,f32){
        if self.routes.is_empty(){
            let stops=super::street::transit_stops();
            self.routes=(0..NUMBERS.len()).map(|n|Route::new(n,&stops)).collect();
        }
        let r=&mut self.routes[1];
        let corner=r.lengths.iter().copied().find(|&d|r.curvature(d)>0.09&&d>25.).unwrap();
        let start=(corner-WHEEL[2]-4.).rem_euclid(r.len);
        let next=r.stops.partition_point(|st|st.distance<start)%r.stops.len();
        r.buses[0]=Driver{d:start,speed:r.turn_limit(start),next,wait:0.,travel:0.,accel:0.,brake:0.};
        let other=(start+r.len*0.5).rem_euclid(r.len);
        let next=r.stops.partition_point(|st|st.distance<other)%r.stops.len();
        r.buses[1]=Driver{d:other,speed:4.5,next,wait:0.,travel:0.,accel:0.,brake:0.};
        let (entry,f)=r.track(corner-10.);
        let (middle,_)=r.pose(corner-WHEEL[2]+7.);
        let player=entry-f*24.-right(f)*2.2;
        let eye=crate::road::lift(entry-f*10.-right(f)*4.7,9.2);
        let look=crate::road::lift(middle,7.6);
        // Use the incoming road's green phase, rather than the next
        // downstream signal on the new heading after the junction.
        let clock=if f.x.abs()<0.5{2.}else{18.};
        (player,heading(f),eye,look,clock)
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
        r.buses[0]=Driver{d:mark.distance,speed:0.,next:idx,wait:if doors{DWELL/2.}else{DWELL},travel:0.,accel:0.,brake:1.};
        // Diagnostic positions one bus at its real station and the second at
        // half a circuit, preventing an accidental camera clipping a bus.
        let d=(mark.distance+r.len*0.5).rem_euclid(r.len);
        let next=r.stops.partition_point(|st|st.distance<d)%r.stops.len();
        r.buses[1]=Driver{d,speed:4.5,next,wait:0.,travel:0.,accel:0.,brake:0.};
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
            println!("route {} length {:0.1} stops {} signals {}",NUMBERS[i],r.len,r.stops.len(),r.signals.len());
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
                assert!(p.distance(prev)<1.11);
                for x in [-HALF_WIDTH,HALF_WIDTH]{for z in [-HALF_LENGTH,0.,HALF_LENGTH]{
                    assert!(current(p+right(f)*x+f*z),"route {i} d={d} p={p:?} f={f:?} x={x} z={z}");
                }}
                prev=p;
            }
        }
    }
    #[test]
    fn steering_is_continuous_with_real_axle_geometry(){
        let available=super::street::transit_stops();
        for id in 0..NUMBERS.len(){
            let r=Route::new(id,&available);
            assert_eq!(r.stops.len(),[4,5,7][id]);
            let mut max_curv=0f32;let mut max_yaw=0f32;let mut max_steer=0f32;
            let mut prev=r.axles(0.);
            for n in 1..=(r.len*10.)as usize{
                let d=n as f32/10.;let now=r.axles(d);
                assert!(now.0.is_finite()&&now.1.length()>0.999&&now.2.is_finite());
                let yaw=crate::road::wrap(heading(now.1)-heading(prev.1)).abs();
                max_yaw=max_yaw.max(yaw);
                max_curv=max_curv.max(r.curvature(d));
                max_steer=max_steer.max(now.2.abs());
                let rear=now.0+now.1*WHEEL[2];
                assert!(rear.distance(r.track(d+WHEEL[2]).0)<0.002);
                assert!(now.0.distance(prev.0)<0.15);
                prev=now;
            }
            println!("TRANSIT_CURVE {} radius {:0.2}m yaw_jump_10cm {:0.3}deg steering {:0.2}deg",NUMBERS[id],1./max_curv,max_yaw.to_degrees(),max_steer.to_degrees());
            assert!(max_curv<0.17&&max_yaw<0.026&&max_steer<0.78,"route {id} curvature {max_curv} yaw {max_yaw}");
            let end=r.axles(r.len-0.05);let start=r.axles(0.05);
            assert!(crate::road::wrap(heading(end.1)-heading(start.1)).abs()<0.03);
        }
    }
    #[test]
    fn buses_slow_before_turns_and_accelerate_without_steps(){
        let available=super::street::transit_stops();
        for id in 0..NUMBERS.len(){
            let mut r=Route::new(id,&available);
            let peak=(0..r.len as usize).max_by(|&a,&b|r.curvature(a as f32).total_cmp(&r.curvature(b as f32))).unwrap()as f32;
            let start=(peak-38.).rem_euclid(r.len);
            let next=r.stops.partition_point(|st|st.distance<start)%r.stops.len();
            r.buses[0]=Driver{d:start,speed:9.,next,wait:0.,travel:0.,accel:0.,brake:0.};
            let mut max_jerk=0f32;let mut max_lat=0f32;let mut max_turn_speed=0f32;let mut crossed=false;
            for _tick in 0..4200{
                let dt=1./60.;let old=r.buses[0];
                // Green for the next actual junction; no artificial obstacles.
                let idx=r.signals.partition_point(|s|s.distance<old.d-0.15)%r.signals.len();
                let clock=if r.signals[idx].ns{2.}else{18.};
                r.tick(Vec2::ZERO,0.,clock,dt,&[]);
                let b=r.buses[0];
                if old.speed>0.3&&b.speed>0.3&&b.wait==0.{max_jerk=max_jerk.max((b.accel-old.accel).abs()/dt);}
                let k=r.curvature(b.d+WHEEL[2]);
                max_lat=max_lat.max(k*b.speed*b.speed);
                if k>0.09{crossed=true;max_turn_speed=max_turn_speed.max(b.speed);}
            }
            println!("TRANSIT_RIDE {} lateral {:0.3} m/s² jerk {:0.3} m/s³ turn {:0.2} km/h",NUMBERS[id],max_lat,max_jerk,max_turn_speed*3.6);
            assert!(crossed&&max_lat<2.1&&max_jerk<JERK+0.05&&max_turn_speed<5.5,"route {id} lat {max_lat} turn speed {max_turn_speed}");
        }
    }
    #[test]
    fn transit_dwell_and_restart_are_simulated(){
        let stops=super::street::transit_stops();
        let mut r=Route::new(1,&stops);
        let stop=r.stops[0];
        r.buses[0]=Driver{d:stop.distance-15.,speed:5.,next:0,wait:0.,travel:0.,accel:0.,brake:0.};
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
    fn red_signal_and_player_are_respected_without_overshoot(){
        let stops=super::street::transit_stops();
        let mut r=Route::new(1,&stops);
        let sig=r.signals.iter().copied().find(|s|s.distance>65.&&r.stops.iter().all(|st|(st.distance-s.distance).abs()>45.)).unwrap();
        let start=sig.distance-35.;
        let mark=r.stops.partition_point(|st|st.distance<start)%r.stops.len();
        r.buses[0]=Driver{d:start,speed:8.,next:mark,wait:0.,travel:0.,accel:0.,brake:0.};
        let red=if sig.ns{20.}else{4.};
        for _ in 0..900{r.tick(Vec2::ZERO,0.,red,1./60.,&[]);}
        assert!(r.buses[0].speed<0.03&&r.buses[0].d<=sig.distance+0.02&&sig.distance-r.buses[0].d<0.9);
        let green=if sig.ns{2.}else{18.};
        for _ in 0..300{r.tick(Vec2::ZERO,0.,green,1./60.,&[]);}
        assert!(r.buses[0].d>sig.distance+1.0);
        let b=r.buses[0];let obstacle=r.pose(b.d+15.).0;
        for i in 0..600{
            let dt=if i%2==0{1./45.}else{1./75.};
            r.tick(obstacle,6.,green,dt,&[]);
            let (q,f)=r.pose(r.buses[0].d);
            assert!(obstacle.distance(q)>HALF_LENGTH+1.0||((obstacle-q).dot(right(f))).abs()>2.6);
        }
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
