// Original kitchen gardens for Berezovka. Local dimensions are metres;
// the garden is independent of the house mesh and conforms to plot terrain.
use super::*;

const TILLED: u32 = 50 << 24;
const CROP_LEAF:u32=55<<24;
const POLYCARBONATE: u32 = 51 << 24;
const GALVANIZED: u32 = 0x89958d;
const SOIL_DARK: u32 = TILLED | 0x64503a;
const SOIL_PATH: u32 = TILLED | 0x8a795b;
const PLOT_X: f32 = 2.40;
const PLOT_Z: f32 = 2.08;

#[derive(Clone, Copy)]
struct Plot {
    p: Vec2,
    s: Vec3,
    f: Vec3,
}
impl Plot {
    fn flat(self, x: f32, z: f32) -> Vec2 {
        self.p + (self.s * x + self.f * z).xz()
    }
    fn at(self, w: &World, x: f32, z: f32, dy: f32) -> Vec3 {
        let p = self.flat(x, z);
        lift(p, w.ground(p) + dy)
    }
    fn level(self, x: f32, z: f32, y: f32) -> Vec3 {
        lift(self.flat(x, z), y)
    }
}

// Cover the actual cultivated rectangle with small, overlapping clearings.
// The slight irregular fringe belongs to the compacted footpath, not an
// oversized circular grass exclusion around the entire house.
fn clear_rect(w: &mut World, p: Plot, x0: f32, x1: f32, z0: f32, z1: f32) {
    let nx = ((x1 - x0) / 0.83).ceil().max(1.) as usize;
    let nz = ((z1 - z0) / 0.83).ceil().max(1.) as usize;
    let dx = (x1 - x0) / nx as f32;
    let dz = (z1 - z0) / nz as f32;
    let radius = (dx * dx + dz * dz).sqrt() * 0.51 + 0.035;
    for i in 0..nx {
        for j in 0..nz {
            w.clear_grass(
                p.flat(x0 + dx * (i as f32 + 0.5), z0 + dz * (j as f32 + 0.5)),
                radius,
            );
        }
    }
}

// Compacted soil, visible as a separate material even at middle distances.
// Modest edge irregularity and a grid conform to the exact terrain triangles,
// avoiding the old flat brown boxes suspended above slopes.
fn soil(m: &mut Mesh, w: &World, p: Plot, id: usize) {
    const NX: usize = 12;
    const NZ: usize = 10;
    let seed = id as f32 * 0.73;
    let point = |i: usize, j: usize| {
        let a = i as f32 / NX as f32 * 2. - 1.;
        let b = j as f32 / NZ as f32 * 2. - 1.;
        let edge_x = (b * 15. + seed).sin() * 0.055 + (b * 8. - seed).cos() * 0.025;
        let edge_z = (a * 13. - seed).sin() * 0.054 + (a * 6. + seed).cos() * 0.025;
        p.at(
            w,
            a * (PLOT_X + edge_x * a.abs().powi(4)),
            b * (PLOT_Z + edge_z * b.abs().powi(4)),
            0.045,
        )
    };
    for i in 0..NX {
        for j in 0..NZ {
            let mottled = 0.94 + 0.11 * (i as f32 * 1.7 + j as f32 * 2.3 + seed).sin();
            m.quad(
                point(i, j),
                point(i, j + 1),
                point(i + 1, j + 1),
                point(i + 1, j),
                tint(SOIL_PATH, mottled),
            );
        }
    }
}

