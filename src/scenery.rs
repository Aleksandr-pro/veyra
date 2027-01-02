use crate::{mesh::*, road::*};
use glam::{vec2, vec3, Vec2, Vec3, Vec3Swizzles};
use std::f32::consts::TAU;
const Y: Vec3 = Vec3::Y;
const X: Vec3 = Vec3::X;
const Z: Vec3 = Vec3::Z;
pub struct Tile {
    pub center: Vec3,
    pub radius: f32,
    pub begin: i32,
    pub count: i32,
    pub range: f32,
    pub lod:u8, // 0 ordinary; 1/2 road high/low; 3/4 quarry high/low
    pub lod_center:Vec2,
}
pub struct MapMesh {
    pub(crate) meadow: Vec<flora::Patch>,
    pub blocks: Vec<Mesh>,
    pub tiles: Vec<Tile>,
    pub count: usize,
}
struct Builder {
    cells: Vec<Mesh>,
    far: Vec<Mesh>,
    trim: Vec<Mesh>,
    earth_high:Vec<Mesh>,
    earth_low:Vec<Mesh>,
    quarry_high:Vec<Mesh>,
    quarry_low:Vec<Mesh>,
}
const CELLS_X:usize=39;
const CELLS_Z:usize=19;
const CELLS:usize=CELLS_X*CELLS_Z;
fn cell_index(p:Vec3)->usize {
    let at=|v:f32,max:i32|((v/64.).floor() as i32+7).clamp(0,max)as usize;
    at(p.x,CELLS_X as i32-1)+CELLS_X*at(p.z,CELLS_Z as i32-1)
}
impl Builder {
    fn here(&mut self, p: Vec3, fine: bool) -> &mut Mesh {
        &mut self.cells[cell_index(p)+CELLS*fine as usize]
    }
    fn pack(self, meadow: Vec<flora::Patch>) -> MapMesh {
        let mut tiles = Vec::new();
        let mut count = 0;
        let mut blocks = Vec::new();
        let lod_base=2*CELLS+72+self.trim.len();
        for (i, b) in self
            .cells
            .into_iter()
            .chain(self.far)
            .chain(self.trim)
            .chain(self.earth_high)
            .chain(self.earth_low)
            .chain(self.quarry_high)
            .chain(self.quarry_low)
            .enumerate()
        {
            if b.0.is_empty() {
                continue;
            }
            let mut lo = Vec3::splat(f32::MAX);
            let mut hi = Vec3::splat(f32::MIN);
            for v in &b.0 {
                lo = lo.min(v.p.into());
                hi = hi.max(v.p.into());
            }
            let lod=if i<lod_base{0}else{((i-lod_base)/CELLS+1)as u8};
            let key=i.saturating_sub(lod_base)%CELLS;
            let lod_center=vec2(((key%CELLS_X)as f32-6.5)*64.,((key/CELLS_X)as f32-6.5)*64.);
            tiles.push(Tile {
                center: (lo + hi) * 0.5,
                radius: lo.distance(hi) * 0.5,
                begin: count as i32,
                count: b.0.len() as i32,
                lod,lod_center,
                range: if lod>0||i < CELLS {
                    520.
                } else if i < 2*CELLS {
                    152.
                } else if i < 2*CELLS+72 {
                    2700.
                } else {
                    84.
                },
            });
            count += b.0.len();
            blocks.push(b);
        }
        MapMesh {
            meadow,
            blocks,
            tiles,
            count,
        }
    }
}

