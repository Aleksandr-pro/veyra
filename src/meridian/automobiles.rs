// Original unbranded traffic bodies. All meshes are built in metres, nose +Z.
// High/medium/far reuse the same physical envelope, wheel centres and greenhouse.
use super::*;
pub const PAINT:u8=141;
pub const GLASS:u8=142;
pub const TRIM:u8=143;
pub const CHROME:u8=144;
pub const TIRE:u8=145;
pub const ALLOY:u8=146;
pub const BRAKE:u8=147;
pub const HEAD:u8=148;
pub const TAIL:u8=149;
pub const CONTACT:u8=150;
pub const AMBER:u8=151;
pub const PLATE:u8=152;
pub const MODELS:usize=9;
const fn mat(id:u8,c:u32)->u32{(id as u32)<<24|c}
const BLACK:u32=mat(TRIM,0x22262a);
const WINDOW:u32=mat(GLASS,0x5a6871);
const METAL:u32=mat(CHROME,0xa7acb0);
const RUBBER:u32=mat(TIRE,0x252729);
const RIM:u32=mat(ALLOY,0x777e86);
const DISC:u32=mat(BRAKE,0x67686b);
const LIGHT:u32=mat(HEAD,0xe2e9f2);
const RED:u32=mat(TAIL,0xa51c14);
const WHITE:u32=mat(PLATE,0xe5e4d6);