// One raised cultivation bed, with gently cambered soil, shallow furrows and
// hand-worked unevenness. Plants use the same elevation function as the ridge.
fn ridge_height(t: f32, a: f32) -> f32 {
    let cross = (1. - a.abs().powf(1.65)).max(0.);
    let ends = smooth(t * 7.).min(smooth((1. - t) * 7.));
    0.045 + (0.123 * cross) * ends
}
fn bed(m: &mut Mesh, w: &World, p: Plot, x: f32, z0: f32, z1: f32, row: usize, boarded: bool) {
    const PROFILE: [f32; 7] = [-1., -0.77, -0.40, 0., 0.40, 0.77, 1.];
    let n = ((z1 - z0) / 0.36).ceil().max(2.) as usize;
    let half = 0.43;
    let point = |i: usize, j: usize| {
        let t = i as f32 / n as f32;
        let a = PROFILE[j];
        let wave = ((i as f32 * 1.9 + row as f32 * 2.5).sin() * 0.017
            + (i as f32 * 0.57 + row as f32).cos() * 0.009) * a.abs();
        p.at(
            w,
            x + a * half + wave,
            z0 + t * (z1 - z0),
            ridge_height(t, a),
        )
    };
    for i in 0..n {
        for j in 0..PROFILE.len() - 1 {
            let crest = 0.90 + 0.10 * (1. - PROFILE[j].abs());
            let irregular = 0.95 + 0.08 * (i as f32 * 2.18 + j as f32 + row as f32).sin();
            m.quad(point(i, j), point(i + 1, j), point(i + 1, j + 1), point(i, j + 1),
                tint(SOIL_DARK, crest * irregular));
        }
    }
    if boarded {
        let timber = WOOD | [0x92734d, 0xa38a68, 0x7e6b50][row % 3];
        // Weathered plank strips follow the ground; square ends, not crude
        // soil boxes. No rigid obstruction: tiny edging can be driven over.
        for side in [-1., 1.] {
            for j in 0..n {
                let a = p.at(w, x + side * 0.46, z0 + (z1-z0)*j as f32/n as f32, 0.12);
                let z = p.at(w, x + side * 0.46, z0 + (z1-z0)*(j+1) as f32/n as f32, 0.12);
                m.beam(a, z, 0.052, 0.15, timber);
            }
        }
        for z in [z0, z1] {
            m.beam(p.at(w,x-0.46,z,0.12),p.at(w,x+0.46,z,0.12),0.05,0.15,timber);
        }
    }
}

fn crop_root(p: Plot, w: &World, x: f32, z: f32, row_x:f32, z0:f32,z1:f32) -> Vec3 {
    let t=((z-z0)/(z1-z0)).clamp(0.,1.);
    let across=((x-row_x)/0.43).clamp(-1.,1.);
    p.at(w,x,z,ridge_height(t,across)-0.018)
}

// A real curved leaf surface: two folded edges, narrowing tip, faceted
// midrib and individually colored panels. Double-sided material means no
// billboard or alpha atlas dependency. This is used especially by cabbages.
fn broad_leaf(m: &mut Mesh, base: Vec3, dir: Vec3, len: f32, width: f32,
              arch: f32, tip_rise: f32, crease: f32, col: u32) {
    let a = Y.cross(dir).normalize_or_zero();
    let mid = base + dir * (len * 0.43) + Y * arch;
    let upper = base + dir * (len * 0.75) + Y * (arch * 0.55 + tip_rise * 0.45);
    let tip = base + dir * len + Y * tip_rise;
    let l = mid + a * (width * 0.50) - Y * crease;
    let r = mid - a * (width * 0.49) - Y * crease;
    let ll = upper + a * (width * 0.30) - Y * (crease * 0.65);
    let rr = upper - a * (width * 0.34) - Y * (crease * 0.52);
    let bright = tint(col, 1.12);
    let dim = tint(col, 0.91);
    m.tri(base, mid, l, dim);
    m.tri(base, r, mid, bright);
    m.quad(mid, upper, ll, l, col);
    m.quad(r, rr, upper, mid, bright);
    m.tri(upper, tip, ll, col);
    m.tri(rr, tip, upper, dim);
}