#[path = "flora.rs"]
pub(crate) mod flora;
#[path = "village.rs"]
mod village;
#[path="russian.rs"]
mod russian;
#[path="taiga_scene.rs"]
mod taiga_scene;
#[path="limestone_template.rs"]
mod limestone_template;
#[path="winter_scene.rs"]
mod winter_scene;
// One canonical skin for dirt paths and intersections. The old ribbon
// overlays could cross each other and the coarse terrain; a world-aligned
// cell now has exactly one set of faces in each selected LOD.
fn terrain_paint(p:Vec2)->u32{
    if p.x>1060. && crate::taiga::pit_radius(p)<1.10 {(90<<24)|0xc5b49b}
    else if p.x>1060. && crate::taiga::radius(p)<1.05 {(91<<24)|0x6d7950}
    else {GRASS|0x90904e}
}
fn dirt_vertex(w:&World,p:Vec2,h:f32,n:Vec3)->Vertex{
    let (road,dirt,lateral,station,route)=w.soil_location(p);
    let dominance=smooth((road-dirt)/5.);
    let blend=dominance*(1.-smooth((dirt-DIRT_WIDTH)/1.8));
    let relief=crate::terrain::relief(p,lateral,station,route,blend);
    let edge=(dirt/4.55).max((1.-dominance)*0.99).min(1.);
    let mut v=Vertex::new(lift(p,h),n,40<<24);
    // Absolute distance: opposing nearest segments cannot interpolate
    // from -1 to +1 and invent a false tire-track at an intersection.
    v.n[3]=(127.*edge).round()as i8;
    v.c=[(relief.loose*255.)as u8,(relief.pool*255.)as u8,(relief.moisture*255.)as u8,40];
    v
}
fn terrain_vertex(w:&World,p:Vec2,paint:u32)->Vertex{
    let n=vec3(w.ground(p-Vec2::X*0.5)-w.ground(p+Vec2::X*0.5),1.,
        w.ground(p-Vec2::Y*0.5)-w.ground(p+Vec2::Y*0.5)).normalize_or_zero();
    let mut v=Vertex::new(lift(p,w.ground(p)),n,paint);
    v.n[3]=(flora::moisture(p)*127.)as i8;v
}
// Moderately hard fracture planes on steep exposed bedrock. The 1m grid
// still shares exact collision vertices; only the normal changes. Flat lanes
// and the forest retain smooth terrain normals.
fn quarry_face(m:&mut Mesh,mut tri:[Vertex;3]){
    let a=Vec3::from(tri[0].p);let b=Vec3::from(tri[1].p);let c=Vec3::from(tri[2].p);
    let n=(b-a).cross(c-a).normalize_or_zero();
    let q=crate::taiga::quarry_weight(((a+b+c)/3.).xz());
    let strength=q*(1.-smooth((n.y-0.47)/0.40))*0.62;
    if strength>0.001{for v in &mut tri{
        let old=vec3(v.n[0]as f32,v.n[1]as f32,v.n[2]as f32).normalize_or_zero();
        let normal=old.lerp(n,strength).normalize_or_zero();
        v.n[0]=(normal.x*127.)as i8;v.n[1]=(normal.y*127.)as i8;v.n[2]=(normal.z*127.)as i8;
    }}
    m.0.extend(tri);
}
// A 3m macro cell sampled at the 0.5m shared edge lattice. Low-LOD
// interior triangles meet all six boundary vertices of a high neighbour.
// This also avoids visible T junctions when the camera changes LOD.
fn road_cell(b:&mut Builder,w:&World,origin:Vec2,d:f32){
    let key=cell_index(lift(origin+1.5,0.));
    let mut h=[[0f32;9];9];
    for z in 0..9{for x in 0..9{h[z][x]=w.dirt_mesh_height(origin+vec2(x as f32-1.,z as f32-1.)*0.5);}}
    let grid:[[Vertex;7];7]=std::array::from_fn(|z|std::array::from_fn(|x|{
        let p=origin+vec2(x as f32,z as f32)*0.5;
        let n=vec3(h[z+1][x]-h[z+1][x+2],1.,h[z][x+1]-h[z+2][x+1]).normalize_or_zero();
        dirt_vertex(w,p,h[z+1][x+1],n)
    }));
    let vertex=|x:usize,z:usize|grid[z][x];
    let build=|m:&mut Mesh,n:usize|{
        let step=6/n;
        for bz in 0..n{for bx in 0..n{
            let (x0,x1,z0,z1)=(bx*step,(bx+1)*step,bz*step,(bz+1)*step);
            let a=vertex(x0,z0);let bb=vertex(x0,z1);let c=vertex(x1,z1);let dd=vertex(x1,z0);
            if n==6 {
                m.0.extend([a,bb,c,a,c,dd]);continue;
            }
            // Shared outer edges are always finely sampled, internal edges
            // use the selected resolution of both adjoining subcells.
            let mut rim=Vec::with_capacity(25);
            let stride=|outer:bool,side:Vec2|{
                if !outer{return step;}
                if n>1{return 1;}
                // Only stitch a distant cell at an actual tile boundary.
                // Inside one LOD tile the neighbour uses the same low edge.
                let center=origin+1.5;
                if cell_index(lift(center+side*3.,0.))!=key{1}
                else if crate::road::quarry_fine(center)||crate::road::quarry_fine(center+side*3.){2}
                else{6}
            };
            let (sl,sb,sr,st)=(stride(bx==0,Vec2::NEG_X),stride(bz+1==n,Vec2::Y),stride(bx+1==n,Vec2::X),stride(bz==0,Vec2::NEG_Y));
            for z in (z0..z1).step_by(sl){rim.push(vertex(x0,z));}
            for x in (x0..x1).step_by(sb){rim.push(vertex(x,z1));}
            for z in ((z0+sr)..=z1).rev().step_by(sr){rim.push(vertex(x1,z));}
            for x in ((x0+st)..=x1).rev().step_by(st){rim.push(vertex(x,z0));}
            let p=origin+vec2((x0+x1)as f32,(z0+z1)as f32)*0.25;
            let n=vec3(w.dirt_mesh_height(p-Vec2::X*0.25)-w.dirt_mesh_height(p+Vec2::X*0.25),0.5,
                w.dirt_mesh_height(p-Vec2::Y*0.25)-w.dirt_mesh_height(p+Vec2::Y*0.25)).normalize_or_zero();
            let mid=dirt_vertex(w,p,w.dirt_mesh_height(p),n);
            for i in 0..rim.len(){m.0.extend([mid,rim[i],rim[(i+1)%rim.len()]]);}
        }}
    };
    let n=if d<5.9{6}else if d<8.5{3}else{2};
    build(&mut b.earth_high[key],n);
    build(&mut b.earth_low[key],1);
}
// Height of the actual near-road triangle at a sub-grid point. Small stones
// sit in the mesh instead of hovering over the analytically sampled surface.
fn near_road_height(w:&World,p:Vec2)->f32{
    let origin=(p*2.).floor()*0.5;let f=(p-origin)*2.;
    let a=w.dirt_mesh_height(origin);
    let b=w.dirt_mesh_height(origin+Vec2::Y*0.5);
    let c=w.dirt_mesh_height(origin+Vec2::splat(0.5));
    let d=w.dirt_mesh_height(origin+Vec2::X*0.5);
    a*(1.-f.x.max(f.y))+c*f.x.min(f.y)+b*(f.y-f.x).max(0.)+d*(f.x-f.y).max(0.)
}
fn loose_stone(m:&mut Mesh,p:Vec3,r:f32,rng:&mut Rng){
    let angle=rng.range(0.,TAU);let stretch=rng.range(0.62,1.38);let h=r*rng.range(0.30,0.68);
    let palette=[0x918c81,0xb1aa98,0x7b7569,0xa2947e,0x7f8180,0xc2b69f];
    let paint=(94<<24)|palette[(rng.next_f()*6.)as usize];
    let mut bottom=[p;5];let mut shoulder=[p;5];
    for j in 0..5{
        let a=angle+j as f32*TAU/5.+rng.range(-0.25,0.25);
        let q=forward(a)*r*rng.range(0.77,1.13);
        let off=vec2(q.x,q.y*stretch);
        bottom[j]=p+lift(off,-h*0.38);
        shoulder[j]=p+lift(off*rng.range(0.50,0.80),h*rng.range(0.30,0.70));
    }
    let crown=p+lift(forward(angle)*r*0.17,h);
    for j in 0..5 {let k=(j+1)%5;
        let c=tint(paint,rng.range(0.87,1.1));
        m.quad(bottom[j],bottom[k],shoulder[k],shoulder[j],c);
        m.tri(shoulder[j],shoulder[k],crown,c);
    }
}
fn dirt_details(b:&mut Builder,w:&World,pts:&[Vec3],route:usize){
    let mut rng=Rng((pts.len()as u32).wrapping_mul(3727)+12837);
    for i in (1..pts.len()-1).step_by(2){
        let p=pts[i];let tangent=(pts[i+1]-pts[i-1]).xz().normalize_or_zero();let normal=right(tangent);
        // Deterministic, irregular patches of actual loose stone in the
        // gravel lanes. Most stones are thumbnail-sized; larger material
        // remains in the photographed height/normal maps, not collision traps.
        let mut scatter=Rng((route as u32+1).wrapping_mul(19349663)^(i as u32+1).wrapping_mul(73856093));
        if scatter.next_f()>0.27 {
            let side=scatter.range(-2.08,2.08);
            let c=p.xz()+normal*side+tangent*scatter.range(-1.3,1.3);
            let (_,_,_,_,owner)=w.soil_location(c);
            let relief=w.road_relief(c);
            if owner==route&&w.gravel_at(c)>0.89&&scatter.next_f()<0.35+0.65*relief.loose {
                for _ in 0..(2+(scatter.next_f()*4.)as usize){
                    let q=c+vec2(scatter.range(-0.33,0.33),scatter.range(-0.29,0.29));
                    if w.gravel_at(q)<0.89||w.road_distance(q)>3.0{continue;}
                    let r=scatter.range(0.018,0.064);
                    let base=lift(q,near_road_height(w,q)-0.004);
                    loose_stone(b.here(base,true),base,r,&mut scatter);
                }
            }
        }
        for sign in [-1.,1.]{
            for _ in 0..3{
                let q=p.xz()+normal*sign*rng.range(2.35,4.12)+tangent*rng.range(-0.95,0.95);
                let (_,_,_,_,owner)=w.soil_location(q);
                if owner!=route||w.gravel_at(q)<0.25{continue;}
                let base=lift(q,w.dirt_mesh_height(q)+0.006);
                let m=b.here(base,true);let radius=rng.range(0.025,0.079);
                let tip=base+Y*(radius*rng.range(0.32,0.73));
                let col=ROCK|tint(0x9d927c,rng.range(0.73,1.19));
                for j in 0..5{let a=base+lift(forward(j as f32*TAU/5.)*radius,0.);let c=base+lift(forward((j+1)as f32*TAU/5.)*radius,0.);m.tri(a,c,tip,col);}
                if rng.next_f()>0.68&&crate::taiga::quarry_weight(q)<0.4{
                    let q=p.xz()+normal*sign*rng.range(3.75,4.55)+tangent*rng.range(-0.7,0.7);
                    let root=lift(q,w.dirt_mesh_height(q)+0.005);
                    let m=b.here(root,true);
                    for _ in 0..3{
                        let heading=rng.range(0.,TAU);let blade=lift(forward(heading)*0.018,0.);
                        let lean=lift(forward(heading)*rng.range(0.025,0.10),rng.range(0.12,0.29));
                        m.tri(root-blade,root+blade,root+lean,tint(0x74823e,rng.range(0.75,1.07)));
                    }
                }
            }
        }
    }
}