#[derive(Clone,Copy,Debug)]
pub struct Body{
    pub half:f32,pub length:f32,pub top:f32,pub roof:f32,pub radius:f32,pub axle:f32,
    rear_base:f32,front_base:f32,rear_roof:f32,front_roof:f32,
    pub color:u32,
}
pub fn body(id:usize)->Body{
    let family=id%3;
    let colors=[0x495966,0x777d80,0x242e38,0x8d2223,0xd0d0c8,0x344951,0xc4b291,0x393c42,0x385746];
    let color=mat(PAINT,colors[id%MODELS]);
    match family{
        0=>Body{half:0.915,length:2.23,top:0.92,roof:1.42,radius:0.337,axle:1.34,rear_base:-1.61,front_base:1.03,rear_roof:-0.79,front_roof:0.41,color},
        1=>Body{half:0.905,length:2.16,top:0.96,roof:1.51,radius:0.344,axle:1.31,rear_base:-1.95,front_base:1.06,rear_roof:-1.63,front_roof:0.48,color},
        _=>Body{half:0.943,length:2.23,top:1.073,roof:1.76,radius:0.383,axle:1.35,rear_base:-2.02,front_base:1.02,rear_roof:-1.75,front_roof:0.40,color},
    }
}
fn quad(m:&mut Mesh,p:[Vec3;4],c:u32){m.quad(p[0],p[1],p[2],p[3],c)}
fn rect(m:&mut Mesh,p:Vec3,u:Vec3,v:Vec3,c:u32){quad(m,[p-u-v,p+u-v,p+u+v,p-u+v],c)}
fn line(m:&mut Mesh,a:Vec3,b:Vec3,width:f32,c:u32){
    let d=(b-a).normalize_or_zero();
    let v=d.cross(Z).normalize_or_zero()*width;
    if v.length_squared()>0.000001{quad(m,[a-v,a+v,b+v,b-v],c)}
}
impl Body{
    fn profile(self,z:f32)->(f32,f32){
        let q=z/self.length;
        // Constant cabin-width centre, rounded shoulders and separate front/rear overhang taper.
        let knots=[(-1.,0.865,-0.12),(-0.92,0.978,-0.03),(-0.72,1.0,0.),(-0.47,0.994,0.018),
            (0.,0.976,0.012),(0.48,0.994,0.),(0.70,1.0,-0.012),(0.89,0.967,-0.10),(1.,0.842,-0.193)];
        for pair in knots.windows(2){
            let(a,wa,ha)=pair[0];let(b,wb,hb)=pair[1];
            if q<=b+0.0001{
                let t=((q-a)/(b-a)).clamp(0.,1.);let k=t*t*(3.-2.*t);
                return (self.half*(wa+(wb-wa)*k),self.top+ha+(hb-ha)*k);
            }
        }
        (self.half*0.842,self.top-0.193)
    }
    // Ends wrap around bumper corners instead of ending in a broad flat board.
    fn end_z(self,z:f32,x:f32,y:f32)->f32{
        let q=((z.abs()/self.length-0.79)/0.21).clamp(0.,1.);
        let corner=(x.abs()/self.half).clamp(0.,1.1);
        let low=(0.45-y).max(0.)*0.28;
        z-z.signum()*q*q*(0.18*corner.powi(3)+low)
    }
    fn sill(self,z:f32)->f32{
        let baseline:f32=if self.radius>0.36{0.265}else{0.177};
        let d=(z.abs()-self.axle).abs();
        let r=self.radius+0.055;
        if d<r{baseline.max(self.radius+(r*r-d*d).max(0.).sqrt())}else{baseline}
    }
    fn side(self,z:f32,j:usize,sign:f32)->Vec3{
        let(w,top)=self.profile(z);
        let bottom=self.sill(z).min(top-0.055);
        let (t,x)=match j{0=>(0.,0.91),1=>(0.20,0.985),2=>(0.53,1.015),3=>(0.84,1.001),_=>(1.,0.906)};
        let xx=sign*w*x;let yy=bottom+(top-bottom)*t;
        vec3(xx,yy,self.end_z(z,xx,yy))
    }
    fn side_normal(self,z:f32,j:usize,sign:f32)->Vec3{
        let y=self.side(z,(j+1).min(4),sign)-self.side(z,j.saturating_sub(1),sign);
        // Longitudinal normals follow the body width, not the arch-cut height.
        let a=self.profile((z-0.014).max(-self.length)).0;
        let b=self.profile((z+0.014).min(self.length)).0;
        let tangent=vec3(sign*(b-a),0.,0.028);
        let n=(y.cross(tangent)*sign).normalize_or_zero();
        let wrap=((z.abs()/self.length-0.83)/0.17).clamp(0.,1.);
        (n+Z*z.signum()*wrap*0.71).normalize_or_zero()
    }
    fn stations(self,lod:u8)->Vec<f32>{
        let n=match lod{2=>18,1=>7,_=>6};
        let mut z=(0..=n).map(|i|-self.length+2.*self.length*i as f32/n as f32).collect::<Vec<_>>();
        let arch=self.radius+0.055;
        let steps=match lod{2=>12,1=>4,_=>4};
        for center in [-self.axle,self.axle]{
            for dir in [-1.,1.]{z.push(center+dir*(arch+0.007));}
            for i in 0..=steps{
                let t=-TAU/4.+TAU*0.5*i as f32/steps as f32;
                z.push(center+arch*0.999*t.sin());
            }
        }
        z.sort_by(f32::total_cmp);z.dedup_by(|a,b|(*a-*b).abs()<0.002);z
    }
}
fn shell(m:&mut Mesh,b:Body,lod:u8){
    let z=b.stations(lod);
    let levels: &[usize]=if lod==2{&[0,1,2,3,4]}else if lod==1{&[0,2,4]}else{&[0,2,4]};
    for p in z.windows(2){
        let(a,d)=(p[0],p[1]);
        for s in [-1.,1.]{
            for l in levels.windows(2){
                let(first,last)=(l[0],l[1]);
                let points=[b.side(a,first,s),b.side(d,first,s),b.side(d,last,s),b.side(a,last,s)];
                let normals=[b.side_normal(a,first,s),b.side_normal(d,first,s),b.side_normal(d,last,s),b.side_normal(a,last,s)];
                m.smooth(points,normals,b.color);
            }
            // Crowned hood, deck and hidden floor under the passenger cell.
            let(w0,h0)=b.profile(a);let(w1,h1)=b.profile(d);
            let slope=|z:f32|{
                let a=b.profile((z-0.03).max(-b.length)).1;let d=b.profile((z+0.03).min(b.length)).1;
                -(d-a)/0.06
            };
            let n=if lod==2{3}else{1};
            let point=|z:f32,w:f32,h:f32,t:f32|{let x=s*w*0.906*t;let y=h+0.042*(1.-t);vec3(x,y,b.end_z(z,x,y))};
            for i in 0..n{
                let u=i as f32/n as f32;let v=(i+1) as f32/n as f32;
                let ps=[point(a,w0,h0,v),point(d,w1,h1,v),point(d,w1,h1,u),point(a,w0,h0,u)];
                let normals=[vec3(s*0.15*v,1.,slope(a)).normalize(),vec3(s*0.15*v,1.,slope(d)).normalize(),vec3(s*0.15*u,1.,slope(d)).normalize(),vec3(s*0.15*u,1.,slope(a)).normalize()];
                m.smooth(ps,normals,b.color);
            }
        }
    }
    for s in [-1.,1.]{
        let z=b.length*s;
        let segments=if lod==2{6}else{2};
        let point=|j:usize,i:usize|{let t=2.*i as f32/segments as f32-1.;
            let side=b.side(z,j,1.);
            let x=side.x*t;
            let y=side.y+if j==4{0.042*(1.-t.abs())}else{0.};
            vec3(x,y,b.end_z(z,x,y))
        };
        let normal=|v:Vec3|vec3(v.x/b.half*0.65,if v.y<0.42{-0.14}else{0.14},s).normalize();
        // Match every edge vertex of the side loft. No cracks or gaps at ends.
        for pair in levels.windows(2){for i in 0..segments{
            let(a,d)=(pair[0],pair[1]);
            let pts=[point(a,i),point(a,i+1),point(d,i+1),point(d,i)];
            m.smooth(pts,pts.map(normal),b.color);
        }}
    }
    // Recessed undertray, inside the wheel track and above the asphalt.
    m.block(vec3(0.,b.radius*0.75,0.),vec3(b.half*1.48,0.11,b.length*1.79),BLACK);
    // Wheel arch inner liners. Their radius is slightly larger than the tyre.
    for axle in [-b.axle,b.axle]{for sign in [-1.,1.]{
        let r=b.radius+0.055;let n=if lod==2{12}else{6};
        for i in 0..n{
            let pt=|j|{let a=-TAU/4.+TAU*0.5*j as f32/n as f32;vec3(0.,b.radius+r*a.cos(),axle+r*a.sin())};
            let a=pt(i);let c=pt(i+1);
            let w=b.profile((a.z+c.z)*0.5).0;
            quad(m,[a+X*sign*w*0.91,c+X*sign*w*0.91,c+X*sign*w*0.64,a+X*sign*w*0.64],BLACK);
        }
    }}
}
fn cabin(m:&mut Mesh,b:Body,lod:u8){
    let lower=|t:f32,s:f32|{let z=b.rear_base+(b.front_base-b.rear_base)*t;let(w,h)=b.profile(z);vec3(s*w*0.854,h+0.012,z)};
    let upper=|t:f32,s:f32|{let z=b.rear_roof+(b.front_roof-b.rear_roof)*t;vec3(s*b.half*(0.744-0.018*(2.*t-1.).abs()),b.roof-0.06*(2.*t-1.).abs().powi(2),z)};
    // Two solid sloped windscreens with true inset black seals.
    for (t,zsign) in [(0.,-1.),(1.,1.)]{
        let(a,d,c,e)=(lower(t,-1.),lower(t,1.),upper(t,1.),upper(t,-1.));
        quad(m,[a,d,c,e],BLACK);
        let at=|u:f32,v:f32|a.lerp(d,u).lerp(e.lerp(c,u),v)+Z*zsign*0.006;
        quad(m,[at(0.043,0.07),at(0.957,0.07),at(0.952,0.94),at(0.048,0.94)],WINDOW);
        if lod==2&&t==1.{
            for x in [0.32,0.69]{let p=at(x,0.112);let q=at(x+0.21,0.152);line(m,p,q,0.009,BLACK);}
        }
    }
    // Raised curved aluminium roof, smoothed along the transverse crown.
    let steps=if lod==2{5}else{2};
    for i in 0..steps{
        let a=i as f32/steps as f32;let d=(i+1) as f32/steps as f32;
        for s in [-1.,1.]{
            let p=upper(a,s);let q=upper(d,s);
            let r=vec3(0.,q.y+0.048,q.z);let t=vec3(0.,p.y+0.048,p.z);
            m.smooth([p,q,r,t],[vec3(s*0.28,0.96,0.),vec3(s*0.28,0.96,0.),Y,Y],b.color);
        }
    }
    for s in [-1.,1.]{
        let point=|t:f32,v:f32,off:f32|lower(t,s).lerp(upper(t,s),v)+X*s*off;
        quad(m,[point(0.,0.,0.),point(1.,0.,0.),point(1.,1.,0.),point(0.,1.,0.)],BLACK);
        let panes=if lod==0{vec![(0.075,0.925)]}else{vec![(0.09,0.43),(0.49,0.91)]};
        for (a,d) in panes{
            quad(m,[point(a,0.062,0.008),point(d,0.062,0.008),point(d,0.93,0.008),point(a,0.93,0.008)],WINDOW);
        }
        // A-pillars and C-pillars of painted metal, thin window surrounds.
        for (a,d) in [(0.,0.065),(0.93,1.)]{quad(m,[point(a,0.,0.014),point(d,0.,0.014),point(d,1.,0.014),point(a,1.,0.014)],b.color);}
        if lod>0{
            quad(m,[point(0.065,0.016,0.017),point(0.93,0.016,0.017),point(0.93,0.035,0.017),point(0.065,0.035,0.017)],METAL);
            // Door latches and thin shut lines follow the body shoulder.
            for z in [-0.48,0.58]{
                let w=b.profile(z).0;
                let y=b.top-0.10;
                m.block(vec3(s*(w*1.012+0.017),y,z),vec3(0.027,0.042,0.159),BLACK);
                m.block(vec3(s*(w*1.012+0.031),y+0.004,z),vec3(0.022,0.024,0.118),b.color);
            }
        }
        if lod>0{
            let z0=-b.axle+b.radius+0.085;let z1=b.axle-b.radius-0.085;
            for i in 0..5{
                let a=z0+(z1-z0)*i as f32/5.;let d=z0+(z1-z0)*(i+1) as f32/5.;
                let p=b.side(a,0,s);let q=b.side(d,0,s);
                let p=p+X*s*0.006;let q=q+X*s*0.006;
                quad(m,[p,q,q+Y*0.042,p+Y*0.042],BLACK);
            }
        }
        if lod==2{
            for z in [-0.37,0.87]{
                let top=b.side(z,3,s);let low=b.side(z,1,s);let middle=b.side(z,2,s);
                for (a,d) in [(low,middle),(middle,top)]{
                    let a=a+X*s*0.008;let d=d+X*s*0.008;
                    quad(m,[a-Z*0.003,a+Z*0.003,d+Z*0.003,d-Z*0.003],tint(b.color,0.48));
                }
            }
            // Mirror stem and rounded housing with actual rear-facing glass.
            let at=point(0.89,0.13,0.027);
            let shell=at+X*s*0.124+Y*0.065;
            m.beam(at,shell,0.035,0.052,BLACK);
            m.oval(shell,vec3(0.123,0.082,0.107),b.color,8);
            rect(m,shell-Z*0.100,X*0.089,Y*0.057,mat(GLASS,0x9bafb9));
        }
    }
}
fn torus_ring(m:&mut Mesh,center:Vec3,sign:f32,r:f32,x0:f32,x1:f32,r0:f32,r1:f32,n:usize,col:u32){
    let ring=|i:usize|{let a=TAU*i as f32/n as f32;Y*a.cos()+Z*a.sin()};
    for i in 0..n{
        let a=ring(i);let d=ring(i+1);
        let p=[center+X*sign*x0+a*r*r0,center+X*sign*x0+d*r*r0,center+X*sign*x1+d*r*r1,center+X*sign*x1+a*r*r1];
        let axial=(r0-r1)*r/(x1-x0).abs().max(0.014);
        let n=[(a+X*sign*axial).normalize(),(d+X*sign*axial).normalize(),(d+X*sign*axial).normalize(),(a+X*sign*axial).normalize()];
        m.smooth(p,n,col);
    }
}
fn wheel(m:&mut Mesh,b:Body,z:f32,s:f32,lod:u8){
    let center=vec3(s*(b.half-0.120),b.radius,z);
    let n=match lod{2=>22,1=>10,_=>8};let r=b.radius;
    let ring=|i:usize|{let a=TAU*i as f32/n as f32;Y*a.cos()+Z*a.sin()};
    // Tire actually spans its axle width, with curved shoulder and sidewall.
    let rings:&[(f32,f32,f32,f32)]=if lod==2{
        &[(-0.105,-0.085,0.90,1.),(-0.085,0.085,1.,1.),(0.085,0.111,1.,0.92),(0.111,0.116,0.92,0.68)]
    }else{&[(-0.105,0.085,1.,1.),(0.085,0.116,1.,0.68)]};
    for &(a,d,u,v) in rings{torus_ring(m,center,s,r,a,d,u,v,n,RUBBER);}
    let face=center+X*s*0.115;
    for i in 0..n{
        let(a,d)=(ring(i),ring(i+1));
        m.tri(face-X*s*0.022,face-X*s*0.022+a*r*0.67,face-X*s*0.022+d*r*0.67,DISC);
        quad(m,[face+a*r*0.68,face+d*r*0.68,face+d*r*0.60,face+a*r*0.60],RIM);
    }
    if lod>0{
        let spokes=if lod==2{7}else{5};
        for i in 0..spokes{
            let a=TAU*i as f32/spokes as f32;let v=Y*a.cos()+Z*a.sin();let t=X.cross(v);
            let hub=face+X*s*0.005;
            let root=hub+v*r*0.155;let end=face+v*r*0.61;
            quad(m,[root-t*r*0.077,root+t*r*0.077,end+t*r*0.042,end-t*r*0.042],RIM);
            if lod==2{
                quad(m,[root-t*r*0.077-X*s*0.018,root-t*r*0.077,end-t*r*0.042,end-t*r*0.042-X*s*0.018],METAL);
            }
        }
        for i in 0..n{
            let a=ring(i)*r*0.19;let d=ring(i+1)*r*0.19;
            m.tri(face+X*s*0.012,face+X*s*0.012+a,face+X*s*0.012+d,RIM);
        }
        if lod==2{
            for i in 0..5{let a=i as f32*TAU/5.;let p=face+X*s*0.019+(Y*a.cos()+Z*a.sin())*r*0.109;
                m.block(p,vec3(0.012,0.017,0.017),METAL);}
        }
    }else{
        for i in 0..n{m.tri(face+X*s*0.003,face+ring(i)*r*0.60,face+ring(i+1)*r*0.60,RIM);}
    }
}
fn lamps_and_trim(m:&mut Mesh,b:Body,lod:u8){
    for s in [-1.,1.]{
        let z=b.length*s;
        let(w,h)=b.profile(z);
        let front=s>0.;
        let y=if front{h-0.08}else{h-0.105};
        let face=|x:f32,y:f32,depth:f32|vec3(x,y,b.end_z(z,x,y)+s*depth);
        let grille_top=if front{(y-0.047).min(0.54+(b.radius-0.337)*1.6)}else{0.36};
        let grille_bottom=if b.radius>0.36{0.32}else{0.235};
        let g=if front{w*0.48}else{w*0.64};
        // Lower air intake separated by a body-coloured bumper beam.
        let grille=|m:&mut Mesh,x:f32,lo:f32,hi:f32,c:u32,offset:f32|{
            let steps=if lod==2{6}else{2};
            for i in 0..steps{
                let a=-1.+2.*i as f32/steps as f32;let d=-1.+2.*(i+1) as f32/steps as f32;
                quad(m,[face(a*x*0.89,lo,offset),face(d*x*0.89,lo,offset),face(d*x,hi,offset),face(a*x,hi,offset)],c);
            }
        };
        if front{
            grille(m,g*1.22,grille_bottom,grille_bottom+0.091,BLACK,0.016);
            let upper_lo=grille_bottom+0.132;
            grille(m,g,upper_lo,grille_top.max(upper_lo+0.07),BLACK,0.017);
            if lod==2{
                for i in 0..3{
                    let yy=upper_lo+(grille_top.max(upper_lo+0.07)-upper_lo)*(i+1) as f32/4.;
                    grille(m,g*0.96,yy-0.005,yy+0.005,METAL,0.027);
                }
            }
        }else{grille(m,g,grille_bottom,grille_top.max(grille_bottom+0.06),BLACK,0.014);}

        // Two separate sculpted lamp housings, narrower inner LED signature.
        for side in [-1.,1.]{
            // Tessellate the curved fascia so the lamp housing can never
            // intersect the bumper's rounded end surface.
            let c=if front{LIGHT}else{RED};
            let patch=|m:&mut Mesh,lo:f32,hi:f32,a:f32,d:f32,offset:f32,col:u32|{
                let steps=if lod==2{4}else{2};
                for i in 0..steps{
                    let u=a+(d-a)*i as f32/steps as f32;let v=a+(d-a)*(i+1) as f32/steps as f32;
                    let point=|t:f32,h:f32|face(side*w*t,y+h+0.061*(t-0.43),offset);
                    quad(m,[point(u,lo),point(v,lo),point(v,hi),point(u,hi)],col);
                }
            };
            patch(m,-0.083,0.040,0.38,0.93,0.033,BLACK);
            patch(m,-0.068,0.028,0.414,0.90,0.044,c);
            if lod==2{
                // Separate dark projector cup, headlamp lens and white DRL strip.
                if front{
                    patch(m,-0.055,-0.017,0.68,0.86,0.050,mat(CHROME,0x697e8c));
                    patch(m,-0.045,-0.023,0.74,0.83,0.058,mat(HEAD,0xcbdcea));
                    patch(m,0.010,0.021,0.43,0.90,0.057,mat(HEAD,0xf4fcff));
                    patch(m,-0.056,-0.028,0.869,0.90,0.058,mat(AMBER,0xdb8522));
                    // A pair of subtle lower outer bumper air intakes.
                    let yy=grille_bottom+0.04;
                    quad(m,[face(side*w*0.66,yy-0.035,0.031),face(side*w*0.90,yy-0.028,0.031),
                       face(side*w*0.86,yy+0.046,0.031),face(side*w*0.63,yy+0.035,0.031)],BLACK);
                }else{
                    patch(m,-0.010,0.010,0.43,0.90,0.057,mat(TAIL,0xfb3124));
                    patch(m,-0.059,-0.037,0.47,0.63,0.057,WHITE);
                }
            }
            if !front && lod>0{
                let exhaust=face(side*w*0.78,grille_bottom+0.019,0.041);
                rect(m,exhaust,X*0.075,Y*0.034,METAL);
                rect(m,exhaust+Z*s*0.005,X*0.058,Y*0.022,BLACK);
            }
        }
        // Flush plate recess, readable individual characters at close range.
        let at=face(0.,if front{grille_bottom+0.075}else{0.48},0.036);
        rect(m,at,X*0.266,Y*0.071,BLACK);
        rect(m,at+Z*s*0.006,X*0.243,Y*0.055,WHITE);
        if lod==2{
            for i in 0..6{
                let x=-0.178+i as f32*0.071;
                let p=at+X*x+Z*s*0.011;
                let mask=[0b1110111,0b1011011,0b0111111,0b1100110,0b1101101,0b1111001][(i+(b.color as usize&3))%6];
                let segments=[(Y*0.032,X*0.018,Y*0.003),(Vec3::ZERO,X*0.018,Y*0.003),(-Y*0.032,X*0.018,Y*0.003),
                    (X*0.019+Y*0.015,X*0.003,Y*0.014),(X*0.019-Y*0.015,X*0.003,Y*0.014),
                    (-X*0.019+Y*0.015,X*0.003,Y*0.014),(-X*0.019-Y*0.015,X*0.003,Y*0.014)];
                for (k,(d,u,v)) in segments.into_iter().enumerate(){if (mask>>k)&1!=0{rect(m,p+d,u,v,BLACK);}}
            }
        }
    }
}
// Distant cars: real closed silhouettes and distinct roof lines rather than
// crossed billboards. Only ~150 triangles, no hidden fine wheel geometry.
fn distant(m:&mut Mesh,b:Body){
    let z=[-b.length,-b.length*0.76,0.,b.length*0.76,b.length];
    let ring=|z:f32|{
        let(w,h)=b.profile(z);let y=if b.radius>0.36{0.29}else{0.22};
        [vec3(-w*0.92,y,z),vec3(-w,h-0.075,z),vec3(-w*0.86,h,z),vec3(w*0.86,h,z),vec3(w,h-0.075,z),vec3(w*0.92,y,z)]
    };
    for pair in z.windows(2){
        let a=ring(pair[0]);let d=ring(pair[1]);
        for i in 0..5{quad(m,[a[i],d[i],d[i+1],a[i+1]],b.color);}
    }
    for zz in [-b.length,b.length]{
        let p=ring(zz);
        for i in 1..5{m.tri(p[0],p[i],p[i+1],b.color);}
        let(w,h)=b.profile(zz);
        for sign in [-1.,1.]{
            rect(m,vec3(sign*w*0.68,h-0.084,zz+zz.signum()*0.009),X*w*0.22,Y*0.043,if zz>0.{LIGHT}else{RED});
        }
    }
    // Four window facets, roof and pillars at the same true body coordinates.
    cabin(m,b,0);
    for z in [-b.axle,b.axle]{for s in [-1.,1.]{
        let c=vec3(s*(b.half-0.025),b.radius,z);
        let n=6;
        for i in 0..n{
            let ring=|j|{let a=j as f32*TAU/n as f32;Y*a.cos()+Z*a.sin()};
            m.tri(c,c+ring(i)*b.radius,c+ring(i+1)*b.radius,RUBBER);
            let f=c+X*s*0.008;
            m.tri(f,f+ring(i)*b.radius*0.63,f+ring(i+1)*b.radius*0.63,RIM);
        }
    }}
}
pub fn mesh(id:usize,lod:u8)->Mesh{
    let b=body(id);let mut m=Mesh::default();
    if lod==0{distant(&mut m,b);return m}
    shell(&mut m,b,lod);cabin(&mut m,b,lod);lamps_and_trim(&mut m,b,lod);
    for z in [-b.axle,b.axle]{for s in [-1.,1.]{wheel(&mut m,b,z,s,lod);}}
    m
}
pub fn contact_mesh()->Mesh{
    let mut m=Mesh::default();
    let ps=[vec3(-1.18,0.027,-2.55),vec3(1.18,0.027,-2.55),vec3(1.18,0.027,2.55),vec3(-1.18,0.027,2.55)];
    let uv=[[0,0],[255,0],[255,255],[0,255]];
    for i in [0,1,2,0,2,3]{let mut v=Vertex::new(ps[i],Y,0);v.c=[uv[i][0],uv[i][1],0,CONTACT];m.0.push(v);}
    m
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn all_traffic_models_have_round_wheels_and_bounded_lods(){
        for id in 0..MODELS{
            let b=body(id);let a=mesh(id,2);let mid=mesh(id,1);let far=mesh(id,0);
            assert!(a.0.len()<15000 && mid.0.len()<a.0.len() && far.0.len()<750 && far.0.len()<mid.0.len(),"{id}: {}/{}/{}",a.0.len(),mid.0.len(),far.0.len());
            for v in &a.0{
                let p=Vec3::from(v.p);
                assert!(p.is_finite() && p.y>=-0.002 && p.y<=b.roof+0.065 && p.z.abs()<=b.length+0.08);
                if v.c[3]==TIRE{assert!(p.x.abs()<1.0);}
            }
            for mat in [PAINT,GLASS,TIRE,ALLOY,HEAD,TAIL]{assert!(a.0.iter().any(|v|v.c[3]==mat));}
            eprintln!("Traffic model {id}: near/mid/far triangles {}/{}/{}",a.0.len()/3,mid.0.len()/3,far.0.len()/3);
        }
    }
}