// Compact four-triangle pointed leaflet, suitable for compound potato and
// tomato foliage. The lifted central vein gives actual three-dimensional
// shading and a different silhouette from rounded low-poly bushes.
fn leaflet(m:&mut Mesh, base:Vec3, direction:Vec3, length:f32, width:f32, rise:f32, col:u32) {
    let d=direction.normalize_or_zero();
    let u=Y.cross(d).normalize_or_zero();
    let tip=base+d*length+Y*rise;
    let mid=base+d*(length*0.49)+Y*(rise*0.65+width*0.14);
    let l=mid+u*(width*0.50)-Y*(width*0.13);
    let r=mid-u*(width*0.44)-Y*(width*0.13);
    m.tri(base,mid,l,tint(col,0.94));
    m.tri(base,r,mid,col);
    m.tri(mid,tip,l,tint(col,1.08));
    m.tri(r,tip,mid,col);
}

fn stem(m:&mut Mesh,a:Vec3,z:Vec3,w:f32,col:u32) {
    // Two very narrow stem faces instead of heavy capped cylinders.
    for v in [X,Z] {
        m.quad(a-v*w,z-v*w*0.55,z+v*w*0.55,a+v*w,col);
    }
}

fn cabbage(m:&mut Mesh,o:Vec3,rng:&mut Rng) {
    let scale=rng.range(0.83,1.14);
    let phase=rng.range(0.,TAU);
    let outer=[0x4b7051,0x5c8060,0x688d69,0x54765d];
    for j in 0..7 {
        let a=phase+TAU*j as f32/7.+rng.range(-0.18,0.18);
        let d=lift(forward(a),0.);
        let col=CROP_LEAF|tint(outer[j%4],rng.range(0.87,1.13));
        broad_leaf(m,o+Y*0.015*scale,d,rng.range(0.235,0.31)*scale,
            rng.range(0.155,0.205)*scale,rng.range(0.12,0.16)*scale,
            rng.range(0.035,0.076)*scale,0.027*scale,col);
    }
    // Upright folded inner leaves form a recognizable pale round cabbage
    // head, rather than adding a sphere on the ground.
    for j in 0..6 {
        let a=phase+0.45+TAU*j as f32/6.;
        let col=CROP_LEAF|tint([0x91ad77,0xa3bc84,0x779d6a][j%3],rng.range(0.93,1.08));
        let d=lift(forward(a),0.);
        broad_leaf(m,o+Y*0.036*scale,d,0.145*scale,0.15*scale,
            0.188*scale,0.16*scale,0.025*scale,col);
    }
    for j in 0..3 {
        let d=lift(forward(phase+1.2+j as f32*TAU/3.),0.);
        broad_leaf(m,o+Y*0.105*scale,d,0.067*scale,0.087*scale,
            0.11*scale,0.078*scale,0.016*scale,CROP_LEAF|0xb6ca96);
    }
}

fn potato(m:&mut Mesh,o:Vec3,rng:&mut Rng) {
    let scale=rng.range(0.82,1.16);
    let phase=rng.range(0.,TAU);
    for j in 0..4 {
        let a=phase+TAU*j as f32/4.+rng.range(-0.32,0.32);
        let d=lift(forward(a),0.);
        let u=Y.cross(d);
        let end=o+d*rng.range(0.10,0.17)*scale+Y*rng.range(0.27,0.40)*scale;
        stem(m,o,end,0.007*scale,CROP_LEAF|0x63833c);
        for layer in 1..=2 {
            let c=o.lerp(end,0.32+0.25*layer as f32);
            for s in [-1.,1.] {
                let dir=(d*0.58+u*s*0.76).normalize_or_zero();
                let len=rng.range(0.10,0.15)*scale;
                leaflet(m,c,dir,len,0.065*scale,-0.024*scale,
                    CROP_LEAF|tint([0x527a33,0x688e3c,0x779952][(j+layer)%3],rng.range(0.90,1.11)));
            }
        }
        leaflet(m,end,d,0.14*scale,0.069*scale,0.018*scale,CROP_LEAF|0x638a38);
        // Sparse cream/pale violet potato blossoms, like real summer plants.
        if j==0 && rng.next_f()<0.43 {
            let top=end+Y*0.027;
            for k in 0..5 {
                let q=lift(forward(phase+k as f32*TAU/5.),0.);
                m.tri(top,top+q*0.033+Y*0.004,
                    top+lift(forward(phase+(k+1)as f32*TAU/5.),0.)*0.033+Y*0.004,
                    if k%2==0{0xd9d4e1}else{0xb2a4cf});
            }
        }
    }
}

