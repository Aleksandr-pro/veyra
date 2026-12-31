// Berezovka. Original, low-poly summer village architecture, divided into
// long-range silhouettes and near-detail tiles like the existing coastline.
use super::*;
#[path="russian_houses.rs"] mod russian_houses;
#[path="russian_garages.rs"] mod russian_garages;
#[path="russian_yards.rs"] mod russian_yards;
const WOOD: u32=37<<24;
const BIRCH: u32=38<<24;
const ROOF: u32=39<<24;
const CEMENT: u32=24<<24;
const STEEL:u32=0x788b94;
const WHITE:u32=0xe4e7d9;
fn deck(p:Vec3)->Vec3 { lift(p.xz(),road_y(p.xz())) }

// The asphalt is supplied by scenery's shared road strip. Unlike the old
// landform, there is a genuine channel and supported bridge underneath.
pub(super) fn bridge_segment(m:&mut Mesh,w:&mut World,p:Vec3,q:Vec3,a:Vec3,c:Vec3,i:usize) {
    let pt=|p:Vec3,a:Vec3,s:f32|deck(p+a*s);
    let cement=if p.x>850.{92<<24}else{CEMENT};
    let steel=if p.x>850.{(93<<24)|0x788b94}else{STEEL};
    let l=pt(p,a,-7.65); let r=pt(p,a,7.65);
    let ll=pt(q,c,-7.65); let rr=pt(q,c,7.65);
    m.quad(l-Y*0.95,ll-Y*0.95,rr-Y*0.95,r-Y*0.95,cement|0x9fa7a4);
    for s in [-1.,1.] {
        let u=pt(p,a,s*6.78);let v=pt(q,c,s*6.78);
        let e=pt(p,a,s*7.65);let f=pt(q,c,s*7.65);
        m.quad(u+Y*0.08,v+Y*0.08,f+Y*0.08,e+Y*0.08,cement|0xb8c0bc);
        m.quad(e+Y*0.08,f+Y*0.08,f-Y*0.95,e-Y*0.95,cement|0x8c9696);
        let rail=pt(p,a,s*7.07);let end=pt(q,c,s*7.07);
        m.beam(rail+Y*0.22,end+Y*0.22,0.37,0.44,cement|0xafb8b8);
        for h in [0.55,1.08] {
            m.beam(rail+Y*h,end+Y*h,0.13,0.11,steel);
        }
        m.block(rail+Y*0.65,vec3(0.12,1.3,0.12),steel);
        w.barrier(rail.xz(),end.xz(),0.22,Material::Rail);
        w.reserve(rail.xz(),0.22);
        // White lane edges, not the golden lines used on Costa Luce.
        let u=pt(p,a,s*6.02)+Y*0.052;let v=pt(q,c,s*6.02)+Y*0.052;
        m.quad(u-a*0.075,v-c*0.075,v+c*0.075,u+a*0.075,STRIPE|WHITE);
    }
    if i%3!=2 {
        m.quad(p-a*0.08+Y*0.058,q-c*0.08+Y*0.058,q+c*0.08+Y*0.058,p+a*0.08+Y*0.058,STRIPE|WHITE);
    }
}
fn bridge(b:&mut Builder,w:&mut World) {
    for x in [289.,322.,356.,390.,424.,458.,492.,525.] {
        let p=vec2(x,175.);
        let roof=road_y(p)-0.83;
        let m=b.here(lift(p,roof),false);
        for z in [-4.95,4.95] {
            let o=vec3(x,0.,175.+z);
            m.pipe(o-Y*6.5,o+Y*(roof-0.35),1.17,0.84,CEMENT|0x848e8d,10);
        }
        m.block(vec3(x,roof-0.35,175.),vec3(2.25,0.8,13.8),CEMENT|0xb1b9b6);
    }
    // Two pairs of tapering pylons with fan stays: recognizable silhouette.
    // Pylons and cables are outside the driving envelope, never above tyres.
    for x in [342.,449.] {
        let y=road_y(vec2(x,175.));
        let m=b.here(vec3(x,y,175.),false);
        for s in [-1.,1.] {
            let z=175.+s*9.3;
            let foot=vec3(x,-6.3,z);
            let joint=vec3(x,y+3.3,z);
            let top=vec3(x,y+25.,175.+s*7.9);
            m.pipe(foot,joint,1.62,1.23,CEMENT|0xb8c3c0,8);
            m.pipe(joint,top,1.23,0.61,CEMENT|0xc9d0ca,8);
            m.block(top,vec3(1.2,0.35,1.2),0x626e72);
            m.block(top+Y*0.3,vec3(0.18,0.2,0.18),HEAD|0xff422b);
            for (j,d) in [13.,24.,35.,47.].into_iter().enumerate() {
                for dir in [-1.,1.] {
                    let xx=x+d*dir;
                    let end=vec3(xx,road_y(vec2(xx,175.))+0.7,175.+s*7.6);
                    let begin=top-Y*(1.7+j as f32*1.85);
                    m.pipe(begin,end,0.075,0.063,0xd3dbda,5);
                }
            }
        }
        m.beam(vec3(x,y+21.,167.5),vec3(x,y+21.,182.5),0.85,1.25,CEMENT|0xb6c1c0);
    }
    for x in (290..526).step_by(23) {
        let y=road_y(vec2(x as f32,175.));
        let p=vec3(x as f32,y,182.2);
        let m=b.here(p,false);
        m.pipe(p,p+Y*6.1,0.09,0.05,0x536065,6);
        m.pipe(p+Y*6.1,p+Y*6.6-Z*1.6,0.055,0.04,0x536065,6);
        m.block(p+Y*6.6-Z*1.6,vec3(0.27,0.13,0.65),HEAD|0xffe3ad);
        w.lamps.push(p+Y*6.45-Z*1.6);
    }
}
fn window(m:&mut Mesh,c:Vec3,side:Vec3,front:Vec3,width:f32,h:f32,trim:u32) {
    m.obb(c,side*(width+0.24),Y*(h+0.30),front*0.17,trim);
    m.obb(c+front*0.105,side*width,Y*h,front*0.065,0x293e46);
    // Individual glass panes, mullions, sill and carved crown.
    for x in [-0.25,0.25] { for y in [-0.24,0.24] {
        m.obb(c+side*(width*x)+Y*(h*y)+front*0.145,
              side*(width*0.44),Y*(h*0.43),front*0.025,(52<<24)|0x759eaa);
    }}
    m.obb(c+front*0.175,side*0.085,Y*h,front*0.065,trim);
    m.obb(c+front*0.175,side*width,Y*0.08,front*0.065,trim);
    m.obb(c-Y*(h*0.5+0.11)+front*0.13,side*(width+0.37),Y*0.11,front*0.24,trim);
    let top=c+Y*(h*0.5+0.16)+front*0.10;
    m.tri(top-side*(width*0.55),top+side*(width*0.55),top+Y*0.25,trim);
    for j in -3..=3 {
        let p=top+side*(j as f32*width/8.);
        m.obb(p,side*0.09,Y*0.14,front*0.16,0xdfe6d9);
    }
}
fn roof(m:&mut Mesh,base:Vec3,side:Vec3,front:Vec3,hw:f32,hd:f32,rise:f32,color:u32) {
    let a=base-side*hw-front*hd;let d=base+side*hw-front*hd;
    let b=base-side*hw+front*hd;let c=base+side*hw+front*hd;
    let ridge1=base+Y*rise-front*hd;let ridge2=base+Y*rise+front*hd;
    m.quad(a,b,ridge2,ridge1,(47<<24)|color);
    m.quad(ridge1,ridge2,c,d,(47<<24)|color);
    m.beam(ridge1,ridge2,0.14,0.13,tint(color,1.24));
    for (u,v,r) in [(a,d,ridge1),(b,c,ridge2)] {
        m.tri(u,v,r,(46<<24)|0x987652);
        m.beam(u,r,0.12,0.13,WHITE);m.beam(v,r,0.12,0.13,WHITE);
    }
    m.beam(a,b,0.15,0.14,tint(color,0.65));
    m.beam(c,d,0.15,0.14,tint(color,0.65));
}
fn box_at(m:&mut Mesh,p:Vec3,side:Vec3,front:Vec3,w:f32,h:f32,d:f32,col:u32) {
    m.obb(p,side*w,Y*h,front*d,col);
}
fn building_ground(w:&World,p:Vec2,side:Vec3,front:Vec3,hw:f32,hd:f32)->f32 {
    [-1.,0.,1.].into_iter().flat_map(|a|[-1.,0.,1.].into_iter().map(move |z|w.ground(p+(side*hw*a+front*hd*z).xz()))).fold(-6.,f32::max)
}
fn wall_box(w:&mut World,p:Vec2,side:Vec3,front:Vec3,hw:f32,hd:f32) {
    w.walls(p,(side*hw).xz(),(front*hd).xz());
    w.reserve(p,(hw*hw+hd*hd).sqrt());
}
fn fence(m:&mut Mesh,w:&mut World,a:Vec2,b:Vec2,color:u32){
    let delta=b-a;let n=(delta.length()/0.32).ceil().max(1.) as usize;
    let axis=lift(delta.normalize(),0.);let normal=Y.cross(axis);
    let mut prev=lift(a,w.ground(a));
    let mut rng=Rng((a.x.abs()*191.+a.y.abs()*311.) as u32+1227);
    for i in 0..=n {
        let p=a+delta*i as f32/n as f32;let o=lift(p,w.ground(p));
        let post=i%8==0||i==n;let h=if post{1.47}else{rng.range(1.22,1.40)};
        let width=if post{0.13}else{rng.range(0.19,0.245)};
        let thickness=if post{0.14}else{0.058};
        let paint=(46<<24)|tint(color,rng.range(0.77,1.13));
        m.obb(o+Y*(h*0.5-0.06),axis*width,Y*(h-0.12),normal*thickness,paint);
        let crown=o+Y*(h-0.12);
        m.tri(crown-axis*width*0.5+normal*thickness*0.5,crown+axis*width*0.5+normal*thickness*0.5,o+Y*h+normal*thickness*0.5,paint);
        m.tri(crown+axis*width*0.5-normal*thickness*0.5,crown-axis*width*0.5-normal*thickness*0.5,o+Y*h-normal*thickness*0.5,paint);
        if post{m.obb(o+Y*h,axis*0.19,Y*0.095,normal*0.19,(47<<24)|0x6f7671);w.reserve(p,0.09);}
        if i>0 {for h in [0.34,0.96]{m.beam(prev+Y*h-normal*0.06,o+Y*h-normal*0.06,0.080,0.11,(46<<24)|tint(color,0.70));}}
        if !post&&(i%3==0){for h in [0.34,0.96] {m.obb(o+Y*h+normal*0.036,axis*0.025,Y*0.026,normal*0.016,0x726d5e);}}
        prev=o;
    }
    w.barrier(a,b,0.075,Material::Wood);
}
fn flowers(m:&mut Mesh,w:&World,center:Vec2,rng:&mut Rng) {
    for j in 0..16 {
        let p=center+vec2(rng.range(-1.62,1.62),rng.range(-0.61,0.61));
        let base=lift(p,w.ground(p));
        let h=rng.range(0.26,0.69);let top=base+Y*h+lift(forward(rng.range(0.,TAU)),0.)*0.045;
        m.pipe(base,top,0.009,0.005,(55<<24)|0x4e6d35,4);
        for k in 0..3 {
            let stem=base.lerp(top,0.23+0.17*k as f32);let dir=lift(forward(j as f32*1.7+k as f32*2.4),0.);
            let u=Y.cross(dir)*0.047;let end=stem+dir*rng.range(0.095,0.155)+Y*0.055;
            m.tri(stem,stem.lerp(end,0.52)+u,end,(55<<24)|0x5e8d3a);
            m.tri(stem,stem.lerp(end,0.52)-u,end,(55<<24)|0x80a24b);
        }
        let color=[0xe99a55,0xe6e2c1,0xd65c7c,0xe8bf45][(j/4)%4];
        let r=rng.range(0.050,0.086);
        let tilt=lift(forward(rng.range(0.,TAU)),0.)*0.3+Y;
        let normal=tilt.normalize();let u=normal.cross(Z).normalize();let v=normal.cross(u);
        for k in 0..6 {
            let a=k as f32*TAU/6.;let dir=u*a.cos()+v*a.sin();let side=normal.cross(dir);
            let mid=top+dir*r*0.68+normal*r*0.14;
            m.quad(top+dir*r*0.16,mid+side*r*0.27,top+dir*r+normal*r*0.21,mid-side*r*0.27,color);
        }
        m.pipe(top-normal*0.012,top+normal*0.02,r*0.24,r*0.21,0xa87335,6);
    }
}
fn gravel_path(b:&mut Builder,w:&mut World,a:Vec2,z:Vec2,width:f32) {
    let dir=(z-a).normalize_or_zero();let side=right(dir)*width*0.5;
    let count=(a.distance(z)/0.62).ceil().max(1.) as usize;
    for i in 0..count {
        let p=a.lerp(z,i as f32/count as f32);
        let q=a.lerp(z,(i+1) as f32/count as f32);
        let at=|p:Vec2|lift(p,w.terrain(p)+0.051);
        let m=b.here(at(p),true);
        m.quad(at(p-side),at(q-side),at(q+side),at(p+side),ROCK|0xb39d78);
        w.clear_grass(p,width*0.54);
    }
}
fn bench(m:&mut Mesh,w:&mut World,p:Vec2,side:Vec3,front:Vec3) {
    let o=lift(p,w.ground(p));let color=(46<<24)|0x917855;
    for s in [-1.,1.] {
        let foot=o+side*s*0.72;
        for d in [-1.,1.] {
            m.obb(foot+front*d*0.16+Y*0.24,side*0.11,Y*0.48,front*0.11,0x4b534f);
        }
        m.obb(foot-front*0.22+Y*0.55,side*0.09,Y*1.11,front*0.11,0x4b534f);
    }
    for z in [-0.17,0.,0.17]{m.obb(o+Y*0.48+front*z,side*1.8,Y*0.075,front*0.146,color);}
    for h in [0.70,0.87,1.01]{m.obb(o+Y*h-front*0.26,side*1.81,Y*0.12,front*0.07,color);}
    w.barrier(p-side.xz()*0.9,p+side.xz()*0.9,0.28,Material::Wood);
    w.clear_grass(p,0.95);
}
fn house(b:&mut Builder,w:&mut World,p:Vec2,id:usize,front:Vec3) {
    let side=Y.cross(front);
    let mut rng=Rng(7291+id as u32*193);
    let hw=rng.range(3.6,4.65);let hd=rng.range(3.5,4.6);
    let y=building_ground(w,p,side,front,hw+0.3,hd+0.3)+0.12;
    let h=rng.range(2.85,3.55);
    let color=[0x8d6447,0x608b75,0x8dafb4,0xc39762,0x78674c,0x7c928e,0x936d66][id%7];
    let trim=[0xe5e6d1,0xf1ecda,0xeee2c6,0x754a40,0xe1dfbf,0xd5e7dc,0xe7dfcc][id%7];
    let roofing=[0x76544c,0x586b61,0x6d7274,0x464e53,0x7b6051][id%5];
    let entry=russian_houses::build(b,w,p,id,front,hw,hd,h,color,trim,roofing,y);
    let gp=p+(side*5.6-front*7.15).xz();
    russian_garages::build(b,w,gp,side,front,id);
    // Front picket fence with open gate and individual planted flower beds.
    let f=p+(front*(hd+2.25)).xz(); let sx=side.xz();
    let m=b.here(lift(f,w.ground(f)),true);
    let fc=[0x719e9b,0x9c7b5c,0xc1c5ac,0x70844c][id%4];
    fence(m,w,f-sx*7.35,f-sx*1.55,fc);
    fence(m,w,f+sx*1.62,f+sx*7.35,fc);
    flowers(m,w,f-sx*3.6-front.xz()*0.95,&mut rng);
    flowers(m,w,f+sx*4.-front.xz()*0.95,&mut rng);
    if id%3==0 {
        let q=f+sx*5.5;
        let t=lift(q,w.ground(q));m.block(t+Y*0.62,vec3(0.10,1.25,0.10),WOOD|0x695849);
        m.block(t+Y*1.14,vec3(0.33,0.24,0.25),0x466376);
    }
    let from=f;let nearest=w.nearest(from);
    let edge=nearest.pos+(from-nearest.pos).normalize()*7.1;
    gravel_path(b,w,edge,from,1.7);
    if let Some(corner)=entry.corner {
        gravel_path(b,w,from,corner,1.18);
        gravel_path(b,w,corner,entry.approach,1.18);
    } else {gravel_path(b,w,from,entry.approach,1.40);}
    let bench_p=f+sx*4.4-front.xz()*1.35;
    let m=b.here(lift(bench_p,w.ground(bench_p)),true);
    bench(m,w,bench_p,side,front);
    let plot=if id%3==1 {p+(side*(-hw-2.70)+front*0.6).xz()}else{p+(side*-5.6-front*6.9).xz()};
    russian_yards::build(b,w,plot,side,front,id);
}
fn birch(b:&mut Builder,w:&mut World,p:Vec2,rng:&mut Rng) {
    let o=lift(p,w.ground(p)-0.10);let h=rng.range(7.8,12.8);
    let r=rng.range(0.13,0.25);let lean=lift(forward(rng.range(0.,TAU)),0.)*h*0.07;
    let tip=o+Y*h+lean;
    let m=b.here(o,false);
    m.pipe(o,o+Y*h*0.53+lean*0.4,r,r*0.61,BIRCH|0xe4e0cf,8);
    m.pipe(o+Y*h*0.53+lean*0.4,tip,r*0.61,0.038,BIRCH|0xe4e0cf,7);
    for j in 0..6 {
        let a=TAU*j as f32/6.+rng.range(-0.2,0.2);
        let start=o+Y*h*(0.42+0.053*j as f32)+lean*0.4;
        let end=start+lift(forward(a)*h*rng.range(0.15,0.27),h*rng.range(0.20,0.31));
        m.pipe(start,end,r*0.39,0.022,BIRCH|0xd9d8c7,5);
        // Same alpha-tested foliage atlas as base game; layered airy crowns.
        let col=(32<<24)|tint(0x66863a,rng.range(0.85,1.22));
        for angle in [a,a+TAU*0.25] {
            let x=lift(forward(angle)*h*0.20,0.);let y=Y*h*0.14;
            m.smooth([end-x-y,end+x-y,end+x+y,end-x+y],[-X-Y,X-Y,X+Y,-X+Y],col);
        }
    }
    w.post(p,r,Material::Wood);
}
// A tiny original 5x7 Cyrillic stencil, cut into the sign geometry.
fn lettering(m:&mut Mesh,text:&str,c:Vec3,u:Vec3,pixel:f32,col:u32){
    let n=text.chars().count() as f32;
    let left=c-u*pixel*(n*6.-1.)*0.5+Y*pixel*3.;
    for (i,ch) in text.chars().enumerate() {
        let rows:[u8;7]=match ch {
            'Б'=>[31,16,16,30,17,17,30],
            'Е'|'Ё'=>[31,16,16,30,16,16,31],
            'Р'=>[30,17,17,30,16,16,16],
            'З'=>[30,1,1,14,1,1,30],
            'О'=>[14,17,17,17,17,17,14],
            'В'=>[30,17,17,30,17,17,30],
            'К'=>[17,18,20,24,20,18,17],
            'А'=>[14,17,17,31,17,17,17],
            'М'=>[17,27,21,21,17,17,17],
            'Г'=>[31,16,16,16,16,16,16],
            'И'=>[17,17,19,21,25,17,17],
            'Н'=>[17,17,17,31,17,17,17],
            'Т'=>[31,4,4,4,4,4,4],
            'У'=>[17,17,10,4,4,8,16],
            'С'=>[15,16,16,16,16,16,15],
            _=>[0;7]
        };
        for (j,row) in rows.into_iter().enumerate(){for k in 0..5 {
            if row & (1<<(4-k))!=0 {
                let p=left+u*(6.*i as f32+k as f32)*pixel-Y*j as f32*pixel;
                m.quad(p-u*pixel*0.47-Y*pixel*0.47,p+u*pixel*0.47-Y*pixel*0.47,
                       p+u*pixel*0.47+Y*pixel*0.47,p-u*pixel*0.47+Y*pixel*0.47,col);
            }
        }}
    }
}
fn sign(m:&mut Mesh,w:&mut World,p:Vec2,side:Vec3,front:Vec3,color:u32) {
    let o=lift(p,w.ground(p));for s in [-1.,1.] {
        let foot=o+side*s*1.45;
        m.pipe(foot,foot+Y*2.65,0.065,0.065,0x667174,6);
        w.post(foot.xz(),0.065,Material::Post);
    }
    m.obb(o+Y*2.35,side*3.53,Y*0.76,front*0.10,color);
    m.obb(o+Y*2.35+front*0.06,side*3.35,Y*0.60,front*0.035,0xf1f0de);
    lettering(m,"БЕРЕЗОВКА",o+Y*2.35+front*0.084,side,0.052,0x273740);
}
fn utility(b:&mut Builder,w:&mut World) {
    // Poles and sagging wires along the main street, with transformers.
    let mut prev:Option<Vec3>=None;
    for x in (579..735).step_by(18) {
        let p=vec2(x as f32,186.);
        if w.road_distance(p)<8.8 { continue }
        let o=lift(p,w.ground(p));let top=o+Y*7.2;
        let m=b.here(o,false);
        m.pipe(o-Y*0.2,top,0.15,0.095,WOOD|0x85766b,7);
        m.block(top-Y*0.19,vec3(0.14,0.18,2.15),0x606c70);
        for s in [-1.,0.,1.] {let a=top+Z*s*0.78;
            m.pipe(a-Y*0.23,a+Y*0.02,0.095,0.07,0xb9b9ac,6);
        }
        if x%3==0 {
            m.block(o+Y*4.7,vec3(0.65,0.7,0.49),0x657474);
        }
        if let Some(last)=prev {
            for s in [-1.,0.,1.] {
                let mut a:Vec3=last+Z*s*0.78;
                for i in 1..=6 {
                    let t=i as f32/6.;
                    let q=last.lerp(top,t)+Z*s*0.78-Y*(t*(1.-t)*1.75);
                    m.pipe(a,q,0.018,0.018,0x343c3f,3);a=q;
                }
            }
        }
        prev=Some(top);w.post(p,0.15,Material::Wood);
    }
}
pub(super) fn build(b:&mut Builder,w:&mut World,houses:&mut Vec<Vec2>){
    bridge(b,w);
    // Curated lots: roadside facades, open gate gaps and enough space for yards.
    let mut id=0;
    for z in [149.,201.] {
        let front=if z<175.{Z}else{-Z};
        for x in [592.,617.,642.,667.,692.,717.] {
            if z<175. && x==717. {continue;}
            let p=vec2(x,z);
            if w.road_distance(p)>21. && w.ground(p)>3. && island_radius(p)<0.78 {
                house(b,w,p,id,front);houses.push(p);id+=1;
            }
        }
    }
    for (x,z,front) in [(584.,239.,-Z),(620.,239.,-Z),(658.,246.,-Z),(696.,227.,X),
                          (608.,105.,-Z),(643.,108.,-Z),(678.,108.,-Z),(712.,119.,-X)] {
        let p=vec2(x,z);
        if w.road_distance(p)>17. && w.ground(p)>3. && houses.iter().all(|q|q.distance(p)>23.) {
            house(b,w,p,id,front);houses.push(p);id+=1;
        }
    }
    #[cfg(feature="npc-test")]
    { w.pedestrian_homes=houses.iter().copied().filter(|p| p.x>550. && p.x<830.).collect(); }
    utility(b,w);
    let p=vec2(579.,188.);
    if w.road_distance(p)>9. {
        let y=w.ground(p);let o=lift(p,y);
        let m=b.here(o,false);
        // Open bus shelter, bench, painted metal and corrugated canopy.
        m.obb(o+Y*0.09,X*5.,Y*0.18,Z*2.2,CEMENT|0xa4a69b);
        m.obb(o+Y*1.43+Z*0.93,X*4.8,Y*2.7,Z*0.12,0x6e8d96);
        for s in [-1.,1.] {
            let foot=o+X*s*2.32;
            m.pipe(foot,foot+Y*2.82,0.085,0.07,0x586d78,6);w.post(foot.xz(),0.085,Material::Post);
            m.obb(foot+Y*1.5,X*0.09,Y*2.6,Z*1.8,(51<<24)|0x6b8285);
        }
        m.obb(o+Y*2.83,X*5.2,Y*0.16,Z*2.65,(47<<24)|0x356477);
        for z in [0.35,0.52,0.69]{m.block(o+Z*z+Y*0.55,vec3(3.6,0.09,0.13),(46<<24)|0xae906c);}
        lettering(m,"АВТОБУС",o+Y*2.52-Z*1.14,-X,0.07,0xe6e5d2);
        w.barrier(p+vec2(-2.4,0.93),p+vec2(2.4,0.93),0.07,Material::Post);
    }
    // A little general shop / brick garage row near the eastern junction.
    let p=vec2(717.,149.);let o=lift(p,w.ground(p)+0.25);
    if w.road_distance(p)>12. && houses.iter().all(|q|p.distance(*q)>15.) {
        let m=b.here(o,false);
        m.block(o-Y*0.43,vec3(11.,1.0,7.5),CEMENT|0x989a8b);
        m.block(o+Y*1.6,vec3(11.,3.2,7.5),(49<<24)|0xc3a481);
        roof(m,o+Y*3.2,X,Z,5.8,4.0,1.05,0x526e64);
        m.obb(o+Y*2.16+Z*4.45,X*7.9,Y*0.14,Z*1.3,(47<<24)|0x55796b);
        for x in [-3.72,3.72]{let p=o+X*x+Z*4.91;m.pipe(p,p+Y*2.15,0.045,0.045,(48<<24)|0x6e766b,7);w.post(p.xz(),0.05,Material::Post);}
        m.block(o+Z*3.82+Y*2.90,vec3(8.1,0.50,0.16),0x41665d);
        lettering(m,"МАГАЗИН",o+Z*3.92+Y*2.90,X,0.065,0xe8e5d0);
        for x in [-3.3,3.3] {window(m,o+X*x+Z*3.82+Y*1.48,X,Z,1.69,1.53,0xe4e3d3);}
        m.block(o+Z*3.82+Y*1.10,vec3(1.3,2.2,0.14),WOOD|0x455b53);
        m.block(o+Z*3.94+Y*1.46,vec3(0.9,0.85,0.04),(52<<24)|0xbf955e);
        m.block(o+Z*3.97+Y*0.95+X*0.49,vec3(0.09,0.08,0.06),0xc9b27d);
        m.block(o+Z*4.28+Y*0.19,vec3(8.,0.36,1.2),CEMENT|0xb0b0a8);
        wall_box(w,p,X,Z,5.5,3.75); houses.push(p);
        gravel_path(b,w,p+Vec2::Y*4.9,vec2(p.x,167.8),2.8);
    }
    let p=vec2(534.,224.);
    if w.road_distance(p)>10. && w.ground(p)>2. {
        let o=lift(p,w.ground(p));let m=b.here(o,false);
        m.pipe(o-Y*0.12,o+Y*0.67,0.93,0.93,CEMENT|0x9d9180,14);
        m.pipe(o+Y*0.67,o+Y*0.79,1.03,1.03,WOOD|0x73583b,14);
        for s in [-1.,1.] {
            m.pipe(o+X*s*0.99,o+X*s*0.99+Y*2.5,0.10,0.09,WOOD|0x795e42,7);
        }
        roof(m,o+Y*2.48,X,Z,1.39,1.28,0.73,0x53635f);
        m.pipe(o-X*1.06+Y*1.56,o+X*1.06+Y*1.56,0.11,0.11,WOOD|0x88714f,8);
        m.pipe(o+Y*1.56,o+Y*0.88,0.026,0.026,0x8f7856,5);
        m.pipe(o+X*1.06+Y*1.56,o+X*1.32+Y*1.56,0.035,0.035,(48<<24)|0x655c4f,6);
        m.pipe(o+X*1.32+Y*1.56,o+X*1.32+Y*1.26,0.035,0.035,(48<<24)|0x655c4f,6);
        m.pipe(o+X*1.32+Y*1.26,o+X*1.52+Y*1.26,0.045,0.045,(45<<24)|0x8b7655,7);
        let bucket=o+X*0.55+Y*0.83;
        m.pipe(bucket,bucket+Y*0.25,0.15,0.19,(48<<24)|0x89968f,10);
        w.post(p,1.05,Material::Wood);w.clear_grass(p,1.4);
    }
    let p=vec2(545.,186.);let m=b.here(lift(p,w.ground(p)),false);
    sign(m,w,p,Z,-X,0x527e95);
    // Birch groves and isolated garden trees. Controlled clearance from roofs,
    // roads, property fences, coast, and every previously placed collision.
    let mut rng=Rng(65183);
    for _ in 0..2100 {
        let p=ISLAND_CENTER+vec2(rng.range(-182.,208.),rng.range(-192.,192.));
        if island_radius(p)>0.86||w.ground(p)<2.2||w.plant_clearance(p,w.road_distance(p))<9.4
           ||houses.iter().any(|q|q.distance(p)<12.)
           ||w.is_cleared(p)||w.nearby(p).iter().any(|o|p.distance(o.center)<o.radius+3.1) {continue}
        if rng.next_f()<0.20 && (p.y<115.||p.y>250.) {
            flora::tree(b,w,p,4,&mut rng);
        }else{birch(b,w,p,&mut rng);}
    }
}
