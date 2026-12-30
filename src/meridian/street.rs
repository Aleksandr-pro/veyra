// Derive the kerbside furniture and blockers from a common deterministic layout.
// The coarser tier keeps only silhouettes. Collision is independent of visibility.
use super::*;
const IRON: u32 = (113 << 24) | 0x444e55;
const SILVER: u32 = (113 << 24) | 0xbec2bf;
const GLASS: u32 = (129 << 24) | 0x48616a;
const STONE: u32 = (112 << 24) | 0xbdbbb3;
const LINE: u32 = (128 << 24) | 0xe4e1cb;
const BULB: u32 = (119 << 24) | 0xffeac4;
const STRIP: u32 = (115 << 24) | 0x5de9ef;
const INK: u32 = 0x171e24;
const RUBBERIZED:u32=(134<<24)|0x252b30;
const WOOD:u32=(135<<24)|0x9a7049;
const SHELTER:u32=(SHELTER_GLASS as u32)<<24|0x789b9f;

struct Street<'a> {
    mesh: Option<&'a mut Mesh>,
    world: Option<&'a mut World>,
    close: bool,
}
pub(super) fn solids(s: &Site, w: &mut World) {
    Street {
        mesh: None,
        world: Some(w),
        close: true,
    }
    .build(s);
}
pub(super) fn dress(s: &Site, lod: u8, m: &mut Mesh) {
    if lod > 0 {
        Street {
            mesh: Some(m),
            world: None,
            close: lod == 2,
        }
        .build(s);
    }
}

// Half vectors, used for markings, mullions and grilles.
fn panel(m: &mut Mesh, p: Vec3, a: Vec3, b: Vec3, c: u32) {
    m.quad(p - a - b, p + a - b, p + a + b, p - a + b, c);
}