fn onions(m:&mut Mesh,o:Vec3,rng:&mut Rng) {
    let phase=rng.range(0.,TAU);
    let scale=rng.range(0.84,1.17);
    for j in 0..6 {
        let d=lift(forward(phase+j as f32*TAU/6.),0.);
        let a=Y.cross(d);
        let h=rng.range(0.23,0.42)*scale;
        let w=rng.range(0.016,0.026)*scale;
        let base=o+d*0.011;
        let mid=base+Y*h*0.58+d*0.035*scale;
        let tip=base+Y*h+d*rng.range(0.075,0.14)*scale;
        let c=CROP_LEAF|tint([0x436b39,0x658c50,0x79a067][j%3],rng.range(0.91,1.09));
        m.quad(base-a*w*0.47,mid-a*w*0.50,mid+a*w*0.47,base+a*w*0.41,c);
        m.tri(mid-a*w*0.50,tip,mid+a*w*0.47,tint(c,1.09));
    }
}

fn beet(m:&mut Mesh,o:Vec3,rng:&mut Rng) {
    let phase=rng.range(0.,TAU);
    for j in 0..7 {
        let d=lift(forward(phase+j as f32*TAU/7.),0.);
        let h=rng.range(0.12,0.21);
        let petiole=o+d*0.071+Y*h;
        stem(m,o,petiole,0.005,0x965048);
        broad_leaf(m,petiole,d,rng.range(0.12,0.18),rng.range(0.068,0.104),
            0.045,-0.012,0.01,CROP_LEAF|tint([0x406839,0x527d45,0x70965a][j%3],rng.range(0.88,1.1)));
    }
}

// Small squashed tomato fruit with a separate calyx. Seven facets are ample
// at driving distances; these are fruits on real branched plants, not balls
// standing in for an entire leaf canopy.
fn fruit(m:&mut Mesh,c:Vec3,r:f32,col:u32) {
    let top=c+Y*r*0.78;
    let bottom=c-Y*r*0.85;
    for j in 0..7 {
        let a=TAU*j as f32/7.;
        let next=TAU*(j+1)as f32/7.;
        let u=lift(forward(a),0.);
        let v=lift(forward(next),0.);
        let x=c+u*r;
        let z=c+v*r;
        m.tri(top,x,z,tint(col,0.98+0.07*a.sin()));
        m.tri(bottom,z,x,tint(col,0.85+0.08*a.cos()));
        m.tri(top+Y*0.004,top+u*r*0.44-Y*r*0.07,top+v*r*0.31-Y*r*0.04,CROP_LEAF|0x4e6931);
    }
}
fn tomatoes(m:&mut Mesh,o:Vec3,p:Plot,rng:&mut Rng,idx:usize) {
    let h=rng.range(0.82,1.13);
    let stake=o+p.s*0.075;
    let lean=p.f*rng.range(-0.035,0.035);
    m.pipe(stake-Y*0.06,stake+Y*(h+0.08)+lean,0.021,0.016,WOOD|0x95835e,5);
    stem(m,o,o+Y*h+p.s*0.038,0.009,CROP_LEAF|0x55783a);
    let phase=rng.range(0.,TAU);
    for j in 0..5 {
        let a=phase+j as f32*TAU*0.37;
        let d=lift(forward(a),0.);
        let u=Y.cross(d);
        let start=o+Y*h*(0.23+0.15*j as f32);
        let end=start+d*rng.range(0.12,0.19)+Y*rng.range(0.019,0.072);
        stem(m,start,end,0.005,CROP_LEAF|0x5e843d);
        for k in 0..2 {
            let q=start.lerp(end,0.42+0.38*k as f32);
            for side in [-1.,1.] {
                let dir=(d*0.67+u*side*0.64).normalize_or_zero();
                leaflet(m,q,dir,rng.range(0.069,0.108),0.043,0.016,
                    CROP_LEAF|tint([0x436b30,0x5c813b,0x6b9247][(j+k)%3],rng.range(0.91,1.08)));
            }
        }
        leaflet(m,end,d,0.078,0.043,0.015,CROP_LEAF|0x547d39);
        if j==1 || j==3 {
            let c=start.lerp(end,0.64)-Y*0.072;
            stem(m,start.lerp(end,0.64),c+Y*0.025,0.004,CROP_LEAF|0x59743d);
            fruit(m,c,rng.range(0.040,0.059),if (j+idx)%3==0{0xb89948}else{0xc84b2d});
            fruit(m,c+u*0.096-Y*0.035,rng.range(0.034,0.049),if idx%3==1{0xadbb52}else{0xe06d37});
        }
    }
    // Two pale twine ties across the stem and stake.
    for z in [0.37,0.70] {
        let c=o+Y*(h*z)+p.s*0.04;
        m.obb(c,p.s*0.10,Y*0.012,p.f*0.025,0xd0c49b);
    }
}

