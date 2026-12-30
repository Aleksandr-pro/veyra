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
    pub lod:u8, // 0 ordinary; 1 dense earth; 2 coarse earth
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
            let lod=if i<lod_base{0}else if i<lod_base+CELLS{1}else{2};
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
// Dense road ribbon for the four dirt routes. Mesh and tire query share
// World::road_relief. 0.32 m along the route and extra vertices at the two
// wheel ruts; shoulders feather into existing grass instead of hard seams.
fn dirt_ribbon(b:&mut Builder,w:&World,pts:&[Vec3]){
    let old=[-4.55,-3.85,-3.32,-2.80,-2.20,-1.60,-1.22,-0.92,-0.57,0.,
                           0.57,0.92,1.22,1.60,2.20,2.80,3.32,3.85,4.55];
    let expanded=[-6.35,-5.35,-4.55,-3.85,-3.32,-2.80,-2.20,-1.60,-1.22,-0.92,-0.57,0.,
                           0.57,0.92,1.22,1.60,2.20,2.80,3.32,3.85,4.55,5.35,6.35];
    let new=pts[0].x>1055.;
    let offsets:&[f32]=if new{&expanded}else{&old};
    let cols=offsets.len();
    let mut rows:Vec<(Vec3,Vec<Vertex>)>=vec![];
    let side=|i:usize|lift(right((pts[(i+1).min(pts.len()-1)]-pts[i.saturating_sub(1)]).xz().normalize()),0.);
    for (i,seg) in pts.windows(2).enumerate(){
        let n=(seg[0].distance(seg[1])/if seg[0].x>1055.{0.48}else{0.32}).ceil().max(1.) as usize;
        for j in 0..n {
            let t=j as f32/n as f32;
            let p=seg[0].lerp(seg[1],t);let a=side(i).lerp(side(i+1),t).normalize_or_zero();
            let row=offsets.iter().map(|&d|{
                let pos=(p+a*d).xz();let r=w.road_relief(pos);
                let y=w.terrain(pos)+0.018;
                let mut v=Vertex::new(lift(pos,y),Y,40<<24);
                v.n[3]=(d/4.55*127.).round() as i8;
                v.c=[(r.loose*255.) as u8,(r.pool*255.) as u8,(r.moisture*255.) as u8,40];
                v
            }).collect();rows.push((p,row));
        }
    }
    let p=*pts.last().unwrap();let a=side(pts.len()-1);
    rows.push((p,offsets.iter().map(|&d|{
        let pos=(p+a*d).xz();let r=w.road_relief(pos);
        let mut v=Vertex::new(lift(pos,w.terrain(pos)+0.018),Y,40<<24);
        v.n[3]=(d/4.55*127.).round() as i8;v.c=[(r.loose*255.) as u8,(r.pool*255.) as u8,(r.moisture*255.) as u8,40];v
    }).collect()));
    // Central differences on the actual shared vertices. Normal discontinuity
    // at tile boundaries is eliminated because neighboring rows are global.
    let mut normals=vec![vec![Y;cols];rows.len()];
    for i in 0..rows.len(){for j in 0..cols{
        let at=|i:usize,j:usize|Vec3::from(rows[i].1[j].p);
        let x=at(i,(j+1).min(cols-1))-at(i,j.saturating_sub(1));
        let z=at((i+1).min(rows.len()-1),j)-at(i.saturating_sub(1),j);
        let n=x.cross(z).normalize_or_zero();
        normals[i][j]=if n.y<0.{-n}else{n};
    }}
    for (i,(_,row)) in rows.iter_mut().enumerate(){for j in 0..cols{
        let n=normals[i][j];row[j].n[0]=(n.x*127.) as i8;row[j].n[1]=(n.y*127.) as i8;row[j].n[2]=(n.z*127.) as i8;
    }}
    let mut rng=Rng((pts.len() as u32).wrapping_mul(3727)+12837);
    for (i,(p,_)) in rows.iter().enumerate().step_by(11){
        let tangent=(rows[(i+1).min(rows.len()-1)].0-rows[i.saturating_sub(1)].0).xz().normalize_or_zero();
        let side=right(tangent);
        for sign in [-1.,1.] {
            for _ in 0..3 {
                let q=p.xz()+side*sign*rng.range(2.35,4.12)+tangent*rng.range(-0.95,0.95);
                if w.gravel_at(q)<0.25{continue;}
                let base=lift(q,w.terrain(q)+0.015);let m=b.here(base,true);
                let radius=rng.range(0.025,0.081);let h=radius*rng.range(0.32,0.73);
                let tip=base+Y*h+lift(forward(rng.range(0.,TAU))*radius*0.18,0.);
                let col=ROCK|tint(0x9d927c,rng.range(0.73,1.19));
                for j in 0..5 {
                    let a=base+lift(forward(j as f32*TAU/5.)*radius,0.);
                    let c=base+lift(forward((j+1)as f32*TAU/5.)*radius,0.);
                    m.tri(a,c,tip,col);
                }
                if rng.next_f()>0.55 {
                    let q=p.xz()+side*sign*rng.range(3.75,4.55)+tangent*rng.range(-0.7,0.7);
                    let root=lift(q,w.terrain(q)+0.012);
                    let m=b.here(root,true);
                    for _ in 0..4 {
                        let heading=rng.range(0.,TAU);
                        let blade=lift(forward(heading)*0.018,0.);
                        let lean=lift(forward(heading)*rng.range(0.025,0.10),rng.range(0.12,0.29));
                        m.tri(root-blade,root+blade,root+lean,tint(0x74823e,rng.range(0.75,1.07)));
                    }
                }
            }
        }
    }
    // The two versions use the SAME tile key and shared boundary rows.
    // The renderer selects exactly one version per tile, never both.
    let mut begin=0;
    while begin+1<rows.len(){
        let key=cell_index(rows[begin].0);let mut end=begin+1;
        while end+1<rows.len()&&cell_index(rows[end].0)==key{end+=1;}
        let hi=&mut b.earth_high[key];
        for i in begin..end{
            let(a,c)=(&rows[i].1,&rows[i+1].1);
            for j in 0..cols-1{hi.0.extend([a[j],a[j+1],c[j+1],a[j],c[j+1],c[j]]);}
        }
        let lo=&mut b.earth_low[key];
        let columns:&[usize]=if new{&[0,1,2,4,6,8,9,11,13,14,16,18,20,21,22]}else{&[0,2,4,6,7,9,11,12,14,16,18]};
        let mut i=begin;
        while i<end {
            let next=(i+5).min(end);
            let(a,c)=(&rows[i].1,&rows[next].1);
            for pair in columns.windows(2){
                let(l,r)=(pair[0],pair[1]);lo.0.extend([a[l],a[r],c[r],a[l],c[r],c[l]]);
            }
            i=next;
        }
        begin=end;
    }
}
pub fn build(w: &mut World) -> MapMesh {
    let mut b = Builder {
        cells: (0..2*CELLS).map(|_| Mesh::default()).collect(),
        trim: Vec::new(),
        earth_high:(0..CELLS).map(|_|Mesh::default()).collect(),
        earth_low:(0..CELLS).map(|_|Mesh::default()).collect(),
        far: (0..72).map(|_| Mesh::default()).collect(),
    };
    let mut rng = Rng(46295);
    for layer in 0..3 {
        let radius = 610. + layer as f32 * 395.;
        let at = |j: i32, k: i32| {
            let a = TAU * j.rem_euclid(480) as f32 / 480.;
            let v = vec2(a.cos(), a.sin());
            let f = |freq: f32| (a * freq + layer as f32 * 2.).sin();
            let peak = (105.
                + f(9.) * 36.
                + f(14.) * 14.
                + f(23.) * 12.
                + f(39.) * 11.
                + f(75.) * 5.
                + f(114.) * 3.1
                + f(173.) * 2.8)
                * (1. + 0.60 * layer as f32)
                * (1. - smooth((a.cos() - 0.13) * 2.) * 0.84);
            let t = k as f32 / 6.;
            let rough = 0.049 * (v.x * 43. + t * 9.).sin() * (v.y * 42. - t * 4.).cos();
            lift(
                v * (radius + (t + rough) * 138. + 1570.*smooth((v.x-0.38)/0.42)),
                peak * (t + rough * 0.73) - 12.,
            )
        };
        let point = |j: i32, k: i32| {
            let n = (at(j + 1, k) - at(j - 1, k))
                .cross(at(j, k + 1) - at(j, k - 1))
                .normalize_or_zero();
            let col = tint(0x54625e, 0.73 + 0.09 * k as f32);
            Vertex::new(at(j, k), n, ROCK | col)
        };
        let row: Vec<_> = (0..480)
            .flat_map(|i| (0..7).map(move |k| point(i, k)))
            .collect();
        for i in 0..480 {
            let chunk = &mut b.far[layer * 24 + i / 20];
            for j in 0..6 {
                let l = i * 7 + j;
                let r = (i + 1) % 480 * 7 + j;
                chunk
                    .0
                    .extend([row[l], row[r], row[r + 1], row[l], row[r + 1], row[l + 1]]);
            }
        }
    }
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
    for k in 0..GRID_Z - 1 {
        for i in 0..GRID_X - 1 {
            let j = k * GRID_X + i;
            let corners = [j, j + GRID_X, j + GRID_X + 1, j + 1];
            let pts = corners.map(|n| lift(grid_point(n), w.bed[n]));
            if pts.iter().all(|p| p.y < -1.) {
                continue;
            }
            let m = b.here(pts[0], false);
            for idx in [0, 1, 2, 0, 2, 3] {
                let p = pts[idx];
                let paint=if p.x>1060. && crate::taiga::pit_radius(p.xz())<1.10 { (90<<24)|0xc5b49b }
                    else if p.x>1060. && crate::taiga::radius(p.xz())<1.05 { (91<<24)|0x6d7950 } else { GRASS | 0x90904e };
                let mut v = Vertex::new(p, normals[corners[idx]], paint);
                v.n[3] = (flora::moisture(p.xz()) * 127.) as i8;
                m.0.push(v);
            }
        }
    }
    drop(normals);
    for path_id in 0..w.paths.len() {
        let pts = w.paths[path_id].clone();
        if dirt_route(path_id){dirt_ribbon(&mut b,w,&pts);continue;}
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
            let other = w.paths.iter().enumerate().any(|(j, path)| {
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
    m.pipe(
        base + Y * 2.5,
        base + Y * 6.65,
        5.45,
        4.98,
        ROCK | 0x857d74,
        20,
    );
    for i in 0..42 {
        let p = base.xz() + forward(i as f32 * 2.4) * vec2(18., 21.) * rng.range(0.81, 1.08);
        let size = rng.range(0.7, 2.3);
        m.oval(
            lift(p, w.ground(p) - 0.36),
            vec3(1.6, 0.85, 1.2) * size,
            ROCK | 0x6f6961,
            6,
        );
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
        let begin = m.0.len();
        m.oval(p, vec3(3.6, 0.87, 1.24), 0xe7ddce, 8);
        m.pipe(p, p + Y * 9.3, 0.076, 0.04, 0x4a4843, 4);
        m.tri(
            p + Y * 1.25,
            p + Y * 9.13,
            p + Y * 1.25 + X * 3.24 + Z,
            0xffefdc,
        );
        // Every vertex in a sailboat follows the same wave phase.
        for v in &mut m.0[begin..] {
            v.c[3] = 20;
            v.n[3] = ((p.x * 0.25 + p.z * 0.109).sin() * 126.) as i8;
        }
    }
    b.pack(flora::meadow(w, &houses))
}