impl Street<'_> {
    fn post(&mut self, p: Vec3, r: f32, kind: Material) {
        if let Some(w) = &mut self.world {
            w.post(p.xz(), r, kind);
        }
    }
    fn walls(&mut self, p: Vec3, x: Vec3, z: Vec3) {
        if let Some(w) = &mut self.world {
            w.walls(p.xz(), x.xz(), z.xz());
        }
    }
    fn build(&mut self, s: &Site) {
        if matches!(s.district, District::Interchange) {
            return;
        }
        let parking = matches!(s.district, District::Parking);
        let o = lift(s.center, if parking { 6. } else { 6.18 });
        let mut rng = Rng(s.seed | 1);
        let coast = matches!(s.district, District::Port);
        let mut parked = 0;
        for k in 0..4 {
            let sign = if k < 2 { -1. } else { 1. };
            let (n, index, radius) = if k % 2 == 0 {
                (X * sign, s.i + i32::from(sign > 0.), 72.)
            } else {
                (Z * sign, s.j + i32::from(sign > 0.), 64.)
            };
            let t = Y.cross(n);
            let half = super::width(index);
            let edge = o + n * (radius - half);
            let h = if half > 8. { 9.2 } else { 7.5 };
            if parking {
                let extent = if n.x != 0. { 64. } else { 72. };
                let cross = if n.x != 0. { s.j } else { s.i };
                let low = extent - super::width(cross) - 0.25;
                let high = extent - super::width(cross + 1) - 0.25;
                // Raised planter edges, with two aligned 14 m driveway cuts.
                let along = if n.x != 0. { Z } else { X };
                for b in [-1., 1.] {
                    let end = if b < 0. { low } else { high };
                    let end = end - if n.x == 0. { 2.59 } else { 0. };
                    let start = if n.x == 0. { 0. } else { 7. };
                    let p = edge - n * 1.45 + along * (b * (start + end) * 0.5);
                    let arm = along * ((end - start) * 0.5);
                    self.walls(p, arm, n * 1.25);
                    if !self.close {
                        continue;
                    }
                    if let Some(m) = &mut self.mesh {
                        m.obb(p + Y * 0.12, arm * 2., Y * 0.24, n * 2.5, STONE);
                        panel(
                            m,
                            p + Y * 0.252,
                            arm * 0.993,
                            n * 1.05,
                            (126 << 24) | 0x6a803a,
                        );
                    }
                }
            }
            for d in [-30., 30.] {
                let p = edge - n * 1.47 + t * d;
                self.lamp(p, n, h, true);
            }
            // Marked parking bays occupy the outer lane of the boulevard.
            // Keep crossings and every through driveway clear.
            if n.x != 0. && index == 0 && !parking && !coast {
                let curb = lift(edge.xz(), 6.) + n * 1.72;
                for slot in -2i32..=2 {
                    let seed = s.seed.rotate_left((slot + 3) as u32 * 5);
                    if seed % 5 >= 3 {
                        continue;
                    }
                    let at = curb + Z * (13.2 * slot as f32 + 2.);
                    self.walls(at, X * 0.93, Z * 2.23);
                    if let Some(m) = &mut self.mesh {
                        vehicle(m, at, n.x, seed as usize, self.close);
                        if self.close {
                            for side in [-1., 1.] {
                                panel(
                                    m,
                                    at + Y * 0.022 + Z * (side * 3.26),
                                    X * 1.14,
                                    Z * 0.056,
                                    LINE,
                                );
                            }
                        }
                    }
                }
            }
            if !coast {
                for d in [-16., 16.] {
                    let p = edge - n * if parking { 1.54 } else { 2.42 } + t * d;
                    self.tree(
                        p + Y * if parking { 0.25 } else { 0. },
                        rng.range(6., 10.),
                        rng.range(0., TAU),
                        !parking,
                    );
                }
            }
            if parking {
                if self.close && n.x != 0. {
                    let p = edge - n * 1.47 + t * 8.;
                    self.post(p, 0.09, Material::Post);
                    if let Some(m) = &mut self.mesh {
                        m.pipe(p, p + Y * 3., 0.068, 0.049, IRON, 4);
                        let top = p + Y * 2.55;
                        m.obb(top, t * 0.93, Y * 0.96, n * 0.13, 0x1459a7);
                        let face = top + n * 0.074;
                        panel(m, face - t * 0.15, t * 0.049, Y * 0.32, LINE);
                        for dy in [0.273, -0.029] {
                            panel(m, face + Y * dy, t * 0.155, Y * 0.047, LINE);
                        }
                        panel(m, face + t * 0.158 + Y * 0.12, t * 0.047, Y * 0.19, LINE);
                    }
                }
            } else if (k == 1 || k == 2)
                && (s.seed % 3 == 0 || matches!(s.district, District::Retail))
            {
                self.shelter(edge - n * 2.45, n, t);
            } else if self.close {
                self.bench(edge - n * 2.62 + t * 4., n, t);
                if let Some(m) = &mut self.mesh {
                    let p = edge - n * 0.62 - t * 7. + Y * 0.009;
                    panel(m, p, n * 0.30, t * 0.58, INK);
                    for i in -6..=6 {
                        panel(
                            m,
                            p + t * (i as f32 * 0.081) + Y * 0.008,
                            n * 0.298,
                            t * 0.016,
                            IRON,
                        );
                    }
                    let q = edge - n * 2.5 + t * 6.;
                    m.pipe(q+Y*0.016,q+Y*0.72,0.205,0.24,IRON,12);
                    m.pipe(q+Y*0.72,q+Y*0.80,0.254,0.254,SILVER,12);
                    m.pipe(q+Y*0.80,q+Y*0.85,0.254,0.235,RUBBERIZED,12);
                    panel(m,q+Y*0.854,X*0.13,Z*0.10,INK);
                    for j in 0..10{
                        let a=j as f32*TAU/10.;
                        let v=(X*a.cos()+Z*a.sin())*0.228;
                        m.pipe(q+v+Y*0.12,q+v*1.055+Y*0.69,0.011,0.011,IRON,4);
                    }
                }
            }
            if parking {
                // Cars face either the centre aisle or an outer manoeuvring lane.
                let row = [-31., -14., 14., 31.][k];
                let dir = if k == 0 || k == 2 { -1. } else { 1. };
                let base = o + Z * row;
                if self.close {
                    if let Some(m) = &mut self.mesh {
                        for i in -15..=15 {
                            panel(
                                m,
                                base + X * (i as f32 * 3.12) + Y * 0.015,
                                X * 0.05,
                                Z * 2.8,
                                LINE,
                            );
                        }
                        panel(
                            m,
                            base - Z * (dir * 2.8) + Y * 0.014,
                            X * 46.83,
                            Z * 0.053,
                            LINE,
                        );
                    }
                }
                for i in -15..15 {
                    let chance = rng.next_f();
                    let id = (rng.next_f() * 256.) as usize;
                    if chance < 0.133 && parked < 16 {
                        let p = base + X * ((i as f32 + 0.5) * 3.12);
                        let dir = if id % 4 == 1 { -dir } else { dir };
                        self.walls(p, X * 0.9, Z * 2.23);
                        if let Some(m) = &mut self.mesh {
                            vehicle(m, p, dir, id, self.close);
                        }
                        parked += 1;
                    }
                }
            }
        }
        for sx in [-1., 1.] {
            for sz in [-1., 1.] {
                let dx = super::width(s.i + i32::from(sx > 0.));
                let dz = super::width(s.j + i32::from(sz > 0.));
                let p = o + X * (sx * (72. - dx - 1.38)) + Z * (sz * (64. - dz - 1.38));
                // One far-side signal head for each approach, right-hand traffic.
                if sx * sz < 0. {
                    self.signal(p, Z * sz, X * sx, dx, 120);
                } else {
                    self.signal(p, X * sx, Z * sz, dz, 123);
                }
            }
        }
        if matches!(s.district, District::Park) {
            self.park(o, &mut rng);
        }
    }
    fn signal(&mut self, p: Vec3, n: Vec3, t: Vec3, half: f32, base: u32) {
        self.post(p, 0.128, Material::Post);
        let Some(m)=&mut self.mesh else{return};
        let pole=p+Y*6.55;
        let arm=pole+t*(1.38+half*0.49);
        let q=arm-Y*0.66;
        // A tapered galvanized mast, base flange, bolted access panel
        // and separate horizontal cantilever. Preserve exact lamp positions.
        let sides=if self.close{12}else{5};
        if self.close {
            m.pipe(p+Y*0.025,pole,0.132,0.086,IRON,sides);
            m.pipe(p+Y*0.018,p+Y*0.105,0.178,0.156,IRON,sides);
            m.pipe(pole,arm+t*0.19,0.085,0.060,IRON,sides);
        }else{
            panel(m,p+Y*3.27,t*0.114,Y*3.27,IRON);
            panel(m,p+Y*3.27,n*0.114,Y*3.27,IRON);
            panel(m,(pole+arm)*0.5,(arm-pole)*0.52,Y*0.074,IRON);
        }
        if self.close{
            m.pipe(pole-Y*0.44,pole+t*0.48,0.035,0.032,IRON,6);
            panel(m,p+Y*1.01-n*0.128,t*0.075,Y*0.18,SILVER);
            // Rear mounting brackets, cable gland and junction seams.
            for y in [-0.43,0.43]{
                m.obb(q-n*0.18+Y*y,t*0.24,Y*0.065,n*0.17,IRON);
            }
            for angle in [0.,TAU/4.,TAU/2.,TAU*0.75]{
                let v=(t*angle.cos()+n*angle.sin())*0.139;
                m.pipe(p+v+Y*0.106,p+v+Y*0.136,0.021,0.021,SILVER,6);
            }
        }
        m.obb(q,t*0.47,n*0.27,Y*1.39,RUBBERIZED);
        let count=if self.close{12}else{6};
        for (i,rgb) in [0xff2518,0xffb822,0x35f37a].into_iter().enumerate(){
            let face=q+n*0.143+Y*(0.437-0.437*i as f32);
            let paint=((base+i as u32)<<24)|rgb;
            // Real convex lens with inner and outer annular bezel.
            let ring=|j:u32,r:f32|{let a=TAU*j as f32/count as f32; (t*a.cos()+Y*a.sin())*r};
            for j in 0..count{
                let a=face+n*0.058+ring(j,0.167);
                let b=face+n*0.058+ring(j+1,0.167);
                let crown=face+n*0.081;
                if self.close{
                    // Outer ring and beveled front without hidden end caps.
                    let o0=face+n*0.041+ring(j,0.202);
                    let o1=face+n*0.041+ring(j+1,0.202);
                    m.quad(o0,o1,b,a,RUBBERIZED);
                }
                m.tri(crown,a,b,paint);
                if self.close{
                    // Hood spans only upper arc; open lower half drains rain.
                    let a0=TAU*j as f32/count as f32;
                    let a1=TAU*(j+1)as f32/count as f32;
                    if a0.sin()>=-0.18&&a1.sin()>=-0.18{
                        let x=face+n*0.04+ring(j,0.202);
                        let z=face+n*0.04+ring(j+1,0.202);
                        let extension=0.12+0.14*a0.sin().max(0.);
                        let extension2=0.12+0.14*a1.sin().max(0.);
                        m.quad(x,z,z+n*extension2,x+n*extension,RUBBERIZED);
                        m.quad(x-n*0.001+ring(j,0.011),x+n*extension+ring(j,0.011),z+n*extension2+ring(j+1,0.011),z+ring(j+1,0.011),RUBBERIZED);
                    }
                }
            }
        }
        if self.close{
            // Pedestrian push-button mounted on the same mast.
            let button=p+Y*1.12+n*0.17;
            m.obb(button,t*0.24,Y*0.31,n*0.13,RUBBERIZED);
            m.pipe(button+n*0.07,button+n*0.105,0.047,0.047,SILVER,10);
        }
    }
    fn lamp(&mut self,p:Vec3,n:Vec3,h:f32,active:bool){
        let top=p+Y*h;
        let lens=top+n*2.63+Y*0.61;
        self.post(p,0.147,Material::Post);
        if active{if let Some(w)=&mut self.world{w.lamps.push(lens);}}
        let Some(m)=&mut self.mesh else{return};
        let t=Y.cross(n);
        if !self.close{
            panel(m,p+Y*(0.5*h),t*0.108,Y*(0.5*h),IRON);
            panel(m,(top+lens)*0.5+n*0.14,(lens-top)*0.55,Y*0.098,BULB);
            return;
        }
        m.pipe(p+Y*0.05,top,0.142,0.064,IRON,12);
        m.pipe(p+Y*0.018,p+Y*0.115,0.21,0.169,IRON,12);
        for a in [0.,TAU/4.,TAU/2.,TAU*0.75]{
            let v=(t*a.cos()+n*a.sin())*0.171;
            m.pipe(p+v+Y*0.116,p+v+Y*0.157,0.026,0.025,SILVER,6);
        }
        panel(m,p+Y*1.09-n*0.138,t*0.093,Y*0.22,SILVER);
        // Short swept neck, a four-segment curve not a squared beam.
        let points=[top-Y*0.17,top+n*0.28+Y*0.23,top+n*0.82+Y*0.46,top+n*1.56+Y*0.58,lens-n*0.44];
        for j in 0..points.len()-1{m.pipe(points[j],points[j+1],0.066-j as f32*0.005,0.061-j as f32*0.005,IRON,10);}
        // Chamfered cast-aluminium luminaire housing, sealed glass underside.
        let a=lens+n*0.48;let b=lens-n*0.52;
        let rings=[(a,0.13,0.056),(lens+n*0.24,0.235,0.09),(lens-n*0.34,0.226,0.078),(b,0.11,0.047)];
        for pair in rings.windows(2){
            let (p0,w0,h0)=pair[0];let(p1,w1,h1)=pair[1];
            let r0=[p0+t*w0+Y*h0,p0-t*w0+Y*h0,p0-t*w0-Y*h0,p0+t*w0-Y*h0];
            let r1=[p1+t*w1+Y*h1,p1-t*w1+Y*h1,p1-t*w1-Y*h1,p1+t*w1-Y*h1];
            for i in 0..4{m.quad(r0[i],r1[i],r1[(i+1)%4],r0[(i+1)%4],SILVER);}
        }
        m.obb(lens-Y*0.045,t*0.398,n*0.86,Y*0.058,RUBBERIZED);
        for r in [-1.,1.]{
            panel(m,lens-Y*0.078+t*r*0.102,t*0.088,n*0.396,BULB);
        }
        for j in -3..=3{
            m.obb(lens+Y*0.096+n*(j as f32*0.082),t*0.34,n*0.022,Y*0.034,IRON);
        }
    }
    fn tree(&mut self, p: Vec3, h: f32, phase: f32, grate: bool) {
        self.post(p, 0.18, Material::Wood);
        let Some(m) = &mut self.mesh else { return };
        if self.close {
            m.pipe(p, p + Y * (h * 0.71), 0.19, 0.066, (36 << 24) | 0x694931, 4);
            if grate {
                panel(m, p + Y * 0.01, X * 0.825, Z * 0.825, IRON);
                panel(m, p + Y * 0.016, X * 0.647, Z * 0.647, 0x503f2d);
            }
        } else {
            panel(m, p + Y * (h * 0.31), X * 0.19, Y * (h * 0.31), INK);
        }
        let gold = phase > 5.72;
        for i in 0..if self.close { 3 } else { 1 } {
            let theta = phase + i as f32 * 2.47;
            let side = lift(forward(theta), 0.);
            let at = if i == 0 {
                p + Y * (h * 0.73)
            } else {
                p + side * ((0.174 + 0.04 * phase.sin()) * h)
                    + Y * (h * (0.626 + 0.058 * theta.cos()))
            };
            if i != 0 && self.close {
                m.pipe(p + Y * h * 0.33, at, 0.084, 0.032, (36 << 24) | 0x5d4833, 4);
            }
            let c = tint(
                ([32, 33, 35, 32][(phase * 0.63) as usize] << 24)
                    | if gold { 0xb68232 } else { 0x598334 },
                0.966 - i as f32 * 0.094,
            );
            let r = h * if self.close { 0.238 } else { 0.305 };
            for axis in [side, Y.cross(side)] {
                let u = axis * r;
                let v = Y * (h * 0.295) + Y.cross(axis) * 0.37;
                m.smooth(
                    [at - u - v, at + u - v, at + u + v, at - u + v],
                    [-axis - Y, axis - Y, axis + Y, -axis + Y],
                    c,
                );
            }
        }
    }
    fn bench(&mut self,p:Vec3,n:Vec3,t:Vec3){
        self.walls(p,t*1.35,n*0.28);
        let Some(m)=&mut self.mesh else{return};
        for b in [-1.,1.]{
            let q=p+t*b;
            m.obb(q+Y*0.21,t*0.085,Y*0.42,n*0.50,IRON);
            m.pipe(q-n*0.22+Y*0.05,q-n*0.28+Y*0.91,0.034,0.034,IRON,6);
            m.pipe(q+n*0.21+Y*0.47,q+n*0.21+Y*0.68,0.033,0.033,IRON,6);
            m.pipe(q+n*0.21+Y*0.68,q-n*0.24+Y*0.69,0.033,0.033,IRON,6);
        }
        for j in -2..=2{
            m.obb(p+Y*0.445+n*j as f32*0.108,t*2.69,Y*0.068,n*0.097,WOOD);
        }
        for j in 0..3{
            m.obb(p+Y*(0.59+j as f32*0.103)-n*(0.245+j as f32*0.017),t*2.69,Y*0.091,n*0.058,WOOD);
        }
    }
    fn shelter(&mut self,p:Vec3,n:Vec3,t:Vec3){
        self.walls(p,t*3.77,n*1.16);
        let Some(m)=&mut self.mesh else{return};
        let top=p+Y*3.22;
        // Slim aluminium canopy with real drip edge, soffit and fascia.
        m.obb(top,t*7.74,n*2.43,Y*0.14,IRON);
        m.obb(top+Y*0.095,t*7.65,n*2.32,Y*0.07,SILVER);
        m.obb(top+n*1.19,t*7.74,Y*0.18,n*0.065,IRON);
        panel(m,top+n*1.23,t*3.75,Y*0.043,STRIP);
        let back=p-n*1.07;
        for j in -2..=2{
            let at=back+t*(j as f32*1.79);
            m.obb(at+Y*1.57,n*0.088,t*0.098,Y*3.15,SILVER);
            if self.close{
                m.obb(at+Y*0.045,n*0.22,t*0.19,Y*0.09,IRON);
            }
            if j<2{
                let panel_center=at+t*0.895+Y*1.64;
                panel(m,panel_center,t*0.839,Y*1.37,SHELTER);
            }
        }
        m.obb(back+Y*0.24,t*7.18,Y*0.09,n*0.09,SILVER);
        m.obb(back+Y*3.035,t*7.18,Y*0.08,n*0.09,SILVER);
        for side in [-1.,1.]{
            let end=p+t*3.58*side;
            m.obb(end+n*1.055+Y*1.57,n*0.094,t*0.11,Y*3.14,SILVER);
            panel(m,end+Y*1.64,n*0.99,Y*1.37,SHELTER);
            m.obb(end+Y*0.25,n*2.13,t*0.086,Y*0.085,SILVER);
            m.obb(end+Y*3.035,n*2.13,t*0.086,Y*0.085,SILVER);
        }
        panel(m,top-Y*0.079,t*3.36,n*0.055,BULB);
        let sign=back+t*2.60+Y*1.66+n*0.074;
        m.obb(sign,t*1.38,Y*2.54,n*0.12,IRON);
        // Both faces of the timetable are printed. Offset beyond the
        // aluminium case by 3 cm to remain unambiguous at oblique camera
        // angles and at the large world coordinates.
        sign_panel(m,sign+n*0.09,t*0.64,Y*1.20,12);
        sign_panel(m,sign-n*0.09,-t*0.64,Y*1.20,12);
        let flag=top+t*3.44+Y*0.39+n*0.93;
        m.obb(flag,t*0.71,Y*0.71,n*0.11,IRON);
        sign_panel(m,flag+n*0.083,t*0.325,Y*0.325,13);
        sign_panel(m,flag-n*0.083,-t*0.325,Y*0.325,13);
        if self.close{
            // Safety stripes and support brackets on transparent panes.
            for j in -2..2{
                let q=back+t*(j as f32*1.79+0.895)+Y*1.1+n*0.018;
                for k in -5..=5{panel(m,q+t*k as f32*0.142,t*0.039,Y*0.038,LINE);}
            }
            self.bench(p-t*0.75-n*0.52,n,t);
        }
    }
    fn park(&mut self, p: Vec3, rng: &mut Rng) {
        for a in [-1., 1.] {
            for b in [-1., 1.] {
                let q = p + X * (28. * a) + Z * (24. * b);
                if let Some(m) = &mut self.mesh {
                    panel(m, q + Y * 0.016, X * 23., Z * 19., (126 << 24) | 0x53803c);
                }
                for i in 0..4 {
                    for j in 0..3 {
                        let v = q
                            + X * (i as f32 * 10. - 15. + rng.range(-2., 2.))
                            + Z * (j as f32 * 12. - 12. + rng.range(-2.4, 2.4));
                        let h = rng.range(7., 15.);
                        let phase = rng.range(0., TAU);
                        if self.close || (i + j) % 3 == 0 {
                            self.tree(v + Y * 0.016, h, phase, false);
                        }
                    }
                }
                if self.close {
                    self.bench(p + X * (16. * a) + Z * (4.13 * b), -Z * b, X);
                }
            }
        }
        self.post(p, 4.31, Material::Masonry);
        if let Some(m) = &mut self.mesh {
            m.pipe(
                p,
                p + Y * 0.49,
                4.32,
                4.10,
                STONE,
                if self.close { 20 } else { 8 },
            );
            if self.close {
                // Curved steel fins around the illuminated centrepiece.
                for i in 0..10 {
                    let a = i as f32 * TAU / 10.;
                    let foot = p + lift(forward(a) * 2.5, 0.42);
                    let tip = p + lift(forward(a + 1.6) * 3.56, 6.7 + 2.45 * a.sin());
                    m.beam(foot, tip, 0.58, 0.51, SILVER);
                    panel(
                        m,
                        (foot + tip) * 0.5 + Y * 0.283,
                        (tip - foot) * 0.5,
                        (tip - foot).cross(Y).normalize() * 0.11,
                        STRIP,
                    );
                }
            }
        }
    }
}