fn crops(m:&mut Mesh,w:&World,p:Plot,x:f32,z0:f32,z1:f32,row:usize,kind:usize,rng:&mut Rng) {
    let spacing=match kind{0=>0.58,1=>0.49,2=>0.22,3=>0.73,_=>0.38};
    let n=((z1-z0-0.32)/spacing).floor().max(1.) as usize+1;
    for j in 0..n {
        let q=x+rng.range(-0.065,0.065);
        let z=z0+0.18+j as f32*(z1-z0-0.36)/(n-1).max(1) as f32+rng.range(-0.042,0.042);
        let o=crop_root(p,w,q,z,x,z0,z1);
        match kind {
            0=>cabbage(m,o,rng),1=>potato(m,o,rng),2=>onions(m,o,rng),
            3=>tomatoes(m,o,p,rng,j+row),_=>beet(m,o,rng),
        }
    }
    if kind==3 {
        // A restrained, taut garden string between supports, not a fence.
        let a=p.at(w,x+0.075,z0+0.23,0.80);
        let z=p.at(w,x+0.075,z1-0.23,0.80);
        m.pipe(a,z,0.006,0.006,0xa39c84,3);
    }
}

// Thin four-sided tubing with open joins. Each arc segment needs only
// eight triangles; adjacent frame sections cover all interior endpoints.
fn frame_tube(m: &mut Mesh, a: Vec3, z: Vec3, r: f32, col: u32) {
    let delta=(z-a).normalize_or_zero();
    if delta.length_squared()<0.5{return}
    let u=delta.cross(if delta.y.abs()<0.90{Y}else{X}).normalize_or_zero();
    let v=delta.cross(u);
    let ring=[u,v,-u,-v];
    for i in 0..4 {
        let q=ring[i];let next=ring[(i+1)%4];
        m.smooth([a+q*r,a+next*r,z+next*r,z+q*r],[q,next,next,q],col);
    }
}

