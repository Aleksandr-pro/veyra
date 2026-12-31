//! Visual-only waterfront equipment. All members share existing deck edges;
//! road limits, vehicle physics, berth layout and island collision are unchanged.
//! The mesh is sector-owned and follows the existing three LOD tiers.
use super::*;
const CONCRETE:u32=190<<24;
const ELASTOMER:u32=191<<24;
const TIMBER:u32=192<<24;
const LINE:u32=193<<24;
const GALV:u32=(186<<24)|0x9ba6a8;
const STEEL:u32=(186<<24)|0x39464b;
const PAINT:u32=185<<24;
const YELLOW:u32=PAINT|0xe3aa32;
const DARK:u32=PAINT|0x303b40;
const RUBBER:u32=ELASTOMER|0x22282b;
const HAZARD:u32=188<<24;
const DECK:u32=CONCRETE|0xb2b2a7;
const ROPE:u32=LINE|0xc3b08d;
const GRATE:u32=(189<<24)|0x7a8281;

fn face(m:&mut Mesh,p:[Vec3;4],normal:Vec3,c:u32){
    if (p[1]-p[0]).cross(p[3]-p[0]).dot(normal)>=0.{m.quad(p[0],p[1],p[2],p[3],c)}
    else{m.quad(p[3],p[2],p[1],p[0],c)}
}
// Rectangular members with a genuinely perpendicular section, including
// vertical rails and inclined ramp trusses.
fn bar(m:&mut Mesh,a:Vec3,b:Vec3,w:f32,h:f32,c:u32){
    let axis=(b-a).normalize_or_zero();
    if axis.length_squared()<0.5{return}
    let side=axis.cross(if axis.y.abs()>0.94{X}else{Y}).normalize();
    let normal=axis.cross(side).normalize();
    m.obb((a+b)*0.5,side*w,normal*h,b-a,c);
}
fn plate(m:&mut Mesh,p:Vec3,t:Vec3,n:Vec3,w:f32,h:f32,d:f32,col:u32){
    // Choose a right-handed horizontal pair for outward box normals.
    let t=if t.cross(Y).dot(n)>0.{t}else{-t};
    m.obb(p,t*w,Y*h,n*d,col);
}
fn bolt(m:&mut Mesh,p:Vec3,dir:Vec3,r:f32){
    m.pipe(p-dir*0.014,p+dir*0.025,r,r*0.90,GALV,6);
}

