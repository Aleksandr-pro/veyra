// Original varied izbas, inspired by vernacular wooden architecture.
// Exterior geometry and real collision footprint are built together.
// Long-range silhouettes retain logs, roof and window glass, while the
// fine tile carries joinery, hand-carving, shutters and porch furniture.
use super::*;
const LOG:u32=45<<24;
const PLANK:u32=46<<24;
const SHEET:u32=47<<24;
const RUST:u32=48<<24;
const MASON:u32=49<<24;
const PANE:u32=52<<24;
const ENDS:u32=53<<24;
const CLAP:u32=54<<24;

#[derive(Clone,Copy)]
struct Aperture {
    x:f32, y:f32, width:f32, height:f32, door:bool,
}
pub(super) struct Entry {
    pub approach:Vec2,
    pub corner:Option<Vec2>,
}
fn opening(x:f32,y:f32,width:f32,height:f32,door:bool)->Aperture {
    Aperture{x,y,width,height,door}
}
// A half-round, smooth-backed timber. Plane segments terminate at the actual
// window/door opening instead of clipping through a decal on a solid wall.
fn log_piece(m:&mut Mesh,face:Vec3,u:Vec3,n:Vec3,l:f32,r:f32,y:f32,radius:f32,color:u32) {
    if r-l<0.018{return;}
    let at=|x:f32,t:f32|face+u*x+Y*(y+radius*t.sin())+n*(radius*t.cos()-radius*0.30);
    let normal=|t:f32|Y*t.sin()+n*t.cos();
    for i in 0..6 {
        let a=-TAU*0.25+i as f32*TAU/12.;
        let b=a+TAU/12.;
        m.smooth([at(l,a),at(r,a),at(r,b),at(l,b)],[normal(a),normal(a),normal(b),normal(b)],LOG|color);
    }
    // Dark wooden cut ends show in the window reveal.
    for x in [l,r]{
        let c=face+u*x+Y*y-n*radius*0.30;
        for i in 0..6{
            let a=-TAU*0.25+i as f32*TAU/12.;let b=a+TAU/12.;
            m.tri(c,at(x,a),at(x,b),ENDS|tint(color,0.77));
        }
    }
}
fn clap_piece(m:&mut Mesh,face:Vec3,u:Vec3,n:Vec3,l:f32,r:f32,y:f32,step:f32,color:u32) {
    if r-l<0.018{return;}
    // Overlapping horizontal weatherboards with a real lower lip.
    let a=face+u*l+Y*(y-step*0.53)+n*0.047;
    let b=face+u*r+Y*(y-step*0.53)+n*0.047;
    let c=face+u*r+Y*(y+step*0.52)-n*0.016;
    let d=face+u*l+Y*(y+step*0.52)-n*0.016;
    m.quad(a,b,c,d,CLAP|color);
    m.quad(a-n*0.035,b-n*0.035,b,a,CLAP|tint(color,0.69));
}
fn wall(m:&mut Mesh,face:Vec3,u:Vec3,n:Vec3,span:f32,h:f32,log:bool,color:u32,holes:&[Aperture],rng:&mut Rng) {
    let rows=(h/if log{0.235}else{0.165}).round().max(10.)as usize;
    let step=h/rows as f32;
    for j in 0..rows {
        let y=(j as f32+0.5)*step;
        let mut cuts:Vec<_>=holes.iter().filter(|a|(y-a.y).abs() < (a.height+step*0.8)*0.5)
            .map(|a|((a.x-a.width*0.5).max(-span),(a.x+a.width*0.5).min(span))).collect();
        cuts.sort_by(|a,b|a.0.total_cmp(&b.0));
        let mut left=-span;
        let color=tint(color,rng.range(0.88,1.09));
        for (a,z) in cuts.into_iter().chain(std::iter::once((span,span))){
            let l=left;let r=a.max(l).min(span);
            if log{log_piece(m,face,u,n,l,r,y,step*0.54,color);}
            else{clap_piece(m,face,u,n,l,r,y,step,color);}
            left=left.max(z);
        }
    }
    // Solid lintel and base seam hide the end of the overlapping boards.
    m.obb(face+Y*0.052,u*(span*2.+0.10),Y*0.104,n*0.14,PLANK|tint(color,0.62));
    m.obb(face+Y*(h-0.032),u*(span*2.+0.18),Y*0.12,n*0.18,PLANK|tint(color,0.81));
}
fn ring_end(m:&mut Mesh,p:Vec3,axis:Vec3,r:f32,color:u32) {
    let u=axis.cross(Y).normalize_or_zero();let v=axis.cross(u).normalize_or_zero();
    for fraction in [0.35,0.61,0.84]{
        for k in 0..10 {
            let radial=|i:u32|{let a=i as f32*TAU/10.;u*a.cos()+v*a.sin()};
            let a=radial(k);let b=radial(k+1);let rr=r*fraction;
            m.quad(p+a*(rr-0.003),p+b*(rr-0.003),p+b*(rr+0.003),p+a*(rr+0.003),tint(color,0.58));
        }
    }
}
fn corner_joints(m:&mut Mesh,near:&mut Mesh,o:Vec3,side:Vec3,front:Vec3,hw:f32,hd:f32,h:f32,color:u32){
    let rows=(h/0.235).round().max(10.)as usize;let step=h/rows as f32;
    for s in [-1.,1.] {for f in [-1.,1.] {
        let corner=o+side*hw*s+front*hd*f;
        for i in 0..rows {
            let c=corner+Y*((i as f32+0.5)*step);
            let axis=if i%2==0{side*s}else{front*f};
            let r=step*0.535;
            m.pipe(c-axis*0.22,c+axis*0.16,r,r*0.98,LOG|tint(color,0.85+(i%4)as f32*0.05),8);
            let end=c+axis*0.168;
            ring_end(near,end,axis,r*0.95,tint(color,1.04));
        }
    }}
}
fn diamond(m:&mut Mesh,c:Vec3,x:Vec3,y:Vec3,paint:u32){
    m.quad(c-x,c+y,c+x,c-y,paint);
}
fn carved_window(m:&mut Mesh,detail:&mut Mesh,face:Vec3,u:Vec3,n:Vec3,a:Aperture,trim:u32,orn:usize) {
    let c=face+u*a.x+Y*a.y;
    let hw=a.width*0.5;let hh=a.height*0.5;
    let jamb=0.13;
    let profile=PLANK|trim;
    // Rough wooden reveal and inset dark glass with real reflected sky.
    let block=|m:&mut Mesh,q:Vec3,x:f32,y:f32,z:f32,p:u32|m.obb(q,u*x,Y*y,n*z,p);
    block(m,c-n*0.036,a.width+0.07,a.height+0.07,0.07,0x263329);
    for s in [-1.,1.] {
        block(m,c+u*(hw+jamb*0.42)*s+n*0.10,jamb,a.height+0.27,0.20,profile);
        block(m,c+Y*(hh+jamb*0.34)*s+n*0.10,a.width+0.24,jamb,0.20,profile);
        // Raised inner and outer paint lines, separately modeled bevels.
        block(detail,c+u*(hw+0.085)*s+n*0.215,0.042,a.height+0.15,0.055,PLANK|tint(trim,1.16));
        block(detail,c+Y*(hh+0.083)*s+n*0.215,a.width+0.10,0.042,0.055,PLANK|tint(trim,1.16));
    }
    for x in [-0.25,0.25] {for y in [-0.25,0.25]{
        // Actual panes behind narrow muntins; random room tint for dusk.
        let tone=if orn%4==0{0xbd986c}else{0x5a7e91};
        block(m,c+u*(a.width*x)+Y*(a.height*y)+n*0.061,a.width*0.445,a.height*0.445,0.030,PANE|tone);
    }}
    block(m,c+n*0.115,0.052,a.height,0.11,profile);
    block(m,c+n*0.116,a.width,0.065,0.11,profile);
    block(m,c-Y*(hh+0.16)+n*0.16,a.width+0.42,0.115,0.38,PLANK|tint(trim,0.82));
    let top=c+Y*(hh+0.18)+n*0.17;
    let lace=PLANK|tint(trim,1.10);
    // Three distinct hand-carved nalichniki patterns: pointed gable, scallops,
    // and a rectangular carved cornice with inset blue/ochre medallions.
    match orn%3 {
        0=>{
            m.tri(top-u*(hw+0.15),top+u*(hw+0.15),top+Y*0.30,profile);
            for s in [-1.,1.] {
                detail.beam(top+u*(hw+0.17)*s,top+Y*0.33,0.075,0.070,lace);
                diamond(detail,top+u*(hw*0.58)*s+Y*0.072+n*0.03,u*0.058,Y*0.078,0x3b7f85);
            }
            diamond(detail,top+Y*0.13+n*0.04,u*0.075,Y*0.092,0x3b7f85);
        }
        1=>{
            block(m,top+Y*0.082,a.width+0.38,0.18,0.20,profile);
            for i in -3..=3 {
                let x=top+u*i as f32*(a.width+0.22)/7.+Y*0.16;
                detail.pipe(x-n*0.064,x+n*0.083,0.077,0.065,lace,8);
                diamond(detail,x+n*0.095,u*0.032,Y*0.041,0x755b44);
            }
        }
        _=>{
            block(m,top+Y*0.10,a.width+0.40,0.20,0.20,profile);
            block(detail,top+Y*0.225,a.width+0.48,0.055,0.24,lace);
            for i in -2..=2 {
                let x=top+u*i as f32*a.width/5.+Y*0.10+n*0.12;
                diamond(detail,x,u*0.070,Y*0.063,0x477e81);
                diamond(detail,x+n*0.009,u*0.028,Y*0.031,0xffe0aa);
            }
        }
    }
    for s in [-1.,1.] {
        let x=c+u*(hw+0.105)*s+n*0.24;
        for j in -2..=2 {
            let p=x+Y*j as f32*(a.height/5.);
            diamond(detail,p,u*0.042,Y*0.075,PLANK|tint(trim,0.70));
        }
        // Some houses have hinged wooden shutters swung partly open.
        if orn%4==1||orn%4==3{
            let hinge=c+u*(hw+0.18)*s+n*0.17;
            let d=(u*s*0.88+n*0.37).normalize();
            let q=hinge+d*0.19;
            detail.obb(q,d*0.37,Y*(a.height+0.10),Y.cross(d).normalize_or_zero()*0.065,PLANK|tint(trim,0.63));
            for yy in [-0.35,0.35] {
                detail.beam(hinge+Y*yy,q+d*0.17+Y*yy,0.052,0.052,0x52544d);
            }
        }
    }
}
fn detailed_roof(m:&mut Mesh,fine:&mut Mesh,base:Vec3,u:Vec3,z:Vec3,hw:f32,hd:f32,rise:f32,color:u32,wood:u32,variant:usize) {
    let ridge1=base+Y*rise-z*hd;let ridge2=base+Y*rise+z*hd;
    for s in [-1.,1.] {
        let a=base+u*(hw*s)-z*hd;let b=base+u*(hw*s)+z*hd;
        m.quad(a,b,ridge2,ridge1,SHEET|color);
        // Roof thickness, wooden soffit, galvanized eaves and ridge cap.
        m.quad(a,b,b-Y*0.095,a-Y*0.095,SHEET|tint(color,0.70));
        m.quad(a-Y*0.095,b-Y*0.095,ridge2-Y*0.085,ridge1-Y*0.085,PLANK|tint(wood,0.67));
        m.beam(a-Y*0.035,b-Y*0.035,0.16,0.16,PLANK|tint(wood,0.84));
        // Long embosses follow the actual roof slope. Shorter metal overlaps
        // across the profile break tiling repetition; these are near-detail.
        let n=(2.*hd/0.36).ceil() as usize;
        for i in 0..=n{
            let t=i as f32/n as f32;
            let q=a.lerp(b,t);let r=ridge1.lerp(ridge2,t);
            fine.beam(q+Y*0.025,r+Y*0.025,0.034,0.043,SHEET|tint(color,0.99));
            if i%3==0 {
                for j in [0.15,0.67,0.91] {
                    let p=q.lerp(r,j)+Y*0.041;
                    fine.block(p,vec3(0.045,0.025,0.043),0x9a9a8c);
                }
            }
        }
        for t in [0.33,0.66]{
            let a=a.lerp(ridge1,t)+Y*0.025;let b=b.lerp(ridge2,t)+Y*0.025;
            fine.beam(a,b,0.065,0.035,SHEET|tint(color,0.82));
        }
        // Half-round gutter and downpipe anchored to the outer corner.
        if variant!=0 {
            let a=a+u*s*0.055-Y*0.115;let b=b+u*s*0.055-Y*0.115;
            m.pipe(a,b,0.065,0.065,0x777e78,7);
            let corner=a+z*0.24;
            fine.pipe(corner,corner-Y*0.28-u*s*0.21,0.050,0.050,0x777e78,8);
            let end=corner-Y*2.65-u*s*0.21;
            fine.pipe(corner-Y*0.28-u*s*0.21,end,0.050,0.050,0x747a75,8);
            fine.pipe(end,end+u*s*0.30-Y*0.17,0.050,0.050,0x737975,8);
        }
    }
    for k in [-1.,1.] {
        let r=base+Y*rise+z*hd*k;
        let a=base-u*hw+z*hd*k;let b=base+u*hw+z*hd*k;
        m.tri(a,b,r,PLANK|tint(wood,0.89));
        // Triangular verge trim plus carved little pendant beneath the peak.
        for p in [a,b]{
            m.beam(p+z*k*0.035,r+z*k*0.035,0.085,0.15,PLANK|tint(wood,1.25));
        }
        let q=r-Y*0.25+z*k*0.105;
        fine.obb(q,u*0.14,Y*0.46,z*0.09,PLANK|0xc8cbbb);
        diamond(fine,q-Y*0.24,u*0.085,Y*0.12,PLANK|0xdce0cd);
    }
    m.beam(ridge1+Y*0.065,ridge2+Y*0.065,0.22,0.085,SHEET|tint(color,1.19));
}
fn chimney(m:&mut Mesh,fine:&mut Mesh,base:Vec3,side:Vec3,front:Vec3,h:f32,rise:f32,hw:f32,id:usize) {
    let x=hw*if id%2==0{0.38}else{-0.37};
    let y=h+rise*(1.-(x/hw).abs());
    let p=base+side*x-front*0.58+Y*y;
    if id%5==2{
        m.pipe(p-Y*0.24,p+Y*0.86,0.14,0.13,RUST|0x6f7372,9);
        fine.pipe(p+Y*0.86,p+Y*0.94,0.24,0.09,SHEET|0x656866,9);
    }else{
        m.obb(p+Y*0.28,side*0.57,Y*1.23,front*0.52,MASON|0xa7836c);
        m.obb(p+Y*0.93,side*0.73,Y*0.18,front*0.69,MASON|0x8c796a);
        fine.obb(p+Y*1.06,side*0.74,Y*0.08,front*0.71,0x555b58);
        fine.obb(p-Y*0.17,side*0.72,Y*0.13,front*0.74,SHEET|0x747679);
    }
}
fn porch(b:&mut Builder,w:&mut World,base:Vec3,face:Vec3,u:Vec3,n:Vec3,a:Aperture,trim:u32,roof:u32,variant:usize)->Vec2{
    let c=face+u*a.x;
    let mut m=Mesh::default();
    let mut fine=Mesh::default();
    let profile=PLANK|trim;
    // Real door leaf recessed into the opening; vertical timber, inset panels,
    // visible handle and a small glazed transom on selected houses.
    m.obb(c+Y*a.y+n*0.026,u*a.width,Y*a.height,n*0.12,PLANK|0x796149);
    for s in [-1.,1.]{
        m.obb(c+u*s*(a.width*0.50+0.053)+Y*a.y+n*0.100,u*0.11,Y*(a.height+0.19),n*0.18,profile);
    }
    m.obb(c+Y*(a.height+0.075)+n*0.10,u*(a.width+0.25),Y*0.15,n*0.18,profile);
    for y in [0.56,1.53]{
        fine.obb(c+Y*y+n*0.105,u*(a.width-0.19),Y*0.72,n*0.055,PLANK|0x715b47);
    }
    if variant%2==0{
        fine.obb(c+Y*1.58+n*0.141,u*(a.width*0.52),Y*0.48,n*0.032,PANE|0x739aa4);
        fine.obb(c+Y*1.58+n*0.17,u*0.037,Y*0.48,n*0.046,profile);
    }
    let handle=c+u*(a.width*0.32)+Y*1.04+n*0.19;
    fine.pipe(handle-u*0.09,handle+u*0.07,0.026,0.025,0x998763,7);
    fine.obb(handle-u*0.07-Y*0.035,u*0.08,Y*0.13,n*0.045,0x695f43);
    let platform=c+n*0.54+Y*0.012;
    m.obb(platform-Y*0.06,u*1.52,Y*0.16,n*1.06,PLANK|0x84735a);
    let foot=(c+n*1.55).xz();
    let ground=w.ground(foot);
    let height=(base.y-ground).max(0.10);
    let steps=(height/0.19).ceil().clamp(1.,6.)as usize;
    let step_h=height/steps as f32;
    for j in 0..steps{
        let y=base.y-(j as f32+0.5)*step_h;
        let p=lift((c+n*(1.04+(j as f32+0.5)*0.24)).xz(),y);
        m.obb(p,u*(1.46+0.04*j as f32),Y*step_h,n*0.28,PLANK|0x9a8261);
        fine.obb(p+Y*(step_h*0.5+0.01),u*1.54,Y*0.045,n*0.30,PLANK|0x9b8d73);
    }
    for s in [-1.,1.]{
        let p=c+u*s*0.72+n*0.91;
        m.obb(p+Y*1.2,u*0.12,Y*2.41,n*0.12,PLANK|tint(trim,0.87));
        fine.beam(p+Y*1.95,p+Y*2.40-u*s*0.31,0.083,0.09,profile);
        fine.beam(p+Y*0.86,p+Y*0.86-n*0.82,0.084,0.095,profile);
    }
    // Shallow independent porch roof with corrugation and real supports.
    let a=c-u*0.92+n*0.10+Y*2.69;let top_right=c+u*0.92+n*0.10+Y*2.69;
    let aa=a+n*1.21-Y*0.27;let bb=top_right+n*1.21-Y*0.27;
    m.quad(a,top_right,bb,aa,SHEET|roof);m.quad(aa,bb,bb-Y*0.07,aa-Y*0.07,SHEET|tint(roof,0.65));
    for i in -2..=2 {
        let p=c+u*i as f32*0.35+n*0.10+Y*2.715;
        fine.beam(p,p+n*1.21-Y*0.27,0.036,0.043,SHEET|roof);
    }
    let end=c+n*(1.10+steps as f32*0.24);
    let q=end.xz();
    w.barrier(q-u.xz()*0.8,q+u.xz()*0.8,0.08,Material::Wood);
    w.clear_grass(q,1.15);
    b.here(c,false).0.extend(m.0);b.here(c,true).0.extend(fine.0);
    q+n.xz()*0.28
}
pub(super) fn build(b:&mut Builder,w:&mut World,p:Vec2,id:usize,front:Vec3,hw:f32,hd:f32,base_h:f32,color:u32,trim:u32,roofing:u32,y:f32)->Entry {
    let side=Y.cross(front);
    let o=lift(p,y);
    let typ=id%5;
    let log=typ==0||typ==2||typ==4;
    let h=base_h+if typ==2{0.52}else if typ==3{0.22}else{0.};
    let wood=if typ==0{[0x8b7155,0x886a4e,0x92775b][id%3]}else if typ==4{0x786653}else{color};
    let trim=if typ==0{[0xc3d8d5,0xb7ccc0,0xd7dfc0][id%3]}else{trim};
    let mut rng=Rng((id as u32+1)*6527);
    let mut m=Mesh::default();let mut fine=Mesh::default();
    // Solid foundation follows the existing lot; near stone/brick skirt is
    // above the ground, not a house suspended on a visually empty plane.
    let mut low=y;
    for a in [-1.,0.,1.] {for f in [-1.,0.,1.] {low=low.min(w.ground(p+(side*a*hw+front*f*hd).xz()));}}
    let depth=(y-low+0.65).max(0.80);
    m.obb(o-Y*depth*0.5,side*(hw*2.+0.12),Y*depth,front*(hd*2.+0.12),MASON|0x9c8e78);
    m.obb(o-Y*0.07,side*(hw*2.+0.30),Y*0.13,front*(hd*2.+0.30),0xa49a87);
    let side_door=typ!=1&&typ!=3;
    let front_windows=if side_door{vec![-0.62*hw,0.,0.62*hw]}else{vec![-0.15*hw,0.58*hw]};
    let win_w=if typ==2{1.04}else{0.94};
    let mut entry_data=None;
    for (face,normal) in [front,-front,side,-side].into_iter().enumerate(){
        let u=Y.cross(normal);
        let(span,depth)=if face<2{(hw,hd)}else{(hd,hw)};
        let f=o+normal*depth;
        let mut holes:Vec<Aperture>=vec![];
        if face==0{
            holes.extend(front_windows.iter().map(|&x|opening(x,1.66,win_w,1.27,false)));
            if !side_door{holes.push(opening(-0.72*hw,1.08,0.98,2.16,true));}
        }else if face==1{
            holes.push(opening(-0.40*hw,1.67,0.88,1.14,false));
            if typ!=4 {holes.push(opening(0.45*hw,1.67,0.88,1.14,false));}
        }else{
            holes.push(opening(-0.45*span,1.64,0.86,1.18,false));
            if side_door&&face==2 {
                holes.push(opening(-0.58*span,1.08,0.98,2.16,true));
                holes[0].x=0.38*span;
            }else{holes.push(opening(0.43*span,1.64,0.86,1.18,false));}
        }
        wall(&mut m,f,u,normal,span,h,log,wood,&holes,&mut rng);
        for (i,a)in holes.into_iter().enumerate(){
            if a.door{entry_data=Some((f,u,normal,a));}
            else{carved_window(&mut m,&mut fine,f,u,normal,a,trim,id+face*2+i);}
        }
        // Wide corner pilasters for clad houses; actual log joints below.
        if !log{for s in [-1.,1.]{m.obb(f+u*s*span+Y*h*0.5+normal*0.08,u*0.16,Y*(h+0.1),normal*0.18,PLANK|tint(trim,0.87));}}
    }
    if log{corner_joints(&mut m,&mut fine,o,side,front,hw,hd,h,wood);}
    let rise=match typ{0=>1.92,1=>1.72,2=>2.52,3=>1.48,_=>2.28}+rng.range(-0.13,0.18);
    // Rotate the ridge in some lots to break the repetitive gable silhouette.
    let rotated=typ==1||typ==3;
    let (ru,rz,rw,rd)=if rotated{(front,side,hd,hw)}else{(side,front,hw,hd)};
    detailed_roof(&mut m,&mut fine,o+Y*h,ru,rz,rw+0.41,rd+0.51,rise,roofing,wood,typ);
    chimney(&mut m,&mut fine,o,ru,rz,h,rise,rw+0.41,id);
    if !rotated&&typ!=0 {
        let a=opening(0.,h+rise*0.35,0.66,0.65,false);
        let g=o+front*(hd+0.535);
        carved_window(&mut m,&mut fine,g,side,front,a,trim,id+7);
    }
    // The physical footprint remains within the same lot; wooden logs
    // protrude up to 0.16 m and the collision perimeter follows them.
    let margin=if log{0.13}else{0.04};
    w.walls(p,(side*(hw+margin)).xz(),(front*(hd+margin)).xz());
    w.reserve(p,((hw+margin).powi(2)+(hd+margin).powi(2)).sqrt());
    b.here(o,false).0.extend(m.0);b.here(o,true).0.extend(fine.0);
    let(f,u,n,a)=entry_data.unwrap();
    let approach=porch(b,w,o,f,u,n,a,trim,roofing,typ);
    let corner=if side_door{Some(p+(side*(hw+1.36)+front*(hd+1.31)).xz())}else{None};
    Entry{approach,corner}
}