// Polycarbonate greenhouse shell. Opaque material 51 is deliberately
// diffused/frosted by the world shader; silhouette, ribs, seams, door and
// vent remain legible without alpha sorting or extra draw calls.
fn tunnel(m:&mut Mesh,w:&mut World,p:Plot,x:f32,z0:f32,z1:f32,half:f32,wall:f32,arch:f32,full:bool,id:usize)->bool {
    let mut lo=f32::INFINITY;
    let mut hi=f32::NEG_INFINITY;
    for a in [-1.,0.,1.] {
        for z in [z0,(z0+z1)*0.5,z1] {
            let y=w.ground(p.flat(x+a*half,z));
            lo=lo.min(y);hi=hi.max(y);
        }
    }
    // On steep unlevel plots an open bed is a more believable choice.
    if hi-lo > (if full { 0.50 } else { 0.30 }) { return false; }
    let base=hi+0.065;
    const ARC:usize=8;
    let shape=|j:usize,z:f32| {
        let a=j as f32*std::f32::consts::PI/ARC as f32;
        p.level(x-half*a.cos(),z,base+wall+arch*a.sin())
    };
    let normal=|j:usize| {
        let a=j as f32*std::f32::consts::PI/ARC as f32;
        (p.s*(-a.cos()/half)+Y*(a.sin()/arch)).normalize()
    };
    let frame=if full{GALVANIZED}else{0xabb4a0};
    let tint_panel=if id%2==0{0x9bab9f}else{0xbac8ba};
    let segments=if full{4}else{5};
    // Longitudinal skins and the fine alternating sheet tones/seams.
    for i in 0..segments {
        let a=z0+(z1-z0)*i as f32/segments as f32;
        let z=z0+(z1-z0)*(i+1)as f32/segments as f32;
        for j in 0..ARC {
            let c=POLYCARBONATE|tint(tint_panel,0.95+0.035*((i+j)%4)as f32);
            m.smooth(
                [shape(j,a),shape(j,z),shape(j+1,z),shape(j+1,a)],
                [normal(j),normal(j),normal(j+1),normal(j+1)],c);

        }
        for s in [-1.,1.] {
            let edge=x+s*half;
            m.quad(p.level(edge,a,base),p.level(edge,z,base),
                   p.level(edge,z,base+wall),p.level(edge,a,base+wall),
                   POLYCARBONATE|tint(tint_panel,0.89));
        }
    }
    let rib=if full{0.022}else{0.014};
    for i in 0..=segments {
        let z=z0+(z1-z0)*i as f32/segments as f32;
        for j in 0..ARC {
            let a=shape(j,z);
            let next=shape(j+1,z);
            frame_tube(m,a,next,rib,frame);
        }
        for s in [-1.,1.] {
            let foot=p.at(w,x+s*half,z,-0.045);
            let upper=p.level(x+s*half,z,base+wall);
            frame_tube(m,foot,upper,rib*1.15,frame);
        }
        // Foundations follow terrain; low base board makes the leveled
        // frame sit on the actual garden rather than hover at its high corner.
        if i<segments {
            let next_z=z0+(z1-z0)*(i+1)as f32/segments as f32;
            for s in [-1.,1.] {
                let edge=x+s*half;
                let a=p.at(w,edge,z,-0.02);
                let b=p.at(w,edge,next_z,-0.02);
                m.quad(a,b,p.level(edge,next_z,base+0.07),p.level(edge,z,base+0.07),
                    WOOD|0x8a795d);
            }
        }
    }
    for j in [0,2,4,6,8] {
        frame_tube(m,shape(j,z0),shape(j,z1),rib,frame);
    }
    // Closed end walls; a framed distinct door on the front end of the full
    // greenhouse, with an upper ventilation flap at the opposite end.
    for z in [z0,z1] {
        let foot=p.level(x,z,base);
        for j in 0..ARC {
            m.tri(foot,shape(j,z),shape(j+1,z),POLYCARBONATE|tint(tint_panel,0.91));
        }
        for s in [-1.,1.] {
            m.tri(foot,p.level(x+s*half,z,base),p.level(x+s*half,z,base+wall),
                POLYCARBONATE|tint(tint_panel,0.87));
        }
    }
    if full {
        let doorw=0.66;
        let doorh=(wall+arch*0.77).max(1.46);
        let q=p.level(x,z1+0.03,base+doorh*0.5);
        m.obb(q,p.s*doorw,Y*doorh,p.f*0.026,POLYCARBONATE|0x91a99e);
        for s in [-1.,1.] {
            let u=q+p.s*s*doorw*0.5+p.f*0.025;
            m.obb(u,p.s*0.031,Y*(doorh+0.025),p.f*0.035,frame);
        }
        for h in [-0.5,0.,0.5] {
            m.obb(q+Y*doorh*h+p.f*0.025,p.s*(doorw+0.04),Y*0.035,p.f*0.035,frame);
        }
        m.obb(q+p.s*0.235+Y*0.065+p.f*0.06,p.s*0.085,Y*0.045,p.f*0.05,0x465047);
        let vent=p.level(x,z0-0.035,base+wall+arch*0.56);
        m.obb(vent,p.s*0.43,Y*0.27,p.f*0.025,POLYCARBONATE|0x748f85);
        for s in [-1.,1.] {
            m.obb(vent+Y*s*0.15-p.f*0.012,p.s*0.49,Y*0.027,p.f*0.035,frame);
            m.obb(vent+p.s*s*0.235-p.f*0.012,p.s*0.027,Y*0.30,p.f*0.035,frame);
        }
    }
    // Only structural perimeter and actual corner posts have physical
    // collisions. No artificial garden/crop collider or invisible box.
    let a=p.flat(x-half,z0);let b=p.flat(x+half,z0);
    let c=p.flat(x+half,z1);let d=p.flat(x-half,z1);
    for (u,v) in [(a,b),(b,c),(c,d),(d,a)] {
        w.barrier(u,v,if full{0.05}else{0.035},Material::Post);
        w.reserve(u,0.10);
    }
    true
}