// Weathered vertical wall and its thick, chamfer-like coping course.
// Exact deck edge is never moved. The water-facing normal is correct on
// all four shore orientations, including the diagonal corner transitions.
pub(super) fn wall(m:&mut Mesh,a:Vec3,b:Vec3,out:Vec3,lod:u8,port:bool){
    let t=(b-a).normalize();
    let mut n=Y.cross(t);if n.dot(out)<0.{n=-n;}
    face(m,[a-Y*8.,b-Y*8.,b,a],n,CONCRETE|0xa8a79e);
    let lip=n*0.12;
    let ae=a+t*0.012;let be=b-t*0.012;
    // Taper the width at each joint so the two adjoining copings cannot
    // form overlapping coplanar faces on the diagonal quay approaches.
    let width=|d:f32|if d<0.04{0.08}else{0.225};
    let l=ae.distance(be);
    let rings=[0.,0.29,l-0.29,l].map(|d|{
        let w=width(d.min(l-d));let p=ae+t*d+lip;
        [p-n*w+Y*0.01,p+n*w+Y*0.01,p+n*w-Y*0.29,p-n*w-Y*0.29]
    });
    for k in 0..3{for i in 0..4{let j=(i+1)%4;let normal=[Y,n,-Y,-n][i];
        face(m,[rings[k][i],rings[k+1][i],rings[k+1][j],rings[k][j]],normal,DECK);
    }}
    if lod==0{return}
    bar(m,a+t*0.10+n*0.21-Y*0.43,b-t*0.10+n*0.21-Y*0.43,0.13,0.11,CONCRETE|0x8d9088);
    if !port {
        // Existing promenade accent, shielded beneath the real coping.
        bar(m,a+t*0.10+n*0.26-Y*0.42,b-t*0.10+n*0.26-Y*0.42,0.055,0.045,(119<<24)|0x6fe7ff);
    }
    if lod==2 {
        // Separate cast coping units with filtered dark expansion joints.
        let count=(a.distance(b)/4.6).ceil().max(1.)as usize;
        for k in 1..count{
            let p=a.lerp(b,k as f32/count as f32)+n*0.116;
            face(m,[p-t*0.018+Y*0.019-n*0.19,p+t*0.018+Y*0.019-n*0.19,
                    p+t*0.018+Y*0.019+n*0.23,p-t*0.018+Y*0.019+n*0.23],Y,CONCRETE|0x626963);
            // On the projecting face rather than a coplanar decal.
            let p=p+n*0.239;
            face(m,[p-t*0.018-Y*0.274,p+t*0.018-Y*0.274,p+t*0.018+Y*0.013,p-t*0.018+Y*0.013],n,CONCRETE|0x666b64);
        }
    }
}
pub(super) fn guard(m:&mut Mesh,a:Vec3,b:Vec3,n:Vec3,lod:u8,port:bool){
    let t=(b-a).normalize();
    let steel=if port{PAINT|0x546369}else{PAINT|0x60747a};
    // Preserve the full existing continuous vehicle barrier silhouette.
    plate(m,(a+b)*0.5+Y*0.29,t,n,a.distance(b),0.58,0.35,DECK);
    if lod==0{return}
    for h in [0.76,1.07] {
        bar(m,a+Y*h,b+Y*h,if h>0.9{0.12}else{0.078},if h>0.9{0.09}else{0.064},steel);
    }
    let count=(a.distance(b)/if lod==2{2.8}else{4.}).ceil()as usize;
    for i in 0..count {
        let p=a.lerp(b,(i as f32+0.5)/count as f32);
        // 0.62 m concrete base, installed plate and two-rail steel stanchion.
        if lod==2 {
            plate(m,p+Y*0.615,t,n,0.24,0.07,0.25,GALV);
            plate(m,p+Y*0.827,t,n,0.109,0.40,0.123,steel);
            plate(m,p+Y*1.059,t,n,0.142,0.064,0.143,GALV);
            if i%2==0{
                let c=if port{YELLOW}else{(119<<24)|0xffdfaf};
                let v=p+Y*0.43-n*0.181;
                face(m,[v-t*0.205-Y*0.044,v+t*0.205-Y*0.044,v+t*0.205+Y*0.044,v-t*0.205+Y*0.044],-n,c);
            }
        }else{
            face(m,[p-t*0.065+Y*0.59,p+t*0.065+Y*0.59,p+t*0.065+Y*1.1,p-t*0.065+Y*1.1],-n,steel);
        }
    }
}
// A smooth, welded/cast flared head with no stacked coplanar cylinder caps.
// Rings define the visible foot, stem, waist and broad top of a T-head bollard.
fn bollard(m:&mut Mesh,p:Vec3,t:Vec3,n:Vec3,lod:u8){
    if lod==0{
        plate(m,p+Y*0.32,t,n,0.65,0.64,0.46,YELLOW);return
    }
    plate(m,p+Y*0.066,t,n,1.03,0.132,0.84,STEEL);
    let sides=if lod==2{16}else{10};
    let rings=[(0.128,0.33,0.28,DARK),(0.24,0.28,0.235,DARK),(0.55,0.22,0.20,DARK),
               (0.66,0.39,0.29,YELLOW),(0.77,0.47,0.31,YELLOW),(0.83,0.41,0.255,YELLOW),(0.865,0.,0.,YELLOW)];
    for pair in rings.windows(2){
        let (y,rx,rz,c)=pair[0];let (ny,nx,nz,_)=pair[1];
        for i in 0..sides{
            let ang=|k|TAU*k as f32/sides as f32;
            let point=|k,yy,xx,zz|p+t*(ang(k).cos()*xx)+n*(ang(k).sin()*zz)+Y*yy;
            let a=point(i,y,rx,rz);let b=point(i+1,y,rx,rz);
            let d=point(i+1,ny,nx,nz);let e=point(i,ny,nx,nz);
            let normal=|k| {
                let a=ang(k);let radial=(t*a.cos()+n*a.sin()).normalize();
                let dr=(nx-rx)*a.cos().powi(2)+(nz-rz)*a.sin().powi(2);
                (radial-Y*(dr/(ny-y).max(0.01))).normalize()
            };
            let u=normal(i);let v=normal(i+1);let out=(u+v).normalize();
            if nx==0. {
                let pole=Vertex::new(e,Y,c);
                let verts=if (b-a).cross(e-a).dot(out)>0.{
                    [Vertex::new(a,u,c),Vertex::new(b,v,c),pole]
                }else{[Vertex::new(b,v,c),Vertex::new(a,u,c),pole]};
                m.0.extend(verts);
            } else if (b-a).cross(e-a).dot(out)>0. {
                m.smooth([a,b,d,e],[u,v,v,u],c);
            } else {
                m.smooth([e,d,b,a],[u,v,v,u],c);
            }
        }
    }
    if lod==2{
        for x in [-0.405,0.405]{for z in [-0.29,0.29]{
            bolt(m,p+t*x+n*z+Y*0.14,Y,0.061);
        }}
    }
}
// Elastomer cell on a back plate, wear pads and separate hex anchors.
fn fender(m:&mut Mesh,p:Vec3,t:Vec3,n:Vec3,lod:u8){
    plate(m,p-Y*2.9+n*0.08,t,n,1.86,3.32,0.14,STEEL);
    if lod==0{
        plate(m,p-Y*2.9+n*0.38,t,n,1.38,2.86,0.55,RUBBER);return
    }
    // Two sloping rubber webs terminate in the steel/UHMW wear plate.
    for side in [-1.,1.]{
        let a=p-Y*4.27+t*side*0.66+n*0.12;
        let b=p-Y*1.53+t*side*0.66+n*0.12;
        let c=p-Y*4.10+t*side*0.46+n*0.66;
        let d=p-Y*1.70+t*side*0.46+n*0.66;
        let outward=t*side;
        face(m,[a,b,d,c],outward,RUBBER);
        let e=a-t*side*0.23;let f=b-t*side*0.23;
        face(m,[c,d,f,e],-outward,RUBBER);
        if (c-a).cross(e-a).dot(-Y)>0.{m.tri(a,c,e,RUBBER)}else{m.tri(e,c,a,RUBBER)}
        if (f-b).cross(d-b).dot(Y)>0.{m.tri(b,f,d,RUBBER)}else{m.tri(d,f,b,RUBBER)}
    }
    if lod==2{
        let center=p-Y*2.90+n*0.76;
        let oct=|w:f32,h:f32,r:f32,depth:f32|{
            [(-w+r,-h),(w-r,-h),(w,-h+r),(w,h-r),(w-r,h),(-w+r,h),(-w,h-r),(-w,-h+r)]
                .map(|(x,y)|center+t*x+Y*y+n*depth)
        };
        let back=oct(0.56,1.255,0.09,-0.115);
        let front=oct(0.50,1.195,0.07,0.115);
        for k in 0..8{
            let j=(k+1)%8;
            let normal=((front[k]+front[j])*0.5-center-n*0.115).normalize();
            face(m,[back[k],back[j],front[j],front[k]],normal,ELASTOMER|0x262c2f);
            let p=center+n*0.115;
            if (front[k]-p).cross(front[j]-p).dot(n)>0.{m.tri(p,front[k],front[j],ELASTOMER|0x32393b)}
            else{m.tri(p,front[j],front[k],ELASTOMER|0x32393b)}
        }
    }else{plate(m,p-Y*2.90+n*0.76,t,n,1.12,2.51,0.23,ELASTOMER|0x30373a);}
    if lod==2{
        for side in [-1.,1.]{for y in [-4.38,-1.42]{
            bolt(m,p+Y*y+t*side*0.69+n*0.17,n,0.073);
        }}
        for y in [-3.74,-2.90,-2.05]{
            bar(m,p+Y*y-t*0.48+n*0.88,p+Y*y+t*0.48+n*0.88,0.045,0.065,ELASTOMER|0x24292c);
        }
    }
}
// Ladder runs from below low-water level to deck, with returns on top.
// Mounted to the seaward wall, not floating in space.
fn ladder(m:&mut Mesh,p:Vec3,t:Vec3,n:Vec3,lod:u8,drop:f32){
    if lod==0{return}
    for side in [-1.,1.]{
        let q=p+t*side*0.34+n*0.24;
        bar(m,q-Y*drop,q+Y*0.91,0.083,0.083,YELLOW);
        bar(m,q+Y*0.91,q+Y*1.04-n*0.22,0.083,0.083,YELLOW);
        bar(m,q+Y*1.04-n*0.22,q+Y*0.98-n*0.43,0.083,0.083,YELLOW);
        bar(m,q+Y*0.98-n*0.43,q-n*0.43,0.083,0.083,YELLOW);
        for y in [-drop+0.35,-drop*0.50,-0.28]{
            bar(m,q+Y*y-n*0.27,q+Y*y,0.105,0.115,STEEL);
            if lod==2{plate(m,q+Y*y-n*0.255,t,n,0.20,0.24,0.052,STEEL);}
        }
    }
    let step=if lod==2{0.31}else{0.62};
    let count=(drop/step).floor()as usize;
    for k in 0..=count{
        let q=p+n*0.24-Y*(k as f32*step+0.14);
        bar(m,q-t*0.31,q+t*0.31,0.056,0.062,GALV);
    }
}
pub(super) fn berth(m:&mut Mesh,a:Vec3,b:Vec3,n:Vec3,lod:u8){
    let t=(b-a).normalize();
    let l=a.distance(b);
    let count=(l/12.).round().max(3.)as usize;
    // Painted safety line on the deck, set inside actual straight berth.
    if lod>0{
        let u=a-n*0.52+Y*0.016;let v=b-n*0.52+Y*0.016;
        face(m,[u-n*0.12,v-n*0.12,v+n*0.12,u+n*0.12],Y,YELLOW);
    }
    for k in 0..count{
        let q=a.lerp(b,(k as f32+0.5)/count as f32);
        bollard(m,q-n*1.65,t,n,lod);
        fender(m,q,t,n,lod);
    }
    for u in [0.22,0.78]{
        let p=a.lerp(b,u);
        ladder(m,p,t,n,lod,6.3);
        if lod>0{
            let s=p-n*0.85+Y*0.017;
            face(m,[s-t*0.56-n*0.49,s+t*0.56-n*0.49,s+t*0.56+n*0.49,s-t*0.56+n*0.49],Y,HAZARD|0xe3b23c);
        }
    }
}
fn cleat(m:&mut Mesh,p:Vec3,t:Vec3,n:Vec3,lod:u8){
    plate(m,p+Y*0.038,t,n,0.49,0.076,0.24,GALV);
    if lod==0{return}
    for s in [-1.,1.]{bar(m,p+t*s*0.15+Y*0.07,p+t*s*0.15+Y*0.19,0.09,0.09,STEEL);}
    bar(m,p+Y*0.19-t*0.30,p+Y*0.19+t*0.30,0.11,0.11,GALV);
    if lod==2{for s in [-1.,1.]{bolt(m,p+t*s*0.19+Y*0.08,Y,0.032);}}
}
fn rope(m:&mut Mesh,a:Vec3,b:Vec3,lod:u8){
    if lod==0{return}
    let steps=if lod==2{7}else{3};
    let mut prev=a;
    for k in 1..=steps{
        let u=k as f32/steps as f32;
        let next=a.lerp(b,u)-Y*(4.*u*(1.-u)*0.42);
        m.pipe(prev,next,0.034,0.034,ROPE,if lod==2{5}else{3});prev=next;
    }
}
// True floating dock beam, timber treads, capping rails and diagonal gangway.
// Keep the existing pontoon/yacht positions and layout exactly.
pub(super) fn marina(m:&mut Mesh,o:Vec3,n:Vec3,t:Vec3,lod:u8)->Vec3{
    let jet=o+n*45.-Y*5.11;
    let timber=(if n.x.abs()>0.5{TIMBER}else{194<<24})|0x9a8973;
    for (center,length,width) in [(jet-n*12.,27.,5.),(jet+n*3.,3.,37.)]{
        plate(m,center,t,n,width,0.85,length,CONCRETE|0x969c96);
        plate(m,center+Y*0.449,t,n,width-0.075,0.052,length-0.075,timber);
        for side in [-1.,1.]{
            let a=center+t*(width*0.5-0.03)*side-n*(length*0.5);
            let b=a+n*length;
            bar(m,a+Y*0.23,b+Y*0.23,0.15,0.26,RUBBER);
            if lod>0{bar(m,a+Y*0.46,b+Y*0.46,0.085,0.088,GALV);}
        }
    }
    // Sloped steel gangway with thickness perpendicular to the slope.
    let low=jet-n*25.5+Y*0.52;let high=o+Y*0.03;
    let span=high-low;let normal=span.cross(t).normalize()*span.cross(t).y.signum();
    let side=if t.cross(normal).dot(span)>0.{t}else{-t};
    m.obb((high+low)*0.5-normal*0.13,side*3.8,normal*0.26,span,GRATE);
    if lod>0{
        for side in [-1.,1.]{
            let a=high+t*side*1.83;let b=low+t*side*1.83;
            for h in [0.50,1.05]{bar(m,a+Y*h,b+Y*h,0.075,0.075,GALV);}
            let count=if lod==2{8}else{4};
            for j in 0..=count{
                let p=a.lerp(b,j as f32/count as f32);
                bar(m,p,p+Y*1.05,0.071,0.075,STEEL);
                if lod==2&&j<count{
                    let q=a.lerp(b,(j+1)as f32/count as f32);
                    bar(m,p+Y*0.08,q+Y*0.50,0.055,0.055,GALV);
                }
            }
        }
        plate(m,high+Y*0.015,t,n,3.8,0.03,0.55,GALV);
        plate(m,low+Y*0.014,t,n,3.8,0.03,0.52,GALV);
    }
    for side in [-1.,1.]{
        for k in -1..=1{
            let p=jet+n*3.+t*side*(9.7+8.6*k as f32);
            m.pipe(p-Y*5.,p+Y*1.65,0.31,0.31,STEEL,if lod==2{9}else{5});
            if lod>0{
                m.pipe(p-Y*0.07,p+Y*0.65,0.40,0.40,RUBBER,if lod==2{9}else{5});
                m.pipe(p+Y*1.65,p+Y*1.88,0.34,0.29,YELLOW,if lod==2{9}else{5});
            }
        }
        let p=jet+t*side*2.3+Y*0.475;
        for z in [-17.,-2.]{
            let a=p+n*z;
            cleat(m,a,t,n,lod);
            let b=jet+t*side*(if z< -10.{8.82}else{8.29})+n*(if z< -10.{-13.6}else{-3.2})+Y*0.88;
            rope(m,a+Y*0.17,b,lod);
        }
        if lod>0{
            let p=jet+n*3.+t*side*6.4+Y*0.475;
            plate(m,p+Y*0.06,t,n,0.52,0.12,0.46,GALV);
            plate(m,p+Y*0.47,t,n,0.36,0.80,0.30,PAINT|0xd6d6ca);
            plate(m,p+Y*0.89,t,n,0.43,0.08,0.36,YELLOW);
            if lod==2{
                // Recessed weatherproof outlet covers and hose connection.
                plate(m,p-n*0.162+Y*0.60,t,n,0.23,0.19,0.047,DARK);
                plate(m,p-n*0.193+Y*0.60,t,n,0.17,0.13,0.022,GALV);
                m.pipe(p-n*0.169+Y*0.36,p-n*0.29+Y*0.36,0.044,0.033,GALV,6);
            }
        }
        // Small access ladder on the outside end, clear of boat and gangway.
        ladder(m,jet+n*4.5+t*side*15.3+Y*0.475,t,n,lod,1.55);
    }
    jet
}

