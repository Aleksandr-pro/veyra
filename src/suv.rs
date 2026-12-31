//! Original mk2design CC BY traffic SUV, full exterior with source normal
//! and metallic/roughness maps, scaled to the F96-inspired driving profile.
//! Separately modeled high-detail wheel assemblies in physical metres.
use crate::{gl::*,mesh::{Mesh,Vertex},physics::Vehicle,visibility::{Frustum,Visibility}};
use glam::{vec3,vec4,Mat4,Vec3,Vec4};
use std::f32::consts::TAU;

pub fn body()->Mesh{
    let b=miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(include_bytes!("../assets/garage/x6/body.vymx.zlib"),512*1024).expect("SUV mesh");
    assert_eq!(&b[..4],b"VTMX");
    let n=u32::from_le_bytes(b[4..8].try_into().unwrap())as usize;
    let count=u32::from_le_bytes(b[8..12].try_into().unwrap())as usize;
    assert!(n<65536&&count%3==0);let end=12+n*13;assert_eq!(b.len(),end+count*2);
    let verts:Vec<_>=b[12..end].chunks_exact(13).map(|x|{
        let p=|i|i16::from_le_bytes([x[i],x[i+1]])as f32*0.001;
        Vertex{p:[p(0),p(2),p(4)],n:[x[6]as i8,x[7]as i8,x[8]as i8,0],c:[x[9],x[10],x[11],x[12]]}
    }).collect();
    Mesh(b[end..].chunks_exact(2).map(|x|verts[u16::from_le_bytes([x[0],x[1]])as usize]).collect())
}
const RUBBER:u32=(160<<24)|0x292b2d;
const GROOVE:u32=(160<<24)|0x17191b;
const METAL:u32=(161<<24)|0x8f969d;
const DARK:u32=(161<<24)|0x313940;
const DISC:u32=(162<<24)|0x41454b;
const CALIPER:u32=(163<<24)|0x226ba8;
fn radial(x:f32,r:f32,a:f32)->Vec3{vec3(x,r*a.cos(),r*a.sin())}
// Smooth revolved radial tyre cross-section, with rounded shoulders.
fn lathe(m:&mut Mesh,profile:&[(f32,f32)],col:u32,n:usize){
    for i in 0..profile.len()-1{
        let normal=|j:usize,a:f32|{
            let lo=profile[j.saturating_sub(1)];let hi=profile[(j+1).min(profile.len()-1)];
            let dx=hi.0-lo.0;let dr=hi.1-lo.1;
            vec3(-dr,dx*a.cos(),dx*a.sin()).normalize_or_zero()
        };
        for j in 0..n{
            let a=j as f32*TAU/n as f32;let b=(j+1)as f32*TAU/n as f32;
            let p=profile[i];let q=profile[i+1];
            m.smooth([radial(p.0,p.1,a),radial(q.0,q.1,a),radial(q.0,q.1,b),radial(p.0,p.1,b)],
                [normal(i,a),normal(i+1,a),normal(i+1,b),normal(i,b)],col);
        }
    }
}
pub fn wheel(front:bool)->Mesh{
    let i=if front{0}else{2};let r=Vehicle::X6.visual_radius(i);
    let rim=if front{0.2667}else{0.2794};let h=if front{0.1475}else{0.1575};
    let mut m=Mesh::default();
    let p=[(-h+0.024,rim),(-h+0.008,rim+0.038),(-h,r-0.043),(-h+0.011,r-0.015),
        (-h+0.035,r-0.003),(-h*0.55,r),(h*0.55,r),(h-0.035,r-0.003),
        (h-0.011,r-0.015),(h,r-0.043),(h-0.008,rim+0.038),(h-0.024,rim)];
    lathe(&mut m,&p,RUBBER,64);
    // Circumferential and diagonal tread cuts. Shallow recessed-looking
    // grooves preserve the exact physical wheel radius and clean silhouette.
    for lane in [-0.065,0.,0.065]{
        lathe(&mut m,&[(lane-0.003,r+0.0004),(lane+0.003,r+0.0004)],GROOVE,64);
    }
    for j in 0..64{
        let a=j as f32*TAU/64.;let b=a+0.018;
        for side in [-1.,1.]{
            let x=side*0.051;let z=side*(h-0.038);
            m.quad(radial(x,r+0.0006,a),radial(z,r-0.002,a+0.045),radial(z,r-0.002,b+0.045),radial(x,r+0.0006,b),GROOVE);
        }
    }
    // Machined barrel and tapered lip, brushed dark silver spokes.
    lathe(&mut m,&[(-h+0.026,rim-0.015),(h-0.031,rim-0.015),(h-0.018,rim+0.001),(h-0.009,rim-0.006),(h-0.012,rim-0.022)],METAL,64);
    lathe(&mut m,&[(-h+0.025,rim-0.019),(h-0.031,rim-0.019)],DARK,64);
    let face=h-0.030;
    for j in 0..5{
        let a=j as f32*TAU/5.;
        for s in [-1.,1.]{
            let pts=[radial(face-0.016,0.068,a+s*0.17-0.13),radial(face, rim-0.021,a+s*0.15-0.055),
                     radial(face,rim-0.021,a+s*0.15+0.055),radial(face-0.014,0.068,a+s*0.17+0.13)];
            m.quad(pts[0],pts[1],pts[2],pts[3],METAL);
            for k in 0..4{let l=(k+1)%4;m.quad(pts[k],pts[l],pts[l]-Vec3::X*0.032,pts[k]-Vec3::X*0.032,DARK);}
        }
    }
    m.pipe(vec3(face-0.030,0.,0.),vec3(face+0.001,0.,0.),0.075,0.073,METAL,48);
    m.pipe(vec3(face+0.001,0.,0.),vec3(face+0.004,0.,0.),0.031,0.031,DARK,32);
    for j in 0..5{let a=(j as f32+0.5)*TAU/5.;let p=radial(face+0.002,0.046,a);
      m.pipe(p,p+Vec3::X*0.007,0.007,0.007,METAL,10);}
    m
}
pub fn brake(front:bool)->Mesh{
    let h=if front{0.1475}else{0.1575};let r=if front{0.1975}else{0.19};
    let x=h-0.082;let mut m=Mesh::default();
    m.pipe(vec3(x-0.016,0.,0.),vec3(x+0.015,0.,0.),r,r,DISC,64);
    m.pipe(vec3(x+0.015,0.,0.),vec3(x+0.020,0.,0.),0.071,0.071,DARK,40);
    for ring in [0.135,0.166,0.184]{
        for j in 0..24{
            let p=radial(x+0.0155,ring,j as f32*TAU/24.+ring);
            m.pipe(p,p+Vec3::X*0.0015,0.0025,0.0025,DARK,8);
        }
    }
    // Steel wheel carrier and fixed blue six-piston-style front caliper.
    let steps=14;
    for j in 0..steps{
        let a=-0.42+j as f32*0.84/steps as f32;let b=-0.42+(j+1)as f32*0.84/steps as f32;
        let ir=r-0.065;let or=r+0.011;
        let p=[radial(x+0.040,ir,a),radial(x+0.040,or,a),radial(x+0.040,or,b),radial(x+0.040,ir,b)];
        m.quad(p[0],p[1],p[2],p[3],CALIPER);
        m.quad(p[1],p[1]-Vec3::X*0.075,p[2]-Vec3::X*0.075,p[2],CALIPER);
    }
    m
}
pub(crate) struct Gpu{
    pub body:IndexedBuffer, wheels:[IndexedBuffer;2],brakes:[IndexedBuffer;2],p:Program,maps:u32
}
impl Gpu{
    pub unsafe fn new()->Self{
        let p=Program::new(include_str!("../shaders/suv.vert"),include_str!("../shaders/suv.frag"));
        for (n,u) in [(c"grain",0),(c"shade",1),(c"panorama",6),(c"atlas",8),(c"pbrMap",10),(c"winterSky",15)]{p.sampler(n,u);}
        let decode=|b:&[u8]|jpeg_decoder::Decoder::new(b).decode().expect("X6 original map");
        let n=decode(include_bytes!("../assets/garage/x6/normal.jpg"));
        let m=decode(include_bytes!("../assets/garage/x6/material.jpg"));
        assert_eq!(n.len(),1024*1024*3);assert_eq!(m.len(),n.len());
        let pixels:Vec<u8>=n.chunks_exact(3).zip(m.chunks_exact(3)).flat_map(|(n,m)|[n[0],n[1],m[1],m[2]]).collect();
        let maps=texture();glTexImage2D(TEX,0,0x8058,1024,1024,0,0x1908,0x1401,pixels.as_ptr().cast());
        glGenerateMipmap(TEX);glTexParameteri(TEX,0x2801,0x2703);
        Self{body:IndexedBuffer::from_vertices(&body().0),wheels:std::array::from_fn(|i|IndexedBuffer::from_vertices(&wheel(i==0).0)),
            brakes:std::array::from_fn(|i|IndexedBuffer::from_vertices(&brake(i==0).0)),p,maps}
    }
    #[allow(clippy::too_many_arguments)]
    pub unsafe fn draw(&self,vp:Mat4,body:Mat4,hubs:[Mat4;4],angles:[f32;4],eye:Vec4,sun:Vec4,light:Mat4,
        climate:Vec4,weather:Vec4,pass:u32,clip:Vec4,brake:f32,dirt:Vec4,garage:Vec4,texture_atlas:u32)->(usize,usize){
        let p=&self.p;p.bind();bind_array(8,texture_atlas);bind(10,self.maps);
        mat(p.loc(c"vp"),vp);mat(p.loc(c"light"),light);
        vec(p.loc(c"eye"),eye);vec(p.loc(c"sun"),sun);vec(p.loc(c"climate"),climate);
        vec(p.loc(c"weather"),weather);vec(p.loc(c"clip"),clip);
        vec(p.loc(c"state"),vec4(pass as f32,brake,0.,0.));vec(p.loc(c"grime"),dirt);
        vec(p.loc(c"garage"),garage);
        let f=Frustum::from_matrix(vp);let mut calls=0;let mut tris=0;
        let mut draw=|b:&IndexedBuffer,m:Mat4|{
            if f.classify(b.bounds.transformed(m))!=Visibility::Outside{
                mat(p.loc(c"model"),m);b.all();calls+=1;tris+=b.count as usize/3;
            }
        };
        draw(&self.body,body);
        for i in 0..4{
            let hub=hubs[i];let mirror=Mat4::from_scale(vec3(if i%2==0{-1.}else{1.},1.,1.));
            draw(&self.wheels[i/2],hub*Mat4::from_rotation_x(-angles[i])*mirror);
            draw(&self.brakes[i/2],hub*mirror);
        }
        (calls,tris)
    }
}
#[cfg(test)]
#[test]
fn full_suv_mesh_preserves_dimensions_and_physical_wheel_radius(){
    let b=body();assert!(b.0.len()/3>5500);
    let mut lo=Vec3::splat(100.);let mut hi=-lo;
    for v in &b.0{let p=Vec3::from(v.p);lo=lo.min(p);hi=hi.max(p);assert!(p.is_finite());}
    let size=hi-lo;assert!((size.z-4.941).abs()<0.04);assert!((size.x-2.019).abs()<0.025);assert!((hi.y-1.693).abs()<0.02);
    for front in [true,false]{let m=wheel(front);let r=m.0.iter().map(|v|(v.p[1]*v.p[1]+v.p[2]*v.p[2]).sqrt()).fold(0.,f32::max);
        assert!((r-Vehicle::X6.visual_radius(if front{0}else{2})).abs()<0.002);}
}