fn barrel(m:&mut Mesh,w:&mut World,p:Plot,x:f32,z:f32,id:usize) {
    let o=p.at(w,x,z,0.035);
    let blue=[0x54769a,0x668578,0x778595,0x526c88][id%4];
    // Slight bulge, pressed steel bands and dark open top with water inside.
    m.pipe(o,o+Y*0.16,0.255,0.27,blue,10);
    m.pipe(o+Y*0.16,o+Y*0.62,0.27,0.267,tint(blue,1.06),10);
    // Its upper shoulder is uncapped, leaving the water and rim exposed.
    for j in 0..10 {
        let a=lift(forward(j as f32*TAU/10.),0.);
        let b=lift(forward((j+1)as f32*TAU/10.),0.);
        m.smooth([o+a*0.267+Y*0.62,o+b*0.267+Y*0.62,
                  o+b*0.255+Y*0.72,o+a*0.255+Y*0.72],
                 [a,b,b,a],tint(blue,0.89));
    }
    for h in [0.15,0.59] {
        m.pipe(o+Y*h,o+Y*(h+0.035),0.280,0.280,tint(blue,0.75),10);
    }
    for j in 0..10 {
        let a=lift(forward(j as f32*TAU/10.),0.);
        let b=lift(forward((j+1)as f32*TAU/10.),0.);
        m.quad(o+a*0.255+Y*0.72,o+b*0.255+Y*0.72,
            o+b*0.224+Y*0.72,o+a*0.224+Y*0.72,0x52585b);
        m.quad(o+a*0.224+Y*0.72,o+b*0.224+Y*0.72,
            o+b*0.223+Y*0.64,o+a*0.223+Y*0.64,0x344753);
        m.tri(o+Y*0.645,o+a*0.223+Y*0.645,o+b*0.223+Y*0.645,0x5f7d8b);
    }
    // Small brass tap at the bottom.
    let tap=o+p.f*0.275+Y*0.19;
    m.pipe(tap,tap+p.f*0.078,0.018,0.015,0x9d8970,5);
    m.obb(tap+p.f*0.058+Y*0.027,p.s*0.071,Y*0.019,p.f*0.026,0x88674c);
    w.post(o.xz(),0.27,Material::Post);
}

fn crate_box(m:&mut Mesh,p:Plot,w:&World,x:f32,z:f32,id:usize) {
    let o=p.at(w,x,z,0.064);
    let col=WOOD|[0x9c8261,0x826a4e,0xb19974][id%3];
    m.obb(o-Y*0.006,p.s*0.52,Y*0.055,p.f*0.38,tint(col,0.87));
    for s in [-1.,1.] {
        for h in [0.06,0.145] {
            m.obb(o+p.s*s*0.25+Y*h,p.s*0.036,Y*0.063,p.f*0.41,col);
            m.obb(o+p.f*s*0.185+Y*h,p.s*0.51,Y*0.062,p.f*0.034,col);
        }
        for t in [-1.,1.] {
            m.obb(o+p.s*s*0.23+p.f*t*0.165+Y*0.092,p.s*0.047,Y*0.21,p.f*0.048,tint(col,0.76));
        }
    }
}