// Exact shared UV transform for the new loose limestone photograph. Its
// centimetre-scale large fragments supply the visual geometry footprints.
fn limestone_uv(p:Vec2)->Vec2{
    p*0.58+vec2(0.12*(p.x*0.11+p.y*0.10).sin(),0.16*(p.x*0.08-p.y*0.09).sin())
}
fn limestone_world(uv:Vec2)->Vec2{
    let mut p=uv/0.58;
    for _ in 0..5 {p+=(uv-limestone_uv(p))/0.58;}
    p
}
fn limestone_patch(p:Vec2)->f32{
    0.55+0.30*((p.x-1450.)*0.095+(p.y-210.)*0.047).sin()
        +0.20*((p.x-1450.)*0.047-(p.y-210.)*0.082).sin()
        +0.10*((p.x+p.y)*0.22).sin()
}
fn limestone_vertex(p:Vec3,n:Vec3,offset:f32)->Vertex{
    let mut v=Vertex::new(p,n,(96<<24)|0xffffff);
    // Geometry height, not a color: used by the vertex distance fade.
    v.n[3]=(offset.max(0.).min(0.08)/0.08*127.).round()as i8;
    v
}
fn limestone_face(m:&mut Mesh,a:(Vec3,f32),b:(Vec3,f32),c:(Vec3,f32)){
    let n=(b.0-a.0).cross(c.0-a.0).normalize_or_zero();
    if n.length_squared()<0.1{return;}
    m.0.extend([a,b,c].map(|(p,h)|limestone_vertex(p,n,h)));
}
fn limestone_fragment(m:&mut Mesh,w:&World,tile:Vec2,template:&([f32;2],f32,[[f32;2];6])){
    let (center,height,polygon)=template;
    let center=tile+Vec2::from_array(*center);
    let height=height.clamp(0.025,0.064);
    let point=|uv:Vec2,h:f32|{
        let p=limestone_world(uv);
        (lift(p,near_road_height(w,p)+h),h)
    };
    let foot=polygon.map(|p|point(tile+Vec2::from_array(p),-0.009));
    let shoulder=polygon.map(|p|point(center+(tile+Vec2::from_array(p)-center)*0.87,height*0.53));
    let crown=polygon.map(|p|point(center+(tile+Vec2::from_array(p)-center)*0.56,height*0.90));
    let top=point(center,height);
    for j in 0..6 {let k=(j+1)%6;
        limestone_face(m,foot[k],foot[j],shoulder[j]);
        limestone_face(m,foot[k],shoulder[j],shoulder[k]);
        limestone_face(m,shoulder[k],shoulder[j],crown[j]);
        limestone_face(m,shoulder[k],crown[j],crown[k]);
        limestone_face(m,top,crown[k],crown[j]);
    }
}
// Actual geometry streamed independently from the immutable world mesh.
// A camera-centred 23 m ready window includes a margin around the 17 m
// vertex fade. Recenter only after 4 m of travel; overlapping tiles are
// retained (including rejected tiles) without regeneration.
pub(crate) const LIMESTONE_MAX_VERTICES:usize=1000*30*3;
#[derive(Default)]
pub(crate) struct LimestoneCache {
    anchor:Option<Vec2>,
    tiles:std::collections::BTreeMap<(i32,i32),Mesh>,
    pub(crate) vertices:Vec<Vertex>,
    pub(crate) updates:u32,
    pub(crate) generated:u32,
}
impl LimestoneCache{
    fn tile(w:&World,x:i32,z:i32)->Mesh{
        let mut m=Mesh::default();
        let uv=vec2(x as f32,z as f32);
        let p=limestone_world(uv+Vec2::splat(0.5));
        if crate::taiga::quarry_weight(p)<0.93||limestone_patch(p)<0.63||
            crate::taiga::lake_radius(p)<1.18||w.road_distance(p)>=4.0||
            w.gravel_at(p)<0.80||crate::taiga::slope(w,p)>=0.42{return m;}
        let offset=((x as u32).wrapping_mul(73856093)^(z as u32).wrapping_mul(19349663))as usize;
        for i in 0..12{
            let template=&limestone_template::STONES[(offset+i*7)%limestone_template::STONES.len()];
            let p=limestone_world(uv+Vec2::from_array(template.0));
            if w.gravel_at(p)<0.82||w.road_distance(p)>4.0||limestone_patch(p)<0.63||
                crate::taiga::lake_radius(p)<1.18||crate::taiga::slope(w,p)>0.45{continue;}
            limestone_fragment(&mut m,w,uv,template);
        }
        m
    }
    /// True denotes a new batch upload; rotation/idle do not regenerate.
    pub(crate) fn update(&mut self,w:&World,eye:Vec2)->bool{
        if crate::taiga::pit_radius(eye)>1.23 || eye.x<1250. || eye.x>1644. {
            if self.anchor.take().is_some(){self.tiles.clear();self.vertices.clear();self.updates+=1;return true;}
            return false;
        }
        if self.anchor.is_some_and(|a|a.distance(eye)<4.){return false;}
        self.anchor=Some(eye);
        let c=limestone_uv(eye).floor();let (cx,cz)=(c.x as i32,c.y as i32);
        let inside=|x:i32,z:i32| limestone_world(vec2(x as f32+0.5,z as f32+0.5)).distance(eye)<=23.;
        self.tiles.retain(|&(x,z),_|inside(x,z));
        for z in cz-15..=cz+15{for x in cx-15..=cx+15{
            if !inside(x,z){continue;}
            if let std::collections::btree_map::Entry::Vacant(e)=self.tiles.entry((x,z)){
                e.insert(Self::tile(w,x,z));self.generated+=1;
            }
        }}
        let mut ordered:Vec<_>=self.tiles.iter().filter(|(_,m)|!m.0.is_empty()).collect();
        ordered.sort_by(|(a,_),(b,_)|{
            let d=|q:&&(i32,i32)|limestone_world(vec2(q.0 as f32+0.5,q.1 as f32+0.5)).distance(eye);
            d(a).total_cmp(&d(b))
        });
        self.vertices.clear();
        for (_,m) in ordered{
            if self.vertices.len()+m.0.len()>LIMESTONE_MAX_VERTICES{break;}
            self.vertices.extend_from_slice(&m.0);
        }
        self.updates+=1;
        true
    }
}
#[test]
fn limestone_cache_is_bounded_and_stable(){
    let w=World::new();let mut cache=LimestoneCache::default();let p=vec2(1479.,201.);
    assert!(cache.update(&w,p));assert!(cache.vertices.len()>6000&&cache.vertices.len()<=LIMESTONE_MAX_VERTICES);
    assert!(cache.vertices.iter().all(|v|v.c[3]==96));
    assert!(cache.vertices.iter().any(|v|v.n[3]>0));
    let generated=cache.generated;let counts=cache.vertices.len();
    assert!(!cache.update(&w,p+vec2(2.,0.)));assert_eq!(cache.generated,generated);assert_eq!(cache.vertices.len(),counts);
    assert!(cache.update(&w,p+vec2(5.,0.)));assert!(cache.generated-generated<300);
    assert!(cache.vertices.len()<=LIMESTONE_MAX_VERTICES);
    assert!(cache.update(&w,vec2(600.,175.)));assert!(cache.vertices.is_empty());
}
pub fn build(w: &mut World) -> MapMesh {
    let mut b = Builder {
        cells: (0..2*CELLS).map(|_| Mesh::default()).collect(),
        trim: Vec::new(),
        earth_high:(0..CELLS).map(|_|Mesh::default()).collect(),
        earth_low:(0..CELLS).map(|_|Mesh::default()).collect(),
        quarry_high:(0..CELLS).map(|_|Mesh::default()).collect(),
        quarry_low:(0..CELLS).map(|_|Mesh::default()).collect(),
        far: (0..72).map(|_| Mesh::default()).collect(),
    };
    let mut rng = Rng(46295);
    crate::coastal::distant(&mut b.far);
    let shore=crate::coastal::shoreline(w);
    let normals: Vec<_> = (0..GRID_X * GRID_Z)
        .map(|i| {
            if i < GRID_X || i >= GRID_X * (GRID_Z - 1) || i % GRID_X == 0 || i % GRID_X == GRID_X - 1 {
                return Y;
            }
            vec3(
                w.bed[i - 1] - w.bed[i + 1],
                2. * STEP,
                w.bed[i - GRID_X] - w.bed[i + GRID_X],
            )
            .normalize()
        })
        .collect();
    for k in 0..GRID_Z-1{for i in 0..GRID_X-1{
        let j=k*GRID_X+i;
        let corners=[j,j+GRID_X,j+GRID_X+1,j+1];
        let origin=grid_point(j);
        let center=origin+1.5;
        let pts=corners.map(|n|lift(grid_point(n),w.bed[n]));
        let (_,dirt,_,_,_)=if center.x>500.{w.soil_location(center)}else{(10000.,10000.,0.,0.,0)};
        if dirt<10.5{
            // Replaces coarse ground inside this cell, not an overlay.
            road_cell(&mut b,w,origin,dirt);
            continue;
        }
        let paint=terrain_paint(center);
        if crate::road::quarry_fine(center){
            let key=cell_index(lift(center,0.));
            let m=&mut b.quarry_high[key];
            for z in 0..3{for x in 0..3{
                let p=origin+vec2(x as f32,z as f32);
                let v=[p,p+Vec2::Y,p+Vec2::ONE,p+Vec2::X].map(|p|terrain_vertex(w,p,paint));
                quarry_face(m,[v[0],v[1],v[2]]);quarry_face(m,[v[0],v[2],v[3]]);
            }}
            // Only the distant variant simplifies; preserve exact 1 m edge
            // vertices along tile changes and boundaries with road meshes.
            let fine_edge=|side:Vec2|{
                let adj=center+side*3.;
                if !crate::road::quarry_fine(adj){return false;}
                let (_,dirt,_,_,_)=w.soil_location(adj);
                cell_index(lift(adj,0.))!=key||dirt<10.5
            };
            let corners=[origin,origin+Vec2::Y*3.,origin+Vec2::splat(3.),origin+Vec2::X*3.];
            let sides=[Vec2::NEG_X,Vec2::Y,Vec2::X,Vec2::NEG_Y];
            let mut rim=Vec::with_capacity(12);
            for j in 0..4{
                rim.push(terrain_vertex(w,corners[j],paint));
                if fine_edge(sides[j]){
                    let d=(corners[(j+1)%4]-corners[j])/3.;
                    for i in 1..3{rim.push(terrain_vertex(w,corners[j]+d*i as f32,paint));}
                }
            }
            let low=&mut b.quarry_low[key];
            if rim.len()==4{low.0.extend([rim[0],rim[1],rim[2],rim[0],rim[2],rim[3]]);}
            else{
                let mid=terrain_vertex(w,center,paint);
                for j in 0..rim.len(){low.0.extend([mid,rim[j],rim[(j+1)%rim.len()]]);}
            }
            continue;
        }
        if pts.iter().all(|p|p.y< -1.){continue;}
        let m=b.here(pts[0],false);
        // One canonical terrain mesh, with interpolated coastal weight.
        // No extra overlapping terrain surface or collision displacement.
        let coastal=corners.iter().any(|&i|shore[i]>0.002)&&paint>>24!=90;
        let paint=if coastal{crate::coastal::SHORE|(paint&0xffffff)}else{paint};
        for idx in [0,1,2,0,2,3]{
            let p=pts[idx];let mut v=Vertex::new(p,normals[corners[idx]],paint);
            v.n[3]=((if coastal{shore[corners[idx]]}else{flora::moisture(p.xz())})*127.)as i8;
            m.0.push(v);
        }
    }}
    drop(normals);
    crate::coastal::stones(w,&shore,|p,dim,seed,lod|crate::coastal::boulder(b.here(p,false),p,dim,seed,lod));
    drop(shore);
    for path_id in 0..crate::winter::BRIDGE_ROUTE {
        let pts = w.paths[path_id].clone();
        if dirt_route(path_id){dirt_details(&mut b,w,&pts,path_id);continue;}
        let last = pts.len() - 1;
        let side = |i: usize| {
            let lo = if i == 0 && (path_id == 0 || path_id == 5) {
                last - 1
            } else {
                i.saturating_sub(1)
            };
            let hi = if i == last && (path_id == 0 || path_id == 5) {
                1
            } else {
                (i + 1).min(last)
            };
            lift(right((pts[hi] - pts[lo]).xz().normalize()), 0.)
        };
        for (i, pt) in pts.windows(2).enumerate() {
            let p = pt[0];
            let q = pt[1];
            let a = side(i);
            let c = side(i + 1);
            let road_point = |v: Vec3| lift(v.xz(), if path_id>=10 {crate::taiga::profile_route(path_id,v.xz(),road_y(v.xz()))}else{road_y(v.xz())});
            let strip = |m: &mut Mesh, l: f32, r: f32, h: f32, col: u32| {
                let pos = |point: Vec3| {
                    let ground=road_point(point);
                    let rut=if dirt_route(path_id) {
                        -0.022*(1.-smooth(((point-p).xz().dot(a.xz()).abs().min((point-q).xz().dot(c.xz()).abs())-0.92).abs()/0.29))
                    }else{0.};
                    ground+(h+rut)*Y
                };
                // Subdivide the asphalt cross section to follow the wheel contact surface.
                if r-l>6. {
                    let edges=if dirt_route(path_id){vec![l,-1.24,-0.92,-0.62,0.,0.62,0.92,1.24,r]}else{vec![l,l*0.5,0.,r*0.5,r]};
                    for pair in edges.windows(2) {
                        let (x,y)=(pair[0],pair[1]);
                        let start = m.0.len();
                        m.quad(
                            pos(p + x * a),
                            pos(p + y * a),
                            pos(q + y * c),
                            pos(q + x * c),
                            col,
                        );
                        // Reuse the unused SNORM byte for signed distance to road centre.
                        for (v, d) in m.0[start..].iter_mut().zip([x, y, y, x, y, x]) {
                            v.n[3] = (d * 127. / r).round() as i8;
                        }
                    }
                } else {
                    m.quad(
                        pos(p + l * a),
                        pos(p + r * a),
                        pos(q + r * c),
                        pos(q + l * c),
                        col,
                    );
                }
            };
            let other = (p.z< -293.&&(p.x-100.).abs()<18.)||w.paths.iter().enumerate().any(|(j, path)| {
                j != path_id && path.iter().any(|v| v.xz().distance_squared(p.xz()) < 149.)
            });
            let open = p.xz().distance(PLAZA) < PLAZA_R + 6.;
            let m = b.here(p, false);
            let dirt=dirt_route(path_id);
            let width=if dirt{DIRT_WIDTH-0.20}else{WIDTH+0.20};
            let level=if path_id<4 {0.022-path_id as f32*0.004} else if dirt{0.018}else{0.031};
            strip(
                m,
                -width - 0.35,
                width + 0.35,
                level,
                if dirt{(40<<24)|0xb5a17c}else{ROAD | 0x474851},
            );
            let on_bridge=(path_id==BRIDGE_ROUTE && bridge_span(p.xz()))||(path_id==crate::taiga::BRIDGE_ROUTE&&crate::taiga::bridge_span(p.xz()));
            if on_bridge {
                russian::bridge_segment(m,w,p,q,a,c,i);
                continue;
            }
            for s in [-1., 1.] {
                let verge = |v: Vec3| lift(v.xz(), if dirt{w.terrain(v.xz())-0.06}else{w.ground(v.xz())-0.032});
                let h=level;
                let v = road_point(p + a * (width + 0.35) * s) + Y * h;
                let u = road_point(q + c * (width + 0.35) * s) + Y * h;
                let outer = verge(p + a * (width + 1.77) * s);
                let next = verge(q + c * (width + 1.77) * s);
                m.quad(v, u, next, outer, if dirt{(40<<24)|0xb5a17c}else{ROCK | 0x9a886f});
                m.quad(v, u, u - Y * 0.54, v - Y * 0.54, 0x524e49);
            }
            // Wrap the seaward rail around the drift pad, keeping both
            // access roads open. Mesh and contact share the same endpoints.
            let pad_rail = path_id == 0 && open && p.x > 180.;
            if (other || open) && !pad_rail {
                continue;
            }
            if !pad_rail && path_id < BRIDGE_ROUTE {
                strip(m, -0.153, -0.042, 0.048, STRIPE | 0xffd581);
                if i % 4 < 2 {
                    strip(m, 0.058, 0.168, 0.049, STRIPE | 0xffd581);
                }
            }
            for s in [-1., 1.] {
                if pad_rail && s < 0. {
                    continue;
                }
                if !pad_rail && (path_id <= BRIDGE_ROUTE || path_id==crate::taiga::BRIDGE_ROUTE) {
                    strip(
                        m,
                        (WIDTH - 0.35) * s,
                        (WIDTH - 0.15) * s,
                        0.047,
                        STRIPE | 0xfff6de,
                    );
                }
                let outside = |mut v: Vec3| {
                    if pad_rail {
                        let dx = ((PLAZA_R + 1.25).powi(2) - (v.z - PLAZA.y).powi(2))
                            .max(0.)
                            .sqrt();
                        v.x = v.x.max(PLAZA.x + dx);
                    }
                    road_point(v)
                };
                let edge = outside(p + (WIDTH + 0.63) * a * s);
                let next = outside(q + (WIDTH + 0.63) * c * s);
                let wall = path_id == 0
                    && ((s > 0. && (p.x > 165. || p.z.abs() > 250. || p.x < -210.))
                        || (s < 0. && p.x > 160. && p.z > 40.));
                let village_walk =
                    path_id == 0 && s < 0. && p.x > 180. && (45.0..166.).contains(&p.z);
                if village_walk {
                    let inner = edge - a * s * 0.06;
                    let end = next - c * s * 0.06;
                    let outer = road_point(edge + a * s * 1.56);
                    let last = road_point(next + c * s * 1.56);
                    m.quad(
                        inner + Y * 0.14,
                        end + Y * 0.14,
                        last + Y * 0.14,
                        outer + Y * 0.14,
                        village::STONE | 0xb6ac9f,
                    );
                    for (v, u) in [(inner, end), (outer, last), (inner, outer), (end, last)] {
                        m.quad(
                            v + Y * 0.14,
                            u + Y * 0.14,
                            u - Y * 0.58,
                            v - Y * 0.58,
                            BRICK | 0xb4ab97,
                        );
                    }
                } else if wall {
                    let col = if i % 3 == 0 { 0xb7a98c } else { 0xd5c8ad };
                    let along = (next - edge).normalize() * 0.022;
                    m.beam(
                        edge - along - Y * 0.194,
                        next + along - Y * 0.194,
                        0.62,
                        0.72,
                        BRICK | col,
                    );
                    m.beam(
                        edge - along + Y * 0.54,
                        next + along + Y * 0.54,
                        0.16,
                        0.135,
                        0x737477,
                    );
                    m.beam(
                        edge - along + Y * 0.605,
                        next + along + Y * 0.605,
                        0.182,
                        0.039,
                        0xd7d6cb,
                    );
                    m.block(edge + Y * 0.30, vec3(0.155, 0.70, 0.155), 0x8c8980);
                    m.block(next + Y * 0.30, vec3(0.14, 0.70, 0.14), 0x8c8980);
                    if i % 3 == 0 {
                        m.block(edge + Y * 0.69, vec3(0.185, 0.094, 0.185), 0xf29f43);
                    }
                    w.barrier(edge.xz(), next.xz(), 0.31, Material::Rail);
                    w.reserve(edge.xz(), 0.31);
                    w.reserve(edge.lerp(next, 0.5).xz(), 0.31);
                } else if i % 4 == 0 && path_id <= BRIDGE_ROUTE {
                    m.block(edge, vec3(0.14, 1.6, 0.14), 0xe0d8be);
                    m.block(edge + Y * 0.63, vec3(0.15, 0.17, 0.15), 0x2d3136);
                    m.block(edge + Y * 0.64, vec3(0.16, 0.085, 0.16), 0xf1783e);
                }
                if !village_walk && i % 13 == 5 && s < 0. && (path_id == 0 || path_id == 2) {
                    let foot = edge - a * 0.37;
                    m.pipe(foot - Y, foot + Y * 7.9, 0.103, 0.064, 0x373d42, 7);
                    m.pipe(
                        foot + Y * 7.9,
                        foot + Y * 8.32 + a * 1.04,
                        0.063,
                        0.052,
                        0x373d42,
                        6,
                    );
                    m.beam(
                        foot + Y * 8.34 + a * 0.98,
                        foot + Y * 8.34 + a * 1.88,
                        0.24,
                        0.105,
                        0x333338,
                    );
                    m.beam(
                        foot + Y * 8.28 + a * 1.1,
                        foot + Y * 8.28 + a * 1.85,
                        0.20,
                        0.05,
                        HEAD | 0xffeab6,
                    );
                    w.lamps.push(foot + Y * 8.22 + a * 1.49);
                    w.obstacle(foot.xz(), 0.14);
                }
            }
        }
    }
    // Flat, connected skid pad with concentric handling circles.
    let center = lift(PLAZA, 6.032);
    let disk = b.here(center, false);
    for j in 0..144 {
        let u = lift(forward(j as f32 * TAU / 144.), 0.);
        let v = lift(forward((j + 1) as f32 * TAU / 144.), 0.);
        disk.tri(
            center,
            center + u * PLAZA_R,
            center + v * PLAZA_R,
            ROAD | 0x595861,
        );
        let rim = |v: Vec3| center + v * PLAZA_R;
        disk.quad(
            rim(u),
            rim(v),
            rim(v) - Y * 0.55,
            rim(u) - Y * 0.55,
            0x716458,
        );
        for r in [11., 23., 35.] {
            if j % 4 < 2 {
                let p = center + Y * 0.032;
                disk.quad(
                    p + u * r,
                    p + v * r,
                    p + v * (r + 0.23),
                    p + u * (r + 0.23),
                    STRIPE | 0xf6d793,
                );
            }
        }
        if j % 12 == 0 {
            let p = center + u * 10.6;
            disk.pipe(p, p + Y * 0.44, 0.17, 0.048, 0xf5520c, 6);
            disk.pipe(p + Y * 0.21, p + Y * 0.31, 0.126, 0.098, 0xfaf5ed, 6);
        }
    }
    // The pad stays visible in the evening from all approaches.
    for i in [0, 2, 4, 6, 8] {
        let dir = forward(i as f32 * TAU / 10.);
        let foot = center + lift(dir * 50., 0.);
        if w.road_distance(foot.xz()) < WIDTH + 0.65 {
            continue;
        }
        let head = foot + Y * 9.5;
        let m = b.here(foot, false);
        m.pipe(foot - Y, head, 0.14, 0.07, 0x47535b, 7);
        m.block(head, vec3(0.98, 0.21, 0.77), HEAD | 0xffe5bb);
        w.lamps.push(head);
        w.obstacle(foot.xz(), 0.16);
    }
    // Village on the slopes, plus a row of roadside terraces.
    let mut houses = vec![];
    for _ in 0..420 {
        let p = vec2(rng.range(-284., 222.), rng.range(-306., 300.));
        if p.x < 110. && p.y > -174. && p.y < 155. && rng.next_f() > 0.20 {
            continue;
        }
        if w.road_distance(p) < 17.
            || houses.iter().any(|q: &Vec2| p.distance(*q) < 22.)
            || w.terrain(p) < 4.
        {
            continue;
        }
        if village::build(&mut b, w, p, houses.len(), false) {
            houses.push(p);
            // Keep layout choices separate from the placement sequence.
            for _ in 0..3 {
                rng.next_f();
            }
        }
    }
    for (i, p) in [
        vec2(214., 107.),
        vec2(214., 64.),
        vec2(215., 126.),
        vec2(215., 86.),
    ]
    .into_iter()
    .enumerate()
    {
        if w.road_distance(p) > 16.
            && houses.iter().all(|q| p.distance(*q) > 16.)
            && village::build(&mut b, w, p, 100 + i, true)
        {
            houses.push(p);
        }
    }
    crate::garage::build(b.here(lift(crate::garage::CENTER,crate::garage::floor()),false),w);
    crate::workshop::build(b.here(lift(crate::garage::CENTER,crate::garage::floor()),true),w);
    flora::populate(&mut b, w, &houses);
    russian::build(&mut b,w,&mut houses);
    taiga_scene::build(&mut b,w);
    // A striped lighthouse on a separate rocky skerry.
    let base = vec3(307., 0., -35.);
    let m = b.here(base, false);
    crate::coastal::boulder(m,base+Y*2.45,vec3(5.65,4.25,5.36),72191,2);
    for i in 0..42 {
        let p = base.xz() + forward(i as f32 * 2.4) * vec2(18., 21.) * rng.range(0.81, 1.08);
        let size = rng.range(0.7, 2.3);
        crate::coastal::boulder(m,lift(p,w.ground(p)-0.36),
            vec3(1.6,1.22,1.2)*size,7121u32.wrapping_add(i as u32*997),2);
    }
    for i in 0..6 {
        let p = base + Y * (5. + i as f32 * 3.7);
        let r = 3.7 - 0.24 * i as f32;
        m.pipe(
            p,
            p + Y * 3.71,
            r,
            r - 0.24,
            if i % 2 == 0 { 0xf6e8c9 } else { 0xbc3b25 },
            16,
        );
    }
    m.pipe(base + Y * 27., base + Y * 27.7, 3.3, 3.3, 0x272e35, 16);
    m.pipe(
        base + Y * 27.7,
        base + Y * 30.1,
        1.75,
        1.75,
        HEAD | 0xffe7b9,
        10,
    );
    for i in 0..8 {
        let post = base + lift(forward(i as f32 * TAU / 8.), 0.) * 1.83;
        m.pipe(
            post + Y * 27.62,
            post + Y * 30.23,
            0.116,
            0.116,
            0x23202a,
            5,
        );
    }
    m.pipe(base + Y * 29.89, base + Y * 30.2, 2.24, 2.24, 0x282632, 16);
    m.pipe(base + Y * 30.1, base + Y * 31.8, 2.55, 0.12, 0xb3341d, 12);
    for _ in 0..18 {
        let p = vec3(rng.range(302., 543.), 0., rng.range(-308., 350.));
        if p.xz().distance(base.xz()) < 30. || bridge_span(p.xz()) || w.ground(p.xz()) > -1. {
            continue;
        }
        let m = b.here(p, false);
        crate::vessels::coastal_yacht(m,p);
    }
    let mut map=b.pack(flora::meadow(w, &houses));
    winter_scene::append(&mut map,w);
    map
}
