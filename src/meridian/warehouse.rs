//! Port industrial architecture. Each mesh fits the exact pre-existing
//! rectangular parcel/collision envelope. Facade recesses are visual only;
//! closed loading shutters never suggest a driveable interior.
use super::*;
const SIDING:u32=173<<24;
const SHUTTER:u32=174<<24;
const ROOF:u32=175<<24;
const CONCRETE:u32=176<<24;
const GLASS:u32=177<<24;
const TRIM:u32=178<<24;
const MARK:u32=179<<24;
const RUBBER:u32=180<<24;
const APRON:u32=181<<24;
const LIGHT:u32=115<<24;
const FRAME:u32=TRIM|0x333e45;
const GALV:u32=TRIM|0x8a9ba4;
const WHITE:u32=MARK|0xe3e8e7;
const YELLOW:u32=MARK|0xf0ad35;

#[derive(Clone,Copy)]
struct Face{ o:Vec3,u:Vec3,n:Vec3,w:f32 }
impl Face{
    fn at(self,x:f32,y:f32,d:f32)->Vec3{self.o+self.u*x+Y*y+self.n*d}
    fn axis(self)->i8{if self.u.x.abs()>0.5{1}else{2}}
    fn rect(self,m:&mut Mesh,a:f32,b:f32,y0:f32,y1:f32,d:f32,paint:u32){
        if b-a<0.004||y1-y0<0.004{return}
        let p=[self.at(a,y0,d),self.at(b,y0,d),self.at(b,y1,d),self.at(a,y1,d)];
        skin(m,p,paint,self.axis());
    }
    fn box_at(self,m:&mut Mesh,x:f32,y:f32,d:f32,w:f32,h:f32,depth:f32,paint:u32){
        m.obb(self.at(x,y,d),self.u*w,Y*h,self.n*depth,paint);
    }
    fn opening(self,m:&mut Mesh,a:f32,b:f32,y0:f32,y1:f32,depth:f32,paint:u32){
        let [aa,bb,cc,dd]=[self.at(a,y0,0.),self.at(b,y0,0.),self.at(b,y1,0.),self.at(a,y1,0.)];
        let t=self.n*depth;
        for p in [[aa,bb,bb-t,aa-t],[dd,dd-t,cc-t,cc],[aa,aa-t,dd-t,dd],[bb,cc,cc-t,bb-t]]{
            skin(m,p,paint,self.axis());
        }
    }
}
fn skin(m:&mut Mesh,p:[Vec3;4],paint:u32,axis:i8){
    let start=m.0.len();m.quad(p[0],p[1],p[2],p[3],paint);
    for v in &mut m.0[start..]{v.n[3]=axis;}
}
fn skin_tri(m:&mut Mesh,a:Vec3,b:Vec3,c:Vec3,paint:u32,axis:i8){
    let start=m.0.len();m.tri(a,b,c,paint);
    for v in &mut m.0[start..]{v.n[3]=axis;}
}
fn cladding(m:&mut Mesh,f:Face,a:f32,b:f32,lo:f32,hi:f32,col:u32,lod:u8){
    if b-a<0.02||hi-lo<0.02{return}
    if lod<2 {f.rect(m,a,b,lo,hi,0.,col);return;}
    // Recessed carrier and the actual insulated metal panel faces. The
    // coarse joint cap gives silhouette depth; fine ribs are photo-normal
    // mapped rather than adding thousands of subpixel faces per warehouse.
    f.rect(m,a,b,lo,hi,-0.055,FRAME);
    let pieces=((b-a)/3.6).ceil().max(1.) as usize;
    for i in 0..pieces {
        let x=a+(b-a)*i as f32/pieces as f32;
        let y=a+(b-a)*(i+1) as f32/pieces as f32;
        let g=if lod==2{0.021}else{0.012};
        f.rect(m,x+if i==0{0.}else{g},y-if i+1==pieces{0.}else{g},lo,hi,0.,col);
        if i>0 && lod==2{
            f.box_at(m,x,(lo+hi)*0.5,0.017,0.048,hi-lo,0.070,GALV);
        }
    }
}
fn concrete(m:&mut Mesh,f:Face,a:f32,b:f32,hi:f32,lod:u8){
    if hi<0.04{return}
    if lod<2{f.rect(m,a,b,0.,hi,0.,CONCRETE|0xa29c90);return;}
    f.rect(m,a,b,0.,hi,-0.045,FRAME);
    let pieces=((b-a)/4.8).ceil().max(1.) as usize;
    for i in 0..pieces {
        let x=a+(b-a)*i as f32/pieces as f32;
        let y=a+(b-a)*(i+1) as f32/pieces as f32;
        f.rect(m,x+if i==0{0.}else{0.015},y-if i+1==pieces{0.}else{0.015},0.,hi,0.,CONCRETE|0xb6b0a3);
    }
    f.box_at(m,(a+b)*0.5,hi-0.035,0.022,b-a,0.095,0.095,GALV);
}
fn glazing(m:&mut Mesh,f:Face,a:f32,b:f32,lo:f32,hi:f32,lod:u8,seed:u32){
    f.opening(m,a,b,lo,hi,0.17,FRAME);
    let glass=GLASS|if seed%4==0{0x71858b}else{0x4b697c};
    f.rect(m,a,b,lo,hi,-0.17,glass);
    if lod==0{return}
    let mid=(a+b)*0.5;
    for y in [lo+0.055,hi-0.055]{f.box_at(m,mid,y,-0.035,b-a,0.11,0.15,GALV);}
    for x in [a+0.06,b-0.06]{f.box_at(m,x,(lo+hi)*0.5,-0.035,0.12,hi-lo,0.15,GALV);}
    let pieces=((b-a)/if lod==2{1.50}else{3.}).ceil() as usize;
    for i in 1..pieces{
        let x=a+(b-a)*i as f32/pieces as f32;
        f.box_at(m,x,(lo+hi)*0.5,-0.085,0.060,hi-lo,0.090,FRAME);
    }
    if lod==2{f.box_at(m,mid,lo-0.04,0.06,b-a+0.20,0.09,0.25,GALV);}
}
fn clerestory(m:&mut Mesh,f:Face,lo:f32,h:f32,col:u32,lod:u8,seed:u32){
    let y0=lo.max(0.3);
    let y1=(y0+1.25).min(h-1.05);
    if y1-y0<0.3{cladding(m,f,-f.w,f.w,lo,h,col,lod);return;}
    let modules=(2.*f.w/9.6).round().max(2.) as usize;
    let step=2.*f.w/modules as f32;
    let mut a=-f.w;
    for i in 0..modules{
        let c=-f.w+(i as f32+0.5)*step;
        let w=(step*0.67).min(6.);
        let left=c-w*0.5;let right=c+w*0.5;
        cladding(m,f,a,left,y0,y1,col,lod);
        glazing(m,f,left,right,y0,y1,lod,seed.wrapping_add(i as u32));
        a=right;
    }
    cladding(m,f,a,f.w,y0,y1,col,lod);
    cladding(m,f,-f.w,f.w,y1,h,col,lod);
}
fn bay(m:&mut Mesh,f:Face,c:f32,half:f32,lo:f32,hi:f32,lod:u8,num:usize,door:u32){
    let a=c-half;let b=c+half;
    f.opening(m,a,b,lo,hi,0.32,FRAME);
    f.rect(m,a,b,lo,hi,-0.32,FRAME);
    // Sectional loading door: horizontal seals reveal the dark backing.
    let strips=if lod==2{8}else{1};
    for i in 0..strips{
        let va=lo+(hi-lo)*i as f32/strips as f32;
        let vb=lo+(hi-lo)*(i+1) as f32/strips as f32;
        f.rect(m,a+0.08,b-0.08,va+0.012,vb-0.012,-0.265,door);
        if lod==2&&i>0{f.box_at(m,c,va,-0.237,b-a-0.16,0.025,0.045,FRAME);}
    }
    if lod==0{return;}
    for x in [a+0.075,b-0.075]{
        f.box_at(m,x,(lo+hi)*0.5,-0.085,0.15,hi-lo,0.23,GALV);
    }
    f.box_at(m,c,hi-0.065,-0.08,2.*half,0.13,0.21,FRAME);
    f.box_at(m,c,lo,0.025,2.*half,0.15,0.18,GALV);
    // Dock seals and bumpers are mounted to the building, not the roadway.
    if lod==2{
        for s in [-1.,1.]{
            f.box_at(m,c+s*(half+0.11),(lo+hi)*0.5,0.11,0.30,hi-lo+0.13,0.27,RUBBER|0x232a2d);
            f.box_at(m,c+s*(half-0.32),(lo-0.28).max(0.31),0.11,0.43,0.53,0.23,RUBBER|0x2a3035);
            f.box_at(m,c+s*(half+0.26),(lo-0.20).max(0.35),0.055,0.08,0.64,0.12,YELLOW);
            // Flush guide rails and upper hood support.
            f.box_at(m,c+s*(half-0.13),hi+0.37,0.34,0.10,0.60,0.69,FRAME);
        }
        f.box_at(m,c,hi+0.06,0.16,2.*half+0.36,0.29,0.33,RUBBER|0x293034);
        // Hood is safely above the car and slopes away from the door.
        let q=hi+0.69;let w=half+0.42;
        skin(m,[f.at(c-w,q,0.04),f.at(c+w,q,0.04),f.at(c+w,q-0.21,1.18),f.at(c-w,q-0.21,1.18)],ROOF|0x7b8b93,if f.axis()==1{3}else{4});
        skin(m,[f.at(c-w,q-0.11,0.04),f.at(c-w,q-0.32,1.18),f.at(c+w,q-0.32,1.18),f.at(c+w,q-0.11,0.04)],FRAME,f.axis());
        f.box_at(m,c,q-0.29,1.18,w*2.,0.24,0.10,FRAME);
        let z=q-0.36;
        f.box_at(m,c,z,0.59,0.94,0.16,0.28,FRAME);
        f.box_at(m,c,z-0.088,0.59,0.75,0.025,0.18,LIGHT|0xffebc4);
        // Separate real task light above bay number.
        f.box_at(m,c+half+0.52,hi-0.30,0.10,0.20,0.39,0.22,FRAME);
        f.box_at(m,c+half+0.52,hi-0.22,0.231,0.13,0.12,0.028,LIGHT|0x75d77c);
        // A small real door handle (not baked into the texture).
        f.box_at(m,c+half*0.67,lo+0.62,-0.17,0.23,0.08,0.15,GALV);
    }
    let label=format!("{:02}",num%100);
    f.box_at(m,c+half+0.61,hi-0.72,0.07,0.76,0.57,0.12,FRAME);
    stencil(m,f,c+half+0.61,hi-0.72,0.145,0.058,&label,WHITE);
}
fn beam(m:&mut Mesh,a:Vec3,b:Vec3,r:f32,paint:u32){
    let v=b-a; if v.length_squared()<1e-5{return}
    let u=v.normalize().cross(if v.normalize().dot(Y).abs()>0.9{X}else{Y}).normalize();
    m.obb((a+b)*0.5,v,u*r,v.normalize().cross(u)*r,paint);
}
fn downpipe(m:&mut Mesh,f:Face,x:f32,h:f32,lod:u8){
    if lod==0{return}
    let a=f.at(x,h-0.12,0.15);let b=f.at(x,0.26,0.15);
    m.pipe(a,b,0.075,0.075,GALV,if lod==2{8}else{5});
    if lod==2{
        m.pipe(b,b+f.n*0.18-Y*0.08,0.076,0.074,GALV,8);
        for y in (2..h as i32).step_by(3){
            let t=f.at(x,y as f32,0.15);
            m.pipe(t-Y*0.032,t+Y*0.032,0.093,0.093,FRAME,8);
            f.box_at(m,x,y as f32,0.06,0.17,0.075,0.10,FRAME);
        }
    }
}
fn personnel(m:&mut Mesh,f:Face,c:f32,lod:u8){
    if lod==0{return}
    let a=c-0.62;let b=c+0.62;
    f.opening(m,a,b,0.05,2.25,0.15,FRAME);
    f.rect(m,a+0.04,b-0.04,0.08,2.21,-0.13,TRIM|0x5d717c);
    for x in [a,b]{f.box_at(m,x,1.15,0.04,0.09,2.30,0.16,GALV);}
    f.box_at(m,c,2.25,0.04,1.36,0.10,0.16,GALV);
    if lod==2{
        f.box_at(m,c+0.42,1.05,-0.025,0.16,0.08,0.17,GALV);
        f.box_at(m,c,2.53,0.16,0.54,0.18,0.27,FRAME);
        f.box_at(m,c,2.425,0.16,0.39,0.025,0.19,LIGHT|0xffe2b0);
    }
}
// Legible original industrial enamel plates, no borrowed branding. Stencil
// lettering is real geometry made from horizontal stroke runs.
pub(super) fn glyph(c:char)->[u8;7]{
    match c{
        '0'=>[14,17,19,21,25,17,14],'1'=>[4,12,4,4,4,4,14],
        '2'=>[14,17,1,2,4,8,31],'3'=>[30,1,1,14,1,1,30],
        '4'=>[2,6,10,18,31,2,2],'5'=>[31,16,16,30,1,1,30],
        '6'=>[14,16,16,30,17,17,14],'7'=>[31,1,2,4,8,8,8],
        '8'=>[14,17,17,14,17,17,14],'9'=>[14,17,17,15,1,1,14],
        'M'=>[17,27,21,21,17,17,17],'E'=>[31,16,16,30,16,16,31],
        'R'=>[30,17,17,30,20,18,17],'I'=>[31,4,4,4,4,4,31],
        'D'=>[30,17,17,17,17,17,30],'A'=>[14,17,17,31,17,17,17],
        'N'=>[17,25,21,19,17,17,17],'F'=>[31,16,16,30,16,16,16],
        'G'=>[14,17,16,23,17,17,15],'H'=>[17,17,17,31,17,17,17],
        'T'=>[31,4,4,4,4,4,4],'L'=>[16,16,16,16,16,16,31],
        'O'=>[14,17,17,17,17,17,14],'S'=>[15,16,16,14,1,1,30],
        'C'=>[14,17,16,16,16,17,14],'U'=>[17,17,17,17,17,17,14],
        'B'=>[30,17,17,30,17,17,30],'W'=>[17,17,17,21,21,21,10],
        '-'=>[0,0,0,31,0,0,0],_=>[0;7],
    }
}
fn stencil(m:&mut Mesh,f:Face,c:f32,y:f32,d:f32,s:f32,text:&str,paint:u32){
    let x0=c-(text.chars().count() as f32*6.-1.)*s*0.5;
    for (i,ch) in text.chars().enumerate(){
        let rows=glyph(ch);
        for (row,bits) in rows.into_iter().enumerate(){
            let mut col=0;
            while col<5{
                if bits&(1<<(4-col))==0{col+=1;continue;}
                let first=col;
                while col<5&&bits&(1<<(4-col))!=0{col+=1;}
                let a=x0+(i as f32*6.+first as f32)*s;
                let b=x0+(i as f32*6.+col as f32)*s;
                let hi=y+(3.5-row as f32)*s;
                f.rect(m,a,b,hi-s,hi,d,paint);
            }
        }
    }
}
fn sign(m:&mut Mesh,f:Face,h:f32,seed:u32,lod:u8){
    let kind=seed%3;
    let text=match kind{0=>"MERIDIAN",1=>"FREIGHT",_=>"LOGISTICS"};
    let subtitle=format!("HALL-{:02}",seed%98+1);
    let c=-f.w*0.52;
    let cy=h-0.69;
    let w=(text.len() as f32*6.*0.12+0.72).min(f.w*0.8);
    f.box_at(m,c,cy,0.075,w,1.02,0.17,FRAME);
    if lod>0{stencil(m,f,c,cy,0.17,0.112,text,WHITE);}
    if lod>0&&h>=10.5{
        f.box_at(m,c,cy-1.22,0.06,w*0.66,0.70,0.14,TRIM|0x657983);
        stencil(m,f,c,cy-1.22,0.14,0.088,&subtitle,WHITE);
    }
}
fn facade(m:&mut Mesh,f:Face,h:f32,col:u32,front:bool,lod:u8,seed:u32){
    let plinth:f32=if seed%3==0{1.42}else{0.92};
    let door=SHUTTER|[0x687e8b,0x99a6a8,0x617981,0x827769][(seed>>8) as usize%4];
    let low:f32=if front {1.04}else{0.10};
    let high:f32=if front{5.25}else{4.55};
    let bays=if front{(f.w*2./11.4).floor().max(2.) as usize}else{2};
    let step=2.*f.w/bays as f32;
    let half=if front{2.18}else{2.05};
    let mut a=-f.w;
    for i in 0..bays{
        let c=-f.w+(i as f32+0.5)*step;
        let l=c-half;let r=c+half;
        // Actual walls stop at the jambs; no two coincident full wall planes.
        concrete(m,f,a,l,plinth.min(high),lod);
        cladding(m,f,a,l,plinth.min(high),high,col,lod);
        if low>0.12{concrete(m,f,l,r,low,lod);}
        else{f.rect(m,l,r,0.,low,0.,CONCRETE|0x9a9e9f);}
        bay(m,f,c,half,low,high,lod,i+1,door);
        a=r;
    }
    concrete(m,f,a,f.w,plinth.min(high),lod);
    cladding(m,f,a,f.w,plinth.min(high),high,col,lod);
    let sill=(high+1.20).min(h-2.55);
    cladding(m,f,-f.w,f.w,high,sill,col,lod);
    clerestory(m,f,sill,h,col,lod,seed);
    // Full fascia, gutter channel and pilasters at panel expansion joints.
    if lod>0{
        f.box_at(m,0.,h-0.10,0.09,f.w*2.,0.23,0.24,FRAME);
        f.box_at(m,0.,h-0.47,0.065,f.w*2.-0.3,0.21,0.12,TRIM|[0x3d6c7e,0x986c44,0x547b76][seed as usize%3]);
        for s in [-1.,1.]{
            f.box_at(m,s*(f.w-0.07),h*0.5,0.05,0.23,h,0.20,GALV);
            downpipe(m,f,s*(f.w-0.48),h,lod);
        }
        if front&&lod==2{
            // Separate access entry in the end segment; inset here is behind
            // a small area of the facade that is intentionally panelled.
            // Use a projected closed service door instead of overlapping an
            // opening in the load-bearing facade.
            let c=-f.w+1.05;
            f.box_at(m,c,1.15,0.05,1.07,2.25,0.13,FRAME);
            f.box_at(m,c,1.15,0.126,0.90,2.10,0.035,TRIM|0x67777e);
            f.box_at(m,c+0.32,1.06,0.18,0.14,0.08,0.16,GALV);
            f.box_at(m,c,2.49,0.13,0.54,0.17,0.27,FRAME);
            f.box_at(m,c,2.39,0.13,0.39,0.025,0.18,LIGHT|0xffe2b0);
        }
    }
    if front{sign(m,f,h,seed,lod);}
}
fn side(m:&mut Mesh,f:Face,h:f32,col:u32,lod:u8,seed:u32){
    // Loading-side walls remain interesting even when the player drives
    // along the long, formerly blank elevation.
    let plinth:f32=if seed%3==0{1.42}else{0.92};
    let door=if seed%4==0{Some(-f.w+2.0)}else{None};
    if let Some(c)=door{
        concrete(m,f,-f.w,c-0.62,plinth,lod);
        concrete(m,f,c+0.62,f.w,plinth,lod);
        cladding(m,f,-f.w,c-0.62,plinth,2.25,col,lod);
        cladding(m,f,c+0.62,f.w,plinth,2.25,col,lod);
        if lod==0 {f.rect(m,c-0.62,c+0.62,0.,2.25,0.,FRAME);}else{personnel(m,f,c,lod);}
        cladding(m,f,-f.w,f.w,2.25,5.45,col,lod);
    }else{
        concrete(m,f,-f.w,f.w,plinth,lod);
        cladding(m,f,-f.w,f.w,plinth,5.45,col,lod);
    }
    clerestory(m,f,5.45,h,col,lod,seed);
    if lod>0{
        for i in 1..((f.w*2./12.).ceil() as usize){
            let x=-f.w+2.*f.w*i as f32/(f.w*2./12.).ceil();
            f.box_at(m,x,2.62,0.043,0.11,5.18,0.14,FRAME);
        }
        for s in [-1.,1.]{
            f.box_at(m,s*(f.w-0.09),h*0.5,0.06,0.24,h,0.24,GALV);
            downpipe(m,f,s*(f.w-0.48),h,lod);
        }
        f.box_at(m,0.,h-0.10,0.08,2.*f.w,0.24,0.20,FRAME);
        if lod==2{
            for s in [-1.,1.]{
                let c=f.w*s*0.52;
                f.box_at(m,c,4.75,0.17,0.61,0.24,0.36,FRAME);
                f.box_at(m,c,4.61,0.17,0.48,0.025,0.24,LIGHT|0xffe1b5);
            }
        }
        if seed%2==0{sign(m,f,h,seed.rotate_left(3),lod);}
    }
}
fn apron(m:&mut Mesh,p:Vec3,x:Vec3,z:Vec3,w:f32,d:f32,_lod:u8){
    // One continuous slab with metric antialiased paint in the fragment
    // shader. No stacked yellow polygons or coplanar ground decals.
    // The visual slab remains inside the setback and has no new obstacle.
    let f=p+z*d+Y*0.046;
    let axis=if x.x.abs()>0.5{3}else{4};
    let bays=(w*2./11.4).floor().max(2.) as u8;
    let q=[f-x*w,f+x*w,f+x*w+z*11.,f-x*w+z*11.];
    let uv=[[0,0],[255,0],[255,255],[0,255]];
    let start=m.0.len();
    skin(m,q,APRON,axis);
    for (j,i) in [0,1,2,0,2,3].into_iter().enumerate(){
        m.0[start+j].c=[uv[i][0],uv[i][1],bays,181];
    }
}
pub(super) fn fixtures(p:Vec3,x:Vec3,z:Vec3,w:f32,d:f32,out:&mut Vec<(Vec3,Vec3)>){
    for s in [-1.,1.]{
        let front=s>0.;let bays=if front{(w*2./11.4).floor().max(2.) as usize}else{2};
        let step=2.*w/bays as f32;
        let high=if front{5.25}else{4.55};
        for i in 0..bays{
            let c=-w+(i as f32+0.5)*step;
            out.push((p+z*s*(d+0.59)+x*s*c+Y*(high+0.242),z*s));
        }
        for t in [-1.,1.]{
            out.push((p+x*s*(w+0.17)-z*s*d*t*0.52+Y*4.61,x*s));
        }
    }
}
pub(super) fn build(m:&mut Mesh,p:Vec3,x:Vec3,z:Vec3,w:f32,d:f32,seed:u32,lod:u8){
    apron(m,p,x,z,w,d,lod);
    let h=8.+(seed%7) as f32;let ridge=h+4.;
    let col=SIDING|[0xb8c4b7,0x758fa6,0x9ab2bc,0xb5aea0,0xd3d4ca,0x7f9091][(seed>>11)as usize%6];
    let roof=ROOF|[0x55636d,0x78848a,0x6b787c][(seed>>17)as usize%3];
    // Both long elevations, plus gable ends. The dimensions and ridge
    // heights are exactly the previous warehouse footprint and envelope.
    for s in [-1.,1.]{
        let front=Face{o:p+z*d*s,u:x*s,n:z*s,w};
        facade(m,front,h,col,s>0.,lod,seed.rotate_left(if s>0.{0}else{2}));
        let end=Face{o:p+x*w*s,u:-z*s,n:x*s,w:d};
        side(m,end,h,col,lod,seed.rotate_left(if s>0.{3}else{7}));
        skin_tri(m,end.at(-d,h,0.),end.at(d,h,0.),end.at(0.,ridge,0.),col,end.axis());
        // Real roof surface and seam caps, all safely above collision walls.
        let eave=p+z*d*s+Y*h;
        let crest=p+Y*ridge;
        let axis=if x.x.abs()>0.5{3}else{4};
        skin(m,[eave-x*w,eave+x*w,crest+x*w,crest-x*w],roof,axis);
        if lod>0{
            beam(m,eave-x*w,eave+x*w,0.20,GALV);
            beam(m,eave+x*w,crest+x*w,0.15,GALV);
            beam(m,eave-x*w,crest-x*w,0.15,GALV);
            if lod==2{
                let ribs=(2.*w/2.75).ceil() as usize;
                for k in 1..ribs{
                    let q=-w+2.*w*k as f32/ribs as f32;
                    beam(m,eave+x*q+Y*0.055,crest+x*q+Y*0.055,0.073,GALV);
                }
            }
            // Continuous raised skylights on alternating roof bays. Geometry
            // is above the sheet: no coplanar decals or clipping.
            for q in [-w*0.56,0.,w*0.56]{
                let a=eave.lerp(crest,0.56)+x*q+Y*0.25;
                let b=eave.lerp(crest,0.84)+x*q+Y*0.25;
                let u=x*2.75;let v=b-a;
                m.obb((a+b)*0.5-Y*0.05,u*2.06,v,Y*0.22,FRAME);
                skin(m,[a-u,b-u,b+u,a+u].map(|p|p+Y*0.09),GLASS|0x7493a0,axis);
                for v in [a,b]{beam(m,v-u+Y*0.11,v+u+Y*0.11,0.12,GALV);}
                if lod==2{
                    for n in -2..=2{beam(m,a+x*n as f32*1.08+Y*0.11,b+x*n as f32*1.08+Y*0.11,0.07,FRAME);}
                }
            }
        }
    }
    if lod>0{beam(m,p-x*w+Y*(ridge+0.14),p+x*w+Y*(ridge+0.14),0.32,GALV);}
    // Low-slung roof extractors and real ventilation cowls, not giant
    // decorative chimneys. The equipment is attached to the roof slope.
    if lod>0{
        for i in [-1.,1.]{
            let at=p+x*w*0.25*i+z*d*0.35+Y*(ridge-1.15);
            m.obb(at+Y*0.48,x*2.35,Y*0.96,z*1.80,TRIM|0x7a8890);
            m.obb(at+Y*1.00,x*2.52,Y*0.12,z*1.98,GALV);
            if lod==2{
                for j in -3..=3{
                    m.obb(at+x*j as f32*0.27+z*0.916+Y*0.49,x*0.17,Y*0.57,z*0.035,FRAME);
                }
            }
            let a=at+Y*1.05;let b=a+Y*1.02;
            m.pipe(a,b,0.34,0.34,GALV,if lod==2{10}else{6});
            m.pipe(b,b+Y*0.23,0.47,0.48,FRAME,if lod==2{10}else{6});
            m.pipe(b+Y*0.23,b+Y*0.39,0.48,0.05,GALV,if lod==2{10}else{6});
        }
    }
}

