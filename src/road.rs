// World coordinates in metres. A heading of zero points down -Z.
use glam::{vec2, vec3, Vec2, Vec3, Vec3Swizzles};
use crate::terrain::{self,Surface,Relief};

pub fn lift(v: Vec2, h: f32) -> Vec3 {
    vec3(v.x, h, v.y)
}
pub fn forward(yaw: f32) -> Vec2 {
    vec2(yaw.sin(), -yaw.cos())
}
pub fn right(f: Vec2) -> Vec2 {
    vec2(-f.y, f.x)
}
pub fn heading(f: Vec2) -> f32 {
    f.x.atan2(-f.y)
}
pub fn wrap(a: f32) -> f32 {
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}
pub fn smooth(v: f32) -> f32 {
    let t = v.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
pub const WIDTH: f32 = 6.25;
pub const PLAZA: Vec2 = Vec2::new(161., -145.);
pub const PLAZA_R: f32 = 49.;
pub const START: Vec2 = Vec2::new(239., 109.);
const MAIN: &[(f32, f32)] = &[
    (237., 215.),
    (236., 152.),
    (235., 85.),
    (217., 12.),
    (198., -66.),
    (199., -145.),
    (214., -214.),
    (186., -267.),
    (100., -316.),
    (29., -312.),
    (-12., -261.),
    (-84., -241.),
    (-173., -274.),
    (-258., -230.),
    (-249., -154.),
    (-168., -119.),
    (-151., -79.),
    (-215., -33.),
    (-287., 30.),
    (-272., 112.),
    (-196., 142.),
    (-159., 190.),
    (-206., 256.),
    (-152., 310.),
    (-50., 284.),
    (41., 238.),
    (120., 251.),
    (210., 284.),
];
const PASS: &[(f32, f32)] = &[
    (29., -312.),
    (57., -237.),
    (128., -174.),
    (161., -145.),
    (105., -107.),
    (24., -84.),
    (-46., -143.),
    (-115., -110.),
    (-151., -79.),
];
const RIDGE: &[(f32, f32)] = &[
    (41., 238.),
    (65., 165.),
    (11., 123.),
    (-65., 98.),
    (-70., 46.),
    (4., -9.),
    (24., -84.),
];
const SOUTH: &[(f32, f32)] = &[(-272., 112.), (-186., 78.), (-112., 60.), (-70., 46.)];
pub const VILLAGE_PIN: Vec2 = Vec2::new(632., 175.);
pub const ISLAND_CENTER: Vec2 = Vec2::new(658., 175.);
pub const BRIDGE_ROUTE: usize = 4;
pub const BRIDGE_START: f32 = 273.;
pub const BRIDGE_END: f32 = 532.;
const BRIDGE: &[(f32,f32)] = &[(236.,152.),(257.,158.),(280.,175.),(340.,175.),(450.,175.),(515.,175.),(560.,175.)];
const VILLAGE_NORTH: &[(f32,f32)] = &[(560.,175.),(594.,175.),(652.,175.),(706.,175.),(748.,175.),(752.,122.),(703.,81.),(634.,77.),(577.,117.)];
const VILLAGE_SOUTH: &[(f32,f32)] = &[(560.,175.),(564.,225.),(603.,263.),(666.,278.),(721.,254.),(748.,215.),(748.,175.)];
// Unpaved forest and coastal lanes. The shared end nodes are deliberate,
// so every route connects to the existing drivable network.
const NORTH_FOREST:&[(f32,f32)]=&[(577.,117.),(553.,85.),(571.,43.),(621.,25.),(682.,30.),(741.,48.),(784.,89.),(752.,122.)];
const SOUTH_SHORE:&[(f32,f32)]=&[(564.,225.),(515.,246.),(543.,296.),(596.,325.),(665.,337.),(727.,316.),(787.,269.),(786.,225.),(748.,215.)];
const EAST_WOODS:&[(f32,f32)]=&[(752.,122.),(794.,145.),(817.,182.),(795.,211.),(786.,225.)];
pub const DIRT_WIDTH:f32=3.15;
pub fn dirt_route(route:usize)->bool { (6..crate::winter::BRIDGE_ROUTE).contains(&route) && route!=crate::taiga::BRIDGE_ROUTE }
pub fn bridge_span(p: Vec2) -> bool {
    ((BRIDGE_START..=BRIDGE_END).contains(&p.x) && (p.y-175.).abs()<28.) || crate::taiga::bridge_span(p)
}
pub fn island_radius(p: Vec2) -> f32 {
    let q=(p-ISLAND_CENTER)/vec2(if p.x<ISLAND_CENTER.x{187.}else{215.},206.);
    q.length() + 0.027*(p.x*0.049+p.y*0.031).sin()+0.014*(p.y*0.09-p.x*0.04).cos()
}
fn island_hills(p: Vec2) -> f32 {
    7.8 + 1.1*((p.x-658.)*0.025).sin() + 1.25*((p.y-175.)*0.028).cos()
       + 1.5*smooth((110.-p.y)/62.) + 0.7*((p.x+p.y)*0.027).sin()
}
pub fn coast(z: f32) -> f32 {
    233. + 15. * (z * 0.009).sin() - 10. * (-z / 250.).clamp(0., 1.) + 3. * (z * 0.031).sin()
}
pub fn hills(p: Vec2) -> f32 {
    let (x, z) = (p.x, p.y);
    let ridge = smooth((202. - x) * 0.0026);
    9. + 3.8 * (0.013 * z).sin()
        + 1.9 * (0.024 * x + z * 0.017).sin()
        + ridge * (37. + 9. * (z * 0.013 + x * 0.009).cos() + 8. * (x * 0.016).sin())
}
pub fn road_y(p: Vec2) -> f32 {
    if p.x>=855. {return crate::taiga::grade(p);}
    if p.x>250. {
        let old=hills(p);
        let bridge=9.6+1.3*smooth((p.x-310.)/70.)-1.3*smooth((p.x-440.)/75.);
        let approach=old+(bridge-old)*smooth((p.x-250.)/35.);
        return approach+(island_hills(p)-approach)*smooth((p.x-510.)/50.);
    }
    let a = smooth((p.distance(PLAZA) - 52.) / 55.);
    6.0 + (hills(p) - 6.) * a
}
fn sample(points: &[(f32, f32)], looped: bool) -> Vec<Vec3> { sample_route(points,looped,0) }
fn sample_route(points: &[(f32, f32)], looped: bool, route:usize) -> Vec<Vec3> {
    let height=|p|if route>=crate::winter::BRIDGE_ROUTE{crate::winter::route_height(route,p)}else if route>=crate::taiga::BRIDGE_ROUTE{crate::taiga::profile_route(route,p,road_y(p))}else{road_y(p)};
    let n = points.len() as i32;
    let at = |i: i32| {
        let (x, z) = points[if looped {
            i.rem_euclid(n)
        } else {
            i.clamp(0, n - 1)
        } as usize];
        vec2(x, z)
    };
    let mut v = vec![];
    let end = if looped { n } else { n - 1 };
    for i in 0..end {
        let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        let steps = (b.distance(c) / 3.0).ceil() as i32;
        for j in 0..steps {
            let t = j as f32 / steps as f32;
            let p = b + 0.5
                * t
                * ((c - a) + t * ((2. * a - 5. * b + 4. * c - d) + t * (3. * (b - c) - a + d)));
            v.push(lift(p, height(p)));
        }
    }
    let p = at(end);
    v.push(lift(p, height(p)));
    v
}
#[derive(Clone, Copy)]
pub struct Nearest {
    pub dist: f32,
    pub pos: Vec2,
    pub dir: Vec2,
    pub height: f32,
    pub route: usize,
}
#[derive(Clone, Copy)]
struct Segment {
    a: Vec3,
    b: Vec3,
    dir: Vec2,
    len: f32,
    route: usize,
    station: f32,
}
#[derive(Clone, Copy)]
pub struct Obstacle {
    pub center: Vec2,
    pub radius: f32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Material {
    Rail,
    Masonry,
    Wood,
    Post,
    Rock,
}

#[derive(Clone, Copy)]
pub(crate) struct Barrier {
    pub a: Vec2,
    pub b: Vec2,
    pub radius: f32,
    pub kind: Material,
    pub upper:bool,
}
const SIZE_X: usize = 241;
const SIZE_Z: usize = 231;
fn cell(x:f32, size:usize)->usize { ((x/24.).floor() as i32+if size==SIZE_X{62}else{162}).clamp(0,size as i32-1) as usize }
fn idx(p: Vec2) -> usize {
    cell(p.x,SIZE_X) + cell(p.y,SIZE_Z) * SIZE_X
}
// Ground vertices, off-road suspension and prop footings share the same triangles.
pub(crate) const GRID_Z: usize = 384;
pub(crate) const GRID_X: usize = 808;
pub(crate) const STEP: f32 = 3.;
pub(crate) const HALF: f32 = 432.;
pub(crate) fn grid_point(i: usize) -> Vec2 {
    vec2((i % GRID_X) as f32, (i / GRID_X) as f32) * STEP - Vec2::splat(HALF)
}
// A finer physical heightfield for the open quarry. Its rectangle aligns
// to the old 3m mesh, with a blended boundary to preserve shared edges.
pub(crate) const QUARRY_FINE_ORIGIN:Vec2=Vec2::new(1254.,36.);
pub(crate) const QUARRY_FINE_MAX:Vec2=Vec2::new(1644.,384.);
const QUARRY_FINE_STEP:f32=1.;
const QUARRY_FINE_X:usize=391;
const QUARRY_FINE_Z:usize=349;
pub(crate) fn quarry_fine(p:Vec2)->bool{
 p.x>=QUARRY_FINE_ORIGIN.x&&p.x<=QUARRY_FINE_MAX.x&&p.y>=QUARRY_FINE_ORIGIN.y&&p.y<=QUARRY_FINE_MAX.y
}
pub struct World {
    pub(crate) bed: Vec<f32>,
    quarry_bed: Vec<f32>,
    pub(crate) winter_bed: Vec<f32>,
    pub(crate) winter_detail:crate::winter::RoadDetail,
    pub winter_tree_count:usize,
    clearings: Vec<Vec<Obstacle>>,
    pub wet: bool,
    pub city_wet:f32,
    pub(crate) traffic:crate::meridian::traffic::Traffic,
    pub metro:Vec<Vec<Vec3>>,
    pub garage_open:f32,
    pub taiga_tree_count:usize,
    pub quarry_machine:Option<Vec2>,
    #[cfg(feature="npc-test")]
    pub(crate) pedestrian_homes: Vec<Vec2>,
    flat_test: bool,
    flat_test_surface: Surface,
    pub lamps: Vec<Vec3>,
    pub paths: Vec<Vec<Vec3>>,
    segments: Vec<Segment>,
    buckets: Vec<Vec<usize>>,
    solids: Vec<Vec<Obstacle>>,
    barriers: Vec<Vec<Barrier>>,
}
impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}
impl World {
    pub fn new() -> Self {Self::new_internal(true)}
    fn new_internal(detail:bool) -> Self {
        let paths = vec![
            sample(MAIN, true),
            sample(PASS, false),
            sample(RIDGE, false),
            sample(SOUTH, false),
            sample(BRIDGE, false),
            sample(VILLAGE_NORTH,true),
            sample(VILLAGE_SOUTH,false),
            sample(NORTH_FOREST,false),
            sample(SOUTH_SHORE,false),
            sample(EAST_WOODS,false),
            sample_route(crate::taiga::BRIDGE,false,10),
            sample_route(crate::taiga::OUTER,true,11),
            sample_route(crate::taiga::WEST,false,12),
            sample_route(crate::taiga::RAMP,false,13),
            sample_route(crate::taiga::FLOOR,true,14),
            sample_route(crate::taiga::EAST,false,15),
            sample_route(crate::taiga::COAST,false,16),
            sample_route(crate::taiga::NORTH,false,17),
            sample_route(crate::taiga::SOUTH,false,18),
            sample_route(crate::winter::BRIDGE,false,19),
            sample_route(crate::winter::OUTER,true,20),
            sample_route(crate::winter::RIDGE,false,21),
            sample_route(crate::winter::LAKE_ACCESS,false,22),
            sample_route(crate::winter::FOREST,false,23),
            sample_route(crate::winter::SLALOM,false,24),
            sample_route(crate::winter::EAST,false,25),
        ];
        let mut segments = vec![];
        let mut buckets = vec![vec![]; SIZE_X * SIZE_Z];
        let metro=crate::meridian::roads();
        for (route, path) in paths.iter().chain(&metro).enumerate() {
            let mut station=0.;
            for s in path.windows(2) {
                let d = (s[1] - s[0]).xz();
                let p = (s[1] + s[0]).xz() * 0.5;
                for x in cell(p.x - 27.,SIZE_X)..=cell(p.x + 27.,SIZE_X) {
                    for z in cell(p.y - 27.,SIZE_Z)..=cell(p.y + 27.,SIZE_Z) {
                        buckets[x + SIZE_X * z].push(segments.len());
                    }
                }
                segments.push(Segment {
                    a: s[0],
                    b: s[1],
                    len: d.length(),
                    dir: d.normalize(),
                    route,station,
                });
                station+=d.length();
            }
        }
        let mut world = Self {
            bed: Vec::new(),
            quarry_bed: Vec::new(),
            winter_bed:Vec::new(),winter_detail:Default::default(),winter_tree_count:0,
            clearings:vec![vec![];SIZE_X*SIZE_Z],
            wet: false,city_wet:0.,metro,traffic:Default::default(),
            garage_open:0.,
            taiga_tree_count:0,
            quarry_machine:None,
            #[cfg(feature="npc-test")]
            pedestrian_homes:vec![],
            flat_test: false,
            flat_test_surface: Surface::default(),
            lamps: Vec::new(),
            paths,
            segments,
            buckets,
            solids: vec![vec![]; SIZE_X * SIZE_Z],
            barriers: vec![vec![]; SIZE_X * SIZE_Z],
        };
        world.bed = (0..GRID_X * GRID_Z)
            .map(|i| {
                let p = grid_point(i);
                let d = world.road_distance(p);
                // Embed the road without pushing the rest of the landscape down.
                crate::garage::grade(p,world.landform(p, d) - 0.105 * (1. - smooth((d - 8.) / 5.)) - 0.115*world.gravel_at(p))
            })
            .collect();
        world.quarry_bed=(0..QUARRY_FINE_X*QUARRY_FINE_Z).map(|i|{
            let p=QUARRY_FINE_ORIGIN+vec2((i%QUARRY_FINE_X)as f32,(i/QUARRY_FINE_X)as f32)*QUARRY_FINE_STEP;
            let d=world.road_distance(p);
            let ground=world.base_ground(p);
            let exact=world.landform(p,d)-0.105*(1.-smooth((d-8.)/5.))-0.115*world.gravel_at(p);
            let margin=(p-QUARRY_FINE_ORIGIN).min(QUARRY_FINE_MAX-p).min_element();
            ground+(exact-ground)*smooth(margin/15.)
        }).collect();
        world.winter_bed=(0..crate::winter::NX*crate::winter::NZ).map(|i|{
            let p=crate::winter::grid(i);
            crate::winter::ground_height(&world,p,world.road_distance(p))
        }).collect();
        if detail{world.winter_detail=crate::winter::RoadDetail::build(&world);crate::meridian::populate(&mut world);}
        world
    }
    /// Controlled straight, level tarmac for headless vehicle calibration.
    /// The normal map is never replaced or touched by this fixture.
    #[doc(hidden)]
    pub fn flat_test_track(wet: bool) -> Self {
        Self::flat_test_surface(wet, Surface::legacy(0.))
    }
    /// Homogeneous surface calibration: isolate grip from terrain slope.
    /// Only explicit headless fixtures use this, not the real game map.
    #[doc(hidden)]
    pub fn flat_test_surface(wet: bool, surface: Surface) -> Self {
        let mut w = Self::new_internal(false);
        w.wet = wet;
        w.flat_test = true;
        w.flat_test_surface = surface;
        w
    }
    pub fn nearest(&self, p: Vec2) -> Nearest {
        let mut hit = Nearest {
            dist: f32::MAX,
            pos: p,
            dir: Vec2::NEG_Y,
            height: 0.,
            route: 0,
        };
        let mut visit = |s: &Segment| {
            let t = ((p - s.a.xz()).dot(s.dir) / s.len).clamp(0., 1.);
            let pt = s.a.lerp(s.b, t);
            let dd = p.distance_squared(pt.xz());
            if dd < hit.dist {
                hit = Nearest {
                    dist: dd,
                    pos: pt.xz(),
                    dir: s.dir,
                    height: pt.y,
                    route: s.route,
                };
            }
        };
        let local = &self.buckets[idx(p)];
        if local.is_empty() {
            for s in &self.segments {
                visit(s)
            }
        } else {
            for &i in local {
                visit(&self.segments[i])
            }
        }
        hit.dist = hit.dist.sqrt();
        hit
    }
    fn winter_bridge_nearest(&self,p:Vec2)->Option<Nearest>{
        let mut best:Option<Nearest>=None;
        for &i in &self.buckets[idx(p)]{
            let s=&self.segments[i];if s.route!=crate::winter::BRIDGE_ROUTE{continue;}
            let t=(p-s.a.xz()).dot(s.dir).clamp(0.,s.len);
            let a=s.a.lerp(s.b,t/s.len);let d=p.distance(a.xz());
            if best.as_ref().is_none_or(|b|d<b.dist){best=Some(Nearest{dist:d,pos:a.xz(),dir:s.dir,height:a.y,route:s.route});}
        }
        best
    }
    pub fn road_distance(&self, p: Vec2) -> f32 {
        if self.flat_test { return 0.; }
        let mut d = (p.distance(PLAZA) - PLAZA_R + WIDTH).max(0.);
        let local = &self.buckets[idx(p)];
        let mut d2 = 9999.;
        for &i in local {
            let s = &self.segments[i];
            let r = p - s.a.xz();
            let ds = (r - s.dir * r.dot(s.dir).clamp(0., s.len)).length_squared();
            if ds < d2 {
                d2 = ds;
            }
        }
        d = d.min(d2.sqrt());
        d
    }
    // Deterministic, tyre-scale road displacement in metres. Independent
    // of frame time. Both axles encounter the same ripples at the same place.
    pub fn micro_surface(&self, p: Vec2, d: f32) -> f32 {
        if self.flat_test { return 0.; }
        if crate::garage::paved_at(p,d){return 0.0009*(p.x*2.7).sin()*(p.y*3.1).cos();}
        let rough = self.roughness_at(p,d);
        let edge = smooth((d - WIDTH + 0.48) / 0.29) * (1. - smooth((d - WIDTH - 0.26) / 0.44));
        let broad = (p.x * 0.73 + p.y * 0.92).sin() * (p.x * 0.86 - p.y * 0.55).cos();
        let fine = (p.x * 3.1 + p.y * 1.68).sin() * (p.y * 2.37 - p.x * 1.21).cos();
        let rib = (p.x * 4.1 - p.y * 4.8).cos();
        let rut=0.;
        (0.0038 + rough * 0.024) * broad + (0.0016 + rough * 0.013) * fine + edge * 0.0045 * rib+rut
    }
    pub(crate) fn soil_location(&self,p:Vec2)->(f32,f32,f32,f32,usize) {
        let mut road:f32=10000.;let mut dirt:f32=10000.;
        let(mut lateral,mut along,mut route)=(0.,0.,6);
        for &i in &self.buckets[idx(p)] {
            let s=&self.segments[i];let r=p-s.a.xz();
            let t=r.dot(s.dir).clamp(0.,s.len);
            let delta=r-s.dir*t;let ds=delta.length_squared();
            if dirt_route(s.route) {
                if ds<dirt {dirt=ds;lateral=delta.dot(right(s.dir));along=s.station+t;route=s.route;}
            }else{road=road.min(ds);}
        }
        (road.sqrt(),dirt.sqrt(),lateral,along,route)
    }
    fn surface_distances(&self,p:Vec2)->(f32,f32) {
        let (road,dirt,_,_,_)=self.soil_location(p);(road,dirt)
    }
    pub fn gravel_at(&self,p:Vec2)->f32 {
        if self.flat_test||p.x<500. {return 0.;}
        let (road,dirt)=self.surface_distances(p);
        smooth((road-dirt)/5.)*(1.-smooth((dirt-DIRT_WIDTH)/1.8))
    }
    pub fn road_relief(&self,p:Vec2)->Relief {
        if self.flat_test||p.x<500. {return Relief::default();}
        let (road,dirt,lateral,along,route)=self.soil_location(p);
        let blend=smooth((road-dirt)/5.)*(1.-smooth((dirt-DIRT_WIDTH)/1.8));
        terrain::relief(p,lateral,along,route,blend)
    }
    pub fn surface_at(&self,p:Vec2,d:f32)->Surface {
        let offroad=smooth((d-WIDTH)/1.7);
        if self.flat_test{return self.flat_test_surface;}
        if crate::meridian::in_world(p){
            let mut surface=Surface::legacy(0.);
            surface.water=0.028*self.wetness(p);
            return surface;
        }
        if p.x>2450. && crate::winter::climate(p)>0. {return crate::winter::surface(self,p,d);}
        if p.x>1750.&&d<15. {let q=self.nearest(p);if q.route==crate::winter::BRIDGE_ROUTE&&d<crate::winter::half_width(q.route,p.x){return Surface::legacy(0.);}}
        if crate::garage::paved_at(p,d){return Surface::legacy(0.);}
        if p.x<500. {
            // Off the old asphalt the same grass/soft soil model applies.
            // The calibrated road surface remains bit-for-bit unchanged.
            if offroad==0.{return Surface::legacy(0.);}
            let moisture=0.5+0.5*(p.x*0.064+p.y*0.047).sin()*(p.y*0.071-p.x*0.035).cos();
            return Surface::soil(0.,offroad,Relief{moisture,..Default::default()},self.wet);
        }
        let (road,dirt,lateral,along,route)=self.soil_location(p);
        let junction=smooth((road-dirt)/5.);
        let dirt_blend=junction*(1.-smooth((dirt-DIRT_WIDTH)/1.8));
        let grass=offroad.max(junction*smooth((dirt-DIRT_WIDTH)/1.7));
        let relief=terrain::relief(p,lateral,along,route,dirt_blend);
        if p.x>1080. {
            let exposed=crate::taiga::lower_surface(p)*(1.-dirt_blend)*smooth((road-WIDTH)/2.);
            let soil=(dirt_blend+exposed).clamp(0.,1.);
            let g=crate::taiga::geology(p);
            // Compacted mineral dust differs from the loose talus at the cut.
            // Road contact remains calibrated; only exposed quarry ground gets
            // the geology-derived variation.
            let loose=(0.64+0.20*g.scree+0.12*(g.mineral-0.5)).clamp(0.55,0.93);
            let blend=Relief{loose:(relief.loose*dirt_blend+exposed*loose)/soil.max(0.001),
                moisture:(relief.moisture*dirt_blend+exposed*g.moisture)/soil.max(0.001),
                pool:relief.pool.max(exposed*(0.11+0.27*g.moisture)),..relief};
            return Surface::soil(soil,grass,blend,self.wet);
        }
        Surface::soil(dirt_blend,grass,relief,self.wet)
    }
    #[doc(hidden)]
    pub fn dirt_mesh_height(&self,p:Vec2)->f32{
        let (road,dirt,_,_,_)=self.soil_location(p);
        if dirt>8.1 || crate::garage::paved_at(p,road.min(dirt)){return self.ground(p);}
        let ground=self.ground(p);
        let shown=self.terrain(p);
        let cover=smooth((road-WIDTH-0.75)/1.6);
        ground+(shown-ground)*cover
    }
    pub fn roughness_at(&self,p:Vec2,d:f32)->f32 {
        self.surface_at(p,d).roughness
    }
    pub(crate) fn plant_clearance(&self,p:Vec2,d:f32)->f32 {
        if p.x<500. {return d;}
        let (road,dirt)=self.surface_distances(p);
        road.min(dirt+WIDTH-DIRT_WIDTH)
    }
    pub(crate) fn clear_grass(&mut self,p:Vec2,r:f32) {
        for x in cell(p.x-r,SIZE_X)..=cell(p.x+r,SIZE_X) {
            for z in cell(p.y-r,SIZE_Z)..=cell(p.y+r,SIZE_Z) {
                self.clearings[x+z*SIZE_X].push(Obstacle{center:p,radius:r});
            }
        }
    }
    pub(crate) fn is_cleared(&self,p:Vec2)->bool {
        p.x>500. && self.clearings[idx(p)].iter().any(|o|p.distance_squared(o.center)<o.radius*o.radius)
    }
    pub fn wetness(&self,p:Vec2)->f32{
        if !self.flat_test&&crate::meridian::in_world(p){
            if crate::meridian::tunnel(p){return 0.;}
            let legacy=self.wet as i32 as f32;
            return legacy+(self.city_wet-legacy)*smooth((-p.y-330.)/310.);
        }
        self.wet as i32 as f32
    }
    pub fn wheel_height(&self,p:Vec2,d:f32,ride:f32)->f32{
        if !self.flat_test{if let Some(h)=crate::meridian::upper(p,ride){return h;}}
        self.terrain_at(p,d)
    }
    pub fn terrain(&self, p: Vec2) -> f32 {
        self.terrain_at(p, self.road_distance(p))
    }
    pub fn terrain_at(&self, p: Vec2, d: f32) -> f32 {
        if self.flat_test {return 6.;}
        if let Some(h)=crate::meridian::ground(p){return h;}
        if p.x>1750.&&p.x<2950.&&d<17. {
            let q=self.nearest(p);
            if q.route==crate::winter::BRIDGE_ROUTE{
                let width=crate::winter::half_width(q.route,p.x);
                if d<width+0.55{return q.height;}
                let g=self.ground(p);return q.height+(g-q.height)*smooth((d-width-0.55)/3.);
            }
        }
        if p.x>2820.{return self.ground(p);}
        if crate::garage::paved_at(p,d){return crate::garage::apron_height(p);}
        // Dirt has narrower, naturally sloping shoulders. Only apply this
        // where a dirt route actually dominates; paved junctions stay level.
        if p.x>=500. && d<10. {
            let (road,dirt,lateral,along,route)=self.soil_location(p);
            let dominant=smooth((road-dirt)/5.);
            if dominant>0.0001 {
                let blend=dominant*(1.-smooth((dirt-DIRT_WIDTH)/1.8));
                let relief=terrain::relief(p,lateral,along,route,blend);
                let verge=dominant*smooth((dirt-DIRT_WIDTH-0.25)/1.42);
                let normal=smooth((d-6.8)/1.3);
                let edge=normal.max(verge);
                let h=if p.x>817.&&self.nearest(p).route>=10{self.nearest(p).height}else{road_y(p)};
                let h=h+relief.height;
                return h+(self.ground(p)-h)*edge;
            }
        }
        let y=||if p.x>817.&&self.nearest(p).route>=10{self.nearest(p).height}else{road_y(p)};
        if d<=6.8 {return y();}
        let ground=self.ground(p);
        if d>=8.1{return ground;}
        let road=y();
        road+(ground-road)*smooth((d-6.8)/1.3)
    }
    pub fn ground(&self, p: Vec2) -> f32 {
        if self.flat_test{return 6.;}
        if p.y< -432.{return if crate::meridian::island(p){crate::meridian::ground(p).unwrap_or(-6.)}else{-6.};}
        if p.x>1989. {
            if crate::winter::contains(p)&&!self.winter_bed.is_empty(){
                if let Some(h)=self.winter_detail.sample(p){return h;}
                let q=(p-crate::winter::ORIGIN)/crate::winter::STEP;
                let nx=crate::winter::NX;let nz=crate::winter::NZ;
                let i=(q.x as usize).min(nx-2);let j=(q.y as usize).min(nz-2);
                let k=i+j*nx;let x=q.x-i as f32;let z=q.y-j as f32;
                let a=self.winter_bed[k];let b=self.winter_bed[k+nx];let c=self.winter_bed[k+nx+1];let d=self.winter_bed[k+1];
                return a*(1.-x.max(z))+c*x.min(z)+b*(z-x).max(0.)+d*(x-z).max(0.);
            }
            return -6.;
        }
        if quarry_fine(p)&&!self.quarry_bed.is_empty(){
            let q=(p-QUARRY_FINE_ORIGIN)/QUARRY_FINE_STEP;
            let i=(q.x as usize).min(QUARRY_FINE_X-2);let j=(q.y as usize).min(QUARRY_FINE_Z-2);
            let k=i+j*QUARRY_FINE_X;
            let x=q.x-i as f32;let z=q.y-j as f32;
            let a=self.quarry_bed[k];let b=self.quarry_bed[k+QUARRY_FINE_X];let c=self.quarry_bed[k+QUARRY_FINE_X+1];let d=self.quarry_bed[k+1];
            return a*(1.-x.max(z))+c*x.min(z)+b*(z-x).max(0.)+d*(x-z).max(0.);
        }
        self.base_ground(p)
    }
    fn base_ground(&self,p:Vec2)->f32{
        let q = ((p + Vec2::splat(HALF)) / STEP).clamp(Vec2::ZERO, vec2((GRID_X-1) as f32,(GRID_Z-1) as f32));
        let i = (q.x as usize).min(GRID_X - 2);
        let j = (q.y as usize).min(GRID_Z - 2);
        let k = i + j * GRID_X;
        let x = q.x - i as f32;
        let z = q.y - j as f32;
        let a = self.bed[k];
        let b = self.bed[k + GRID_X];
        let c = self.bed[k + GRID_X + 1];
        let d = self.bed[k + 1];
        a * (1. - x.max(z)) + c * x.min(z) + b * (z - x).max(0.) + d * (x - z).max(0.)
    }
    fn landform(&self, p: Vec2, d: f32) -> f32 {
        if p.y<= -318.&&(p.x-100.).abs()<16.{
            let h=crate::meridian::deck(p.y).min(road_y(p))-0.18;
            return h-(h+6.)*smooth((-p.y-324.)/48.);
        }
        if p.x>1750.&&d<24. {
            if let Some(q)=self.winter_bridge_nearest(p){
                let width=crate::winter::half_width(q.route,q.pos.x);
                if q.dist<width+8.{
                    // Cut the original hillside to the new abutment's full
                    // width, including the join where an old dirt road could
                    // otherwise become the nearest route and pierce asphalt.
                    let h=crate::taiga::natural(p);
                    let bed=(q.height-0.46).min(h);
                    let edge=smooth((q.dist-width-2.5)/5.5);
                    return bed+(h-bed)*edge;
                }
            }
        }
        if p.x>855. {
            if p.distance(crate::taiga::PIN)<22. && d<11. {return 12.;}
            if crate::taiga::bridge_span(p) {
                let coast_landing=smooth((p.x-1030.)/25.);
                return -6.+(crate::taiga::natural(p)+6.)*coast_landing;
            }
            let h=crate::taiga::natural(p);
            if d<17. {
                let q=self.nearest(p);
                if q.route>=10 {
                    let shoulder=if q.route==crate::taiga::BRIDGE_ROUTE{smooth((d-9.0)/8.0)}else{smooth((d-4.9)/12.1)};
                    // A single nearest-route height could jump between two
                    // graded roads on adjacent quarry benches. Average only
                    // the shoulder cuts, leaving the drivable center intact.
                    if q.route!=crate::taiga::BRIDGE_ROUTE && d>5.0{
                        let mut distance=[f32::MAX;19];let mut height=[0.;19];
                        for &i in &self.buckets[idx(p)] {
                            let s=&self.segments[i];if s.route<11||s.route>=19{continue;}
                            let t=(p-s.a.xz()).dot(s.dir).clamp(0.,s.len);
                            let d2=p.distance_squared(s.a.xz()+s.dir*t);
                            if d2<distance[s.route]{distance[s.route]=d2;height[s.route]=s.a.y+(s.b.y-s.a.y)*t/s.len;}
                        }
                        let(mut sum,mut weight)=(0.,0.);
                        for r in 11..19{let d=distance[r].sqrt();if d<18.{
                            let f=(1.-smooth((d-5.0)/13.))/(d*d+2.);
                            sum+=height[r]*f;weight+=f;
                        }}
                        if weight>1e-6{
                            let y=q.height+(sum/weight-q.height)*smooth((d-5.)/3.5);
                            return y+(h-y)*shoulder;
                        }
                    }
                    return q.height+(h-q.height)*shoulder;
                }
            }
            return h;
        }
        if p.x>817.&&d<11.0 {
            let q=self.nearest(p);if q.route==crate::taiga::BRIDGE_ROUTE{return q.height;}
        }
        if bridge_span(p) && p.x < 505. {
            // The heightfield stays BELOW the water under the engineered deck.
            // Tire contact is separately supplied by terrain_at on the deck.
            let shore=smooth((p.x-273.)/15.);
            return -6.+(road_y(p)+6.)*(1.-shore)*smooth((15.-d)/7.);
        }
        if p.x>390. {
            let r=island_radius(p);
            let land=island_hills(p)+smooth((d-9.)/22.)*(1.1+0.9*(p.x*0.073+p.y*0.055).sin());
            let sea=smooth((r-0.80)/0.25);
            if d<8. && !bridge_span(p) { return road_y(p); }
            return land*(1.-sea)-6.*sea;
        }
        if d < 8. {
            return road_y(p);
        }
        let (x, z) = (p.x, p.y);
        // The skerry is part of the same height field, including its underwater apron.
        let local = p - vec2(307., -35.);
        if local.length_squared() < 45. * 45. {
            let radius = (local / vec2(22., 25.)).length();
            let rocks = (x * 0.5 + z * 0.39).sin() + (z * 0.72).cos() + 0.52 * (x * 1.33).cos();
            return 6.4 - 12.4 * smooth((radius - 0.24 + rocks * 0.064) / 1.16);
        }
        let rugged = (x * 0.065 + z * 0.052).sin() * 2.2
            + (z * 0.095 - x * 0.021).cos() * 1.6
            + 0.75 * (x * 0.13 - z * 0.17).cos();
        let crags = (0.108 * x + 0.051 * z + 1.4 * (z * 0.075).sin())
            .cos()
            .abs()
            + 0.53 * (z * 0.218 - x * 0.156).sin().abs()
            + 0.18 * (x * 0.45 + z * 0.52).sin();
        let upland = smooth((160. - x) / 245.);
        let land = road_y(p)
            + smooth((d - 10.) / 13.)
                * (rugged
                    + 2.
                    + upland * (12. - 7. * crags)
                    + smooth((d - 12.) / 11.) * upland * 6.);
        let sea =
            smooth((x - coast(z) + 10. + rugged * 0.71) / 24.).max(smooth((z.abs() - 339.) / 45.));
        land + (-6. - land) * sea * smooth((d - 8.6) / 12.)
    }
    pub fn obstacle(&mut self, p: Vec2, r: f32) {
        self.post(p, r, Material::Post);
    }
    pub(crate) fn post(&mut self, p: Vec2, r: f32, kind: Material) {
        self.reserve(p, r);
        self.barrier(p, p, r, kind);
    }
    // Camera and planting clearance can use the old cheap circular proxies.
    pub(crate) fn reserve(&mut self, p: Vec2, r: f32) {
        let pad = r + 4.;
        for x in cell(p.x - pad,SIZE_X)..=cell(p.x + pad,SIZE_X) {
            for z in cell(p.y - pad,SIZE_Z)..=cell(p.y + pad,SIZE_Z) {
                self.solids[x + SIZE_X * z].push(Obstacle {
                    center: p,
                    radius: r,
                });
            }
        }
    }
    // The lookup is at the centre of mass. Pad for full chassis reach.
    pub fn barrier(&mut self, a: Vec2, b: Vec2, radius: f32, kind: Material) {
        self.barrier_at(a,b,radius,kind,false)
    }
    pub(crate) fn upper_barrier(&mut self,a:Vec2,b:Vec2,radius:f32,kind:Material){
        self.barrier_at(a,b,radius,kind,true)
    }
    fn barrier_at(&mut self,a:Vec2,b:Vec2,radius:f32,kind:Material,upper:bool){
        let lo = a.min(b) - (radius + 3.);
        let hi = a.max(b) + (radius + 3.);
        for x in cell(lo.x,SIZE_X)..=cell(hi.x,SIZE_X) {
            for z in cell(lo.y,SIZE_Z)..=cell(hi.y,SIZE_Z) {
                self.barriers[x + SIZE_X * z].push(Barrier { a, b, radius, kind, upper });
            }
        }
    }
    pub(crate) fn walls(&mut self, p: Vec2, u: Vec2, v: Vec2) {
        for s in [-1., 1.] {
            self.barrier(p + u * s - v, p + u * s + v, 0.04, Material::Masonry);
            self.barrier(p + v * s - u, p + v * s + u, 0.04, Material::Masonry);
        }
    }
    pub(crate) fn barriers(&self, p: Vec2) -> &[Barrier] {
        &self.barriers[idx(p)]
    }
    pub fn nearby(&self, p: Vec2) -> &[Obstacle] {
        &self.solids[idx(p)]
    }
    pub fn winter_detail_cells(&self)->usize{self.winter_detail.len()}
    pub fn drive_bounds(&self,p:Vec2)->bool {
        if crate::meridian::in_world(p){return true;}
        p.x>=-381. && p.x<=4050. && if p.x>1750.{(-350.0..=1530.).contains(&p.y)}else if p.x>855.{(-350.0..=630.).contains(&p.y)}else if p.x>500.{(-381.0..=420.0).contains(&p.y)}else{p.y.abs()<=381.}
    }
    pub fn start(&self) -> (Vec2, f32) {
        let hit = self.nearest(START);
        (hit.pos + right(hit.dir) * 2.65, heading(hit.dir) - 0.081)
    }
}