// Parked saloons, wagons and crossovers share a swept body construction.
// Low tier omits glazing joints, wheels and the lamps.
pub(super) fn vehicle(m: &mut Mesh, p: Vec3, dir: f32, id: usize, close: bool) {
    let paint = (4 << 24)
        | [
            0x294458, 0x802817, 0xc0bbb1, 0xd3cfbf, 0x34363a, 0x527486, 0x202932, 0xac6715,
        ][id % 8];
    let (height, tail, front) = match (id / 8) % 3 {
        0 => (1.42, -1.04, 0.61),
        1 => (1.59, -1.65, 0.67),
        _ => (1.81, -1.58, 0.72),
    };
    let f = Z * dir;
    let belt = height * 0.595;
    if !close {
        panel(
            m,
            p + Y * (0.56 * height),
            X * 0.945,
            Y * (0.44 * height),
            paint,
        );
        panel(
            m,
            p + Y * (0.56 * height),
            Z * 2.23,
            Y * (0.44 * height),
            paint,
        );
        panel(m, p + Y * (0.91 * height), X * 0.84, Z * 1.24, paint);
        return;
    }
    let body = |x: f32, y: f32, z: f32| p + X * x + Y * y + f * z;
    let slices = [
        (-2.23, 0.886, belt - 0.10),
        (-1.86, 0.94, belt),
        (1.4, 0.93, belt),
        (2.23, 0.853, belt - 0.21),
    ];
    for pair in slices.windows(2) {
        let (a, w, h) = pair[0];
        let (b, v, k) = pair[1];
        m.quad(
            body(-w, h, a),
            body(w, h, a),
            body(v, k, b),
            body(-v, k, b),
            paint,
        );
        for s in [-1., 1.] {
            m.quad(
                body(s * w, h, a),
                body(s * v, k, b),
                body(s * v, 0.205, b),
                body(s * w, 0.205, a),
                paint,
            );
        }
    }
    panel(m, body(0., 0.015, 0.), X * 0.987, Z * 2.309, 0x24262a);
    panel(
        m,
        body(0., height, 0.5 * (tail + front)),
        X * 0.727,
        f * (0.5 * (front - tail)),
        paint,
    );
    for s in [-1., 1.] {
        let (zr, zb) = if s < 0. { (tail, -1.84) } else { (front, 1.32) };
        m.quad(
            body(-0.881, belt, zb),
            body(0.881, belt, zb),
            body(0.727, height, zr),
            body(-0.727, height, zr),
            GLASS,
        );
        let q = body(0., 0.206, 2.23 * s);
        let h = belt - if s < 0. { 0.306 } else { 0.416 };
        panel(
            m,
            q + Y * h * 0.5,
            X * if s < 0. { 0.886 } else { 0.853 },
            Y * (h * 0.5),
            paint,
        );
        let trim = q + f * s * 0.018;
        panel(m, trim + Y * 0.161, X * 0.482, Y * 0.125, INK);
        panel(
            m,
            trim + f * s * 0.012 + Y * 0.185,
            X * 0.248,
            Y * 0.066,
            LINE,
        );
        for side in [-1., 1.] {
            panel(
                m,
                trim + X * (0.62 * side) + Y * (h - 0.092),
                X * 0.195,
                Y * 0.072,
                if s < 0. {
                    (119 << 24) | 0xff2010
                } else {
                    (119 << 24) | 0xe7f0ff
                },
            );
        }
        m.quad(
            body(0.881 * s, belt, -1.84),
            body(0.881 * s, belt, 1.32),
            body(0.727 * s, height, front),
            body(0.727 * s, height, tail),
            GLASS,
        );
        for (zb, zr) in [(-1.84, tail), (-0.29, -0.29), (1.32, front)] {
            let a = body(0.89 * s, belt, zb);
            let b = body(0.736 * s, height, zr);
            panel(m, (a + b) * 0.5, (a - b) * 0.5, f * 0.067, paint);
        }
        for z in [-1.38, 1.40] {
            let center = body(s * 0.951, 0.35, z);
            for j in 0..10 {
                let wheel = |i: i32| {
                    let (a, b) = (TAU * i as f32 / 10.).sin_cos();
                    Y * b + Z * a
                };
                for (p, r, col) in [(center, 0.35, INK), (center + X * s * 0.009, 0.226, SILVER)] {
                    m.tri(p, p + wheel(j) * r, p + wheel(j + 1) * r, col);
                }
            }
        }
    }
}