#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn marine_geometry_three_tiers_is_bounded_and_finite(){
    let mut counts=[0;3];
    for lod in 0..=2 {
        let mut m=Mesh::default();
        berth(&mut m,vec3(0.,6.,0.),vec3(0.,6.,64.),-X,lod);
        guard(&mut m,vec3(10.,6.,0.),vec3(10.,6.,64.),-X,lod,true);
        marina(&mut m,vec3(0.,6.,100.),-X,Z,lod);
        counts[lod as usize]=m.0.len();
        assert!(m.0.iter().all(|v| v.p.iter().all(|x|x.is_finite())&&v.n[..3].iter().any(|&x|x!=0)));
        assert!(m.0.iter().all(|v|v.p[1]>=-6. &&v.p[1]<=8.0));
    }
    assert!(counts[0]<counts[1]&&counts[1]<counts[2]&&counts[2]<36000,"{:?}",counts);
    eprintln!("Marine berth, guard and marina source vertices: {:?}",counts);
 }
 #[test]fn walls_have_seaward_normals_and_touch_actual_edge(){
    for n in [X,-X,Z,-Z]{
        let mut m=Mesh::default();let t=n.cross(Y);
        let a=vec3(0.,6.,0.);let b=a+t*32.;
        wall(&mut m,a,b,n,2,true);
        assert!(m.0[..6].iter().any(|v|v.p==(a-Y*8.).to_array()));
        let normal=vec3(m.0[0].n[0]as f32,m.0[0].n[1]as f32,m.0[0].n[2]as f32);
        assert!(normal.dot(n)>126.);
    }
 }
}