// Both old and new houses call this with the same rear/left plot center.
pub(super) fn build(b:&mut Builder,w:&mut World,p:Vec2,side:Vec3,front:Vec3,id:usize) {
    let plot=Plot{p,s:side.normalize_or_zero(),f:front.normalize_or_zero()};
    if plot.s.length_squared()<0.9||plot.f.length_squared()<0.9{return}
    // Validate the whole occupied footprint, not just its center, to avoid
    // touching a route when a rotated lot is close to the pavement.
    for x in [-PLOT_X-0.1,0.,PLOT_X+0.1] {
        for z in [-PLOT_Z-0.1,0.,PLOT_Z+0.1] {
            let q=plot.flat(x,z);
            if w.ground(q)<1.4||w.plant_clearance(q,w.road_distance(q))<8.5{return}
        }
    }
    clear_rect(w,plot,-PLOT_X,PLOT_X,-PLOT_Z,PLOT_Z);
    let origin=plot.at(w,0.,0.,0.);
    let mut rng=Rng(9187u32.wrapping_add((id as u32).wrapping_mul(7633)));
    let coarse=b.here(origin,false);
    let first=coarse.0.len();
    soil(coarse,w,plot,id);
    // Full polycarbonate greenhouse on selected lots, low hoop bed on
    // others. Remaining space keeps uniform hand-planted rows and paths.
    let mut covered=0;
    if id%5==0 {
        if tunnel(coarse,w,plot,-1.20,-1.83,1.64,1.03,0.58,1.06,true,id){covered=2;}
    }else if id%5==3 {
        if tunnel(coarse,w,plot,-1.76,-1.78,1.58,0.49,0.13,0.59,false,id){covered=1;}
    }
    // Leave a narrow practical perimeter path and a wider rear access strip
    // for a rain barrel, produce crate and hose.
    let rows=[-1.76,-0.57,0.62,1.81];
    for (j,x) in rows.into_iter().enumerate() {
        if j<covered{continue}
        bed(coarse,w,plot,x,-1.46,1.59,j,(id+j)%3==0);
    }
    // Texture furrows follow the same plot axis as the raised soil geometry.
    let orient=if plot.f.z.abs()>plot.f.x.abs(){127}else{-127};
    for vertex in &mut coarse.0[first..]{if vertex.c[3]==50{vertex.n[3]=orient;}}
    let fine=b.here(origin,true);
    for (j,x) in rows.into_iter().enumerate() {
        if j<covered{continue}
        // Every plot mixes crops but the variety and row order change by lot.
        let kind=match id%4 {
            0=>[2,1,0,3][j],
            1=>[0,3,1,2][j],
            2=>[1,4,0,3][j],
            _=>[4,0,3,2][j],
        };
        crops(fine,w,plot,x,-1.46,1.59,j,kind,&mut rng);
    }
    // A small hose follows the dirt under its own weight.
    for i in 0..7 {
        let a=plot.at(w,2.24-(i as f32/7.*0.74),-1.87-0.07*(i as f32*0.9).sin(),0.052);
        let z=plot.at(w,2.24-((i+1)as f32/7.*0.74),-1.87-0.07*((i+1)as f32*0.9).sin(),0.052);
        fine.pipe(a,z,0.011,0.011,0x454b38,4);
    }
    barrel(fine,w,plot,2.03,-1.79,id);
    if covered==0 {
        crate_box(fine,plot,w,-1.78,-1.80,id);
    }else{
        crate_box(fine,plot,w,0.60,-1.84,id);
    }
}
