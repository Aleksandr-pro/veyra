// City vegetation only. Shared leaf-spray atlas, 3D tapering branches,
// deterministic species variation and bounded triangle counts per LOD.
use super::*;
pub const BARK:u8=137;
pub const CANOPY:u8=138;
pub const MULCH:u8=139;
pub const BLADES:u8=140;
const ROOT:u32=(BARK as u32)<<24|0x9a8a73;
const GRATE:u32=(113<<24)|0x454a47;

// Open smooth branch tubes avoid hidden cap triangles at every fork.
fn branch(m:&mut Mesh,a:Vec3,b:Vec3,r0:f32,r1:f32,sides:u32){
    let f=(b-a).normalize();
    let x=f.cross(if f.y.abs()>0.93{X}else{Y}).normalize();
    let z=f.cross(x);
    let ring=|j:u32|{let(s,c)=(j as f32*TAU/sides as f32).sin_cos();x*c+z*s};
    for j in 0..sides{
        let u=ring(j);let v=ring(j+1);
        m.smooth([a+u*r0,a+v*r0,b+v*r1,b+u*r1],[u,v,v,u],ROOT);
    }
}
// A card is one actual leaf spray, not a single oversized tree silhouette.
// UVs occupy the two colour bytes, B holds brightness/species variation.
fn spray(m:&mut Mesh,p:Vec3,u:Vec3,v:Vec3,radial:Vec3,tile:u8,tone:u8){
    let x=tile%2*128;let y=tile/2*128;
    let points=[p-u-v,p+u-v,p+u+v,p-u+v];
    let uv=[[x+2,y+125],[x+125,y+125],[x+125,y+2],[x+2,y+2]];
    let dirs=[-u-v,u-v,u+v,-u+v];
    for i in [0,1,2,0,2,3]{
        let n=(radial*0.83+dirs[i].normalize_or_zero()*0.49+Y*0.28).normalize_or_zero();
        let mut vert=Vertex::new(points[i],n,0);
        vert.c=[uv[i][0],uv[i][1],tone,CANOPY];m.0.push(vert);
    }
}
pub fn tree(m:&mut Mesh,p:Vec3,h:f32,phase:f32,grate:bool,close:bool){
    let seed=phase.to_bits()^p.x.to_bits().rotate_left(9)^p.z.to_bits().rotate_left(13);
    let mut rng=Rng(seed|1);
    let lean=lift(forward(phase),0.)*h*0.04;
    // Slender street trees, wider broadleaf park silhouettes, warm seasonal variation.
    let shape=if grate{0.82}else{1.11};
    let width=shape*rng.range(0.89,1.16);
    let radius=(h*0.018).clamp(0.12,0.255);
    let t0=p+Y*h*0.26+lean*0.29;
    let t1=p+Y*h*0.51+lean*0.73;
    let t2=p+Y*h*0.83+lean;
    let n=if close{8}else{4};
    branch(m,p,t0,radius*1.23,radius*0.76,n);
    branch(m,t0,t1,radius*0.76,radius*0.50,n);
    branch(m,t1,t2,radius*0.50,radius*0.085,n);
    if close{
        // Flared base and low roots; steel grates retain real openings.
        for i in 0..4{
            let theta=phase+i as f32*TAU/4.;
            let a=lift(forward(theta),0.);
            branch(m,p+Y*0.17,p+a*radius*2.1+Y*0.012,radius*0.36,0.022,4);
        }
        if !grate{
            // Low, irregular mulch islands join the flared roots to the turf.
            let at=p+Y*0.012;let soil=(MULCH as u32)<<24|0x514434;
            let radius=(h*0.071).clamp(0.48,1.08);
            let ring=|i:u32|{
                let a=i as f32*TAU/13.;
                let r=radius*(0.87+0.10*(phase+a*3.).sin()+0.07*(phase+a*5.).cos());
                at+lift(forward(a),0.)*r
            };
            for i in 0..13{m.tri(at,ring(i),ring(i+1),soil);}
        }
        if grate{
            let c=p+Y*0.018;
            let soil=(MULCH as u32)<<24|0x63523c;
            let g=GRATE;
            for i in 0..4{
                // axis-aligned steel frame
                let k=i as f32*TAU/4.;let dir=lift(forward(k),0.);let side=Y.cross(dir);
                m.quad(c+dir*0.82+side*0.82,c+dir*0.82-side*0.82,c+dir*0.68-side*0.68,c+dir*0.68+side*0.68,g);
            }
            m.quad(c-X*0.68-Z*0.68,c+X*0.68-Z*0.68,c+X*0.68+Z*0.68,c-X*0.68+Z*0.68,soil);
            let c=c+Y*0.009;
            for i in 0..16{
                let theta=i as f32*TAU/16.;
                let dir=lift(forward(theta),0.);let side=Y.cross(dir)*0.014;
                let out=0.68/dir.x.abs().max(dir.z.abs());
                m.quad(c+dir*0.24-side,c+dir*out-side,c+dir*out+side,c+dir*0.24+side,g);
            }
        }
    }
    // Distributed branching: every spray sits on a terminal branch, crowns
    // vary from upright to spreading; lower leaves are darker than exposed tips.
    let tone=if phase>5.52{198}else{(rng.range(94.,160.)) as u8};
    let count=if close{6}else{5};
    for i in 0..count{
        let a=phase+i as f32*2.39996+rng.range(-0.19,0.19);
        let dir=lift(forward(a),0.);
        let f=i as f32/(count-1) as f32;
        let reach=h*width*(0.22+0.055*(i as f32*2.1).cos())*(1.-0.35*f);
        let base=p+Y*h*(0.36+0.30*f)+lean*(0.50+0.45*f);
        let fork=base+dir*reach*0.57+Y*h*0.16;
        let end=p+dir*reach+lean*0.87+Y*h*(0.62+0.25*f+rng.range(-0.025,0.025));
        branch(m,base,fork,radius*0.45*(1.-f*0.63),radius*0.22,if close{4}else{3});
        if close{
            branch(m,fork,end,radius*0.22,0.012,4);
            let side=Y.cross(dir);
            let tip=fork+dir*reach*0.41+side*h*0.10+Y*h*0.087;
            branch(m,fork,tip,radius*0.16,0.009,4);
            let r=h*width*rng.range(0.125,0.172);
            for (j,at) in [end,tip].into_iter().enumerate(){
                for k in 0..3{
                    let angle=a+k as f32*TAU/3.+j as f32*0.87;
                    let u=lift(forward(angle),0.)*r;
                    let v=(Y+lift(forward(angle+TAU/4.),0.)*(if k==2{0.95}else{0.33})).normalize()*r*1.32;
                    spray(m,at+Y*r*0.17,u,v,(at-p-Y*h*0.56).normalize_or_zero(),((i+j+k)%4) as u8,tone.saturating_add((f*20.) as u8));
                }
            }
        }else{
            let r=h*width*0.206;
            for k in 0..2{
                let angle=a+k as f32*TAU/4.;
                let u=lift(forward(angle),0.)*r;
                spray(m,end,u,Y*r*1.37,(end-p-Y*h*0.55).normalize_or_zero(),((i+k)%4) as u8,tone);
            }
        }
    }
    // Top crown cap: tilted crossed sprays, not a horizontal foliage disc.
    let peak=p+Y*h*0.88+lean;
    let r=h*width*0.17;
    for i in 0..if close{4}else{3}{
        let angle=phase+i as f32*TAU/5.;
        let u=lift(forward(angle),0.)*r;
        let v=(Y+lift(forward(angle+TAU/4.),0.)*0.63).normalize()*r*1.15;
        spray(m,peak+u*0.34,u,v,Y,((i+2)%4) as u8,tone.saturating_add(20));
    }
}
// Low, non-blocking ornamental shrubs in planted ground, layered at three
// heights; four independent orientations keep a continuous leafy silhouette.
pub fn shrub(m:&mut Mesh,p:Vec3,r:f32,phase:f32,close:bool){
    let mut rng=Rng((phase.to_bits()^p.x.to_bits())|1);
    let tone=rng.range(75.,139.) as u8;
    for j in 0..if close{7}else{3}{
        let a=phase+j as f32*2.39996;
        let offset=lift(forward(a),0.)*r*(if j==0{0.}else{0.48});
        let center=p+offset+Y*r*(if j==0{0.64}else{0.43});
        let u=lift(forward(a),0.)*r*0.61;
        let v=(Y+lift(forward(a+TAU/4.),0.)*0.45).normalize()*r*0.57;
        spray(m,center,u,v,(offset+Y*r*0.6).normalize(),(j%4) as u8,tone);
        if close{spray(m,center,Y.cross(u),v,(offset+Y*r).normalize(),((j+1)%4) as u8,tone);}
    }
}
pub fn grass_edge(m:&mut Mesh,p:Vec3,side:Vec3,span:f32,seed:u32){
    let mut r=Rng(seed|1);let across=Y.cross(side);
    // A narrow band of sculpted shoots rather than expensive full lawn overdraw.
    for i in 0..(span*0.57) as usize{
        let root=p+side*(i as f32/0.57-span*0.5)+across*r.range(-0.36,0.36);
        for j in 0..3{
            let angle=r.range(0.,TAU);let a=lift(forward(angle),0.);
            let h=r.range(0.075,0.235);let w=r.range(0.012,0.028);
            let start=root+a*r.range(0.02,0.12);
            let c=(BLADES as u32)<<24|[0x647839,0x84954a,0x506c30,0x859948,0x71843d][j];
            let q=start+Y*h*0.58+a*h*0.18;
            m.quad(start-a*w,start+a*w,q+a*w*0.61,q-a*w*0.61,c);
            m.tri(q-a*w*0.61,q+a*w*0.61,start+Y*h+a*h*0.63,c);
        }
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn canopy_is_deterministic_finite_and_bounded(){
        for phase in [0.,1.3,3.6,6.1]{
            let(mut a,mut b,mut mid)=(Mesh::default(),Mesh::default(),Mesh::default());
            let p=vec3(33.,6.18,-2000.);
            tree(&mut a,p,9.,phase,true,true);tree(&mut b,p,9.,phase,true,true);tree(&mut mid,p,9.,phase,true,false);
            assert!(a.0.len()<1800&&mid.0.len()<a.0.len()/2);
            assert_eq!(a.0.len(),b.0.len());
            for (v,w) in a.0.iter().zip(&b.0){
                assert_eq!(v.p,w.p);assert_eq!(v.c,w.c);
                assert!(v.p.iter().all(|x|x.is_finite()));
            }
            assert!(a.0.iter().filter(|v|v.c[3]==CANOPY).count()>180);
            assert!(a.0.iter().filter(|v|v.c[3]==BARK).count()>200);
        }
    }
}