#[cfg(test)]
mod tests{
 use super::*;
 #[test]
 fn all_warehouse_styles_have_bounded_real_meshes_and_materials(){
    for seed in [1,241,87654,0xada99f4c,119987]{
      for (x,z,w,d) in [(X,Z,48.,18.),(-Z,X,40.,22.)]{
       let mut counts=[0usize;3];
       for lod in 0..=2{
        let mut m=Mesh::default();build(&mut m,vec3(40.,6.18,-200.),x,z,w,d,seed,lod);counts[lod as usize]=m.0.len();
        for tri in m.0.chunks_exact(3){
            let p=[tri[0],tri[1],tri[2]].map(|v|Vec3::from(v.p));
            assert!(p.iter().all(|v|v.is_finite()));
            assert!((p[1]-p[0]).cross(p[2]-p[0]).length_squared()>1e-10,"degenerate warehouse triangle");
        }
        for mat in [173,174,175,176,177]{assert!(m.0.iter().any(|v|v.c[3]==mat),"missing material {mat}");}
        if lod==2{assert!(m.0.iter().any(|v|v.c[3]==180));assert!(m.0.iter().any(|v|v.c[3]==115));}
        assert!(m.0.iter().all(|v|{
            let r=Vec3::from(v.p)-vec3(40.,6.18,-200.);
            if v.c[3]==181{r.dot(x).abs()<w+0.1&&r.dot(z).abs()<d+11.2&&r.y>=0.&&r.y<0.08}else{
                assert!(r.dot(x).abs()<w+1.5&&r.dot(z).abs()<d+1.5&&r.y>=-0.05&&r.y<24.,"outlier {r:?} material {} seed {seed} lod {lod}",v.c[3]);true
            }
        }));
       }
       assert!(counts[0]<counts[1]&&counts[1]<counts[2]&&counts[2]<60000,"warehouse tier budget {counts:?}");
      }
    }
 }
}
