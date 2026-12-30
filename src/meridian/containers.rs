//! Original ISO-envelope intermodal containers. At close range the folded
//! sheet, frame, corner castings and door hardware are actual geometry.
//! The middle tier replaces the folds with filtered shading, not a new mesh
//! silhouette; the far tier preserves exact stacked extents and colour.
use super::*;
const PANEL:u32=182<<24;
const STEEL:u32=183<<24;
const INK:u32=184<<24;
const DARK:u32=STEEL|0x30383b;
const ZINC:u32=STEEL|0xa8afb0;
const BLACK:u32=INK|0x20262b;
const WHITE:u32=INK|0xe2e3d7;
const L:f32=12.1; // original terminal footprint (40-foot class)
const W:f32=2.44;
const H:f32=2.58;
const PITCH:f32=0.36;
const COLORS:[u32;6]=[0x92382d,0x1b6378,0x986135,0x4f7a6c,0xd1c8ba,0x384756];
fn color_code(color:u32,label:u8)->u8{(COLORS.iter().position(|&c|c==color).unwrap_or(0) as u8)*5+label}
#[derive(Clone,Copy)]
struct Face {o:Vec3,u:Vec3,n:Vec3}
impl Face {
    fn at(self,x:f32,y:f32,d:f32)->Vec3{self.o+self.u*x+Y*y+self.n*d}
    fn box_at(self,m:&mut Mesh,x:f32,y:f32,d:f32,w:f32,h:f32,depth:f32,c:u32){
        m.obb(self.at(x,y,d),self.u*w,Y*h,self.n*depth,c)
    }
    fn rect(self,m:&mut Mesh,a:f32,b:f32,y0:f32,y1:f32,da:f32,db:f32,c:u32,code:i8){
        if b-a<0.0001||y1-y0<0.0001{return}
        let p=[self.at(a,y0,da),self.at(b,y0,db),self.at(b,y1,db),self.at(a,y1,da)];
        let start=m.0.len();
        m.quad(p[0],p[1],p[2],p[3],c);
        for v in &mut m.0[start..]{v.n[3]=code;}
    }
    fn axis(self)->i8{if self.u.x.abs()>0.5{1}else{2}}
}
// Local metric UVs and a palette/label index fit in the existing compact
// colour bytes. No decal mesh, texture storage, or new vertex attributes.
fn panel_rect(m:&mut Mesh,f:Face,a:f32,b:f32,y0:f32,y1:f32,da:f32,db:f32,code:i8,palette:u8){
    let start=m.0.len();
    f.rect(m,a,b,y0,y1,da,db,PANEL,code);
    for v in &mut m.0[start..]{
        let p=Vec3::from_array(v.p)-f.o;
        v.c[0]=((p.dot(f.u)/L+0.5)*255.).round().clamp(0.,255.) as u8;
        v.c[1]=(p.y/H*255.).round().clamp(0.,255.) as u8;
        v.c[2]=palette;
    }
}
// u cross Y faces outwards, for north/south/east/west quays alike.
fn face(o:Vec3,n:Vec3)->Face{Face{o,u:Y.cross(n),n}}
fn folds(half:f32)->Vec<(f32,f32)>{
    let a=-half+0.155; let b=half-0.155;
    let count=((b-a)/PITCH).round().max(1.) as usize;
    let step=(b-a)/count as f32;
    let mut r=vec![(a,-0.095)];
    for i in 0..count {
        let x=a+i as f32*step;
        for (u,d) in [(0.17,-0.095),(0.34,-0.022),(0.70,-0.022),(0.87,-0.095)] {
            r.push((x+step*u,d));
        }
    }
    r.push((b,-0.095));
    r
}
fn ribs(m:&mut Mesh,f:Face,half:f32,palette:u8,lod:u8){
    let lo=0.20; let hi=H-0.16;
    if lod<2{
        panel_rect(m,f,-half+0.155,half-0.155,lo,hi,-0.048,-0.048,f.axis()+2,palette);
        return;
    }
    let profile=folds(half);
    for p in profile.windows(2){
        let [(a,da),(b,db)]=[p[0],p[1]];
        // Separate true valley and crest material response; ambient
        // occlusion in the recess remains visible even in backlighting.
        let code=if da< -0.08&&db< -0.08{f.axis()+6}else if (da-db).abs()>0.02{f.axis()+8}else{f.axis()};
        panel_rect(m,f,a,b,lo,hi,da,db,code,palette);
    }
}
fn letters(m:&mut Mesh,f:Face,x:f32,y:f32,d:f32,s:f32,label:&str,paint:u32){
    let x0=x-(label.len() as f32*6.-1.)*s*0.5;
    for (i,ch) in label.chars().enumerate(){
        for (row,bits) in super::warehouse::glyph(ch).into_iter().enumerate(){
            let mut column=0;
            while column<5{
                if bits&(1<<(4-column))==0{column+=1;continue}
                let start=column;
                while column<5&&bits&(1<<(4-column))!=0{column+=1}
                let a=x0+(i as f32*6.+start as f32)*s;
                let b=x0+(i as f32*6.+column as f32)*s;
                let high=y+(3.5-row as f32)*s;
                f.rect(m,a,b,high-s,high,d,d,paint,0)
            }
        }
    }
}
fn rail(m:&mut Mesh,f:Face,half:f32,color:u32,lod:u8){
    let c=STEEL|color;
    // Hidden and distant faces retain the frame outline without the
    // twelve triangles of every subpixel rectangular steel tube.
    if lod<2{
        for (a,b) in [(-half,-half+0.17),(half-0.17,half)]{f.rect(m,a,b,0.2,H-0.2,0.,0.,c,0);}
        f.rect(m,-half+0.17,half-0.17,0.,0.2,0.,0.,c,0);
        f.rect(m,-half+0.17,half-0.17,H-0.2,H,0.,0.,c,0);
        return
    }
    // Full length wall rails meet the castings rather than crossing them.
    for (y,h) in [(0.10,0.20),(H-0.08,0.16)] {
        f.box_at(m,0.,y,-0.054,2.*half-0.34,h,0.108,c);
    }
    for x in [-half+0.085,half-0.085]{
        f.box_at(m,x,H*0.5,-0.06,0.17,H-0.4,0.12,c);
    }
}
fn casting(m:&mut Mesh,f:Face,half:f32,c:u32,lod:u8){
    for x in [-half+0.085,half-0.085]{
        for y in [0.10,H-0.10]{
            // The cast fitting's slot is a recessed dark face bounded by
            // four actual raised lips (not a coplanar black sticker).
            if lod==2{
                let point=|dx:f32,dy:f32,d:f32|f.at(x+dx,y+dy,d);
                let outer=[point(-0.085,-0.10,0.),point(0.085,-0.10,0.),point(0.085,0.10,0.),point(-0.085,0.10,0.)];
                let inner=[point(-0.041,-0.055,-0.025),point(0.041,-0.055,-0.025),point(0.041,0.055,-0.025),point(-0.041,0.055,-0.025)];
                for i in 0..4{let j=(i+1)%4;m.quad(outer[i],outer[j],inner[j],inner[i],c);}
                f.rect(m,x-0.041,x+0.041,y-0.055,y+0.055,-0.025,-0.025,DARK,0);
            }else{f.rect(m,x-0.085,x+0.085,y-0.10,y+0.10,0.,0.,c,0);}
        }
    }
}
fn door(m:&mut Mesh,f:Face,color:u32,lod:u8,id:u32){
    rail(m,f,W*0.5,color,lod);
    let palette=color_code(color,0);
    let trim=STEEL|color;
    if lod<2{
        // Dedicated mid-tier seal, frame and locking strips. The door
        // stays recessed but hidden caps/rods no longer spend triangles.
        for sign in [-1.,1.]{
            let x=sign*0.548;
            panel_rect(m,f,x-0.502,x+0.502,0.20,H-0.20,-0.076,-0.076,f.axis(),palette);
            for dx in [-0.27,0.27]{let a=x+dx;f.rect(m,a-0.028,a+0.028,0.20,H-0.20,-0.017,-0.017,ZINC,0);}
            for y in [0.31,H-0.31]{f.rect(m,x-0.45,x+0.45,y-0.055,y+0.055,-0.035,-0.035,trim,0);}
        }
        f.rect(m,-0.087,0.087,0.20,H-0.20,-0.048,-0.048,DARK,0);
        casting(m,f,W*0.5,trim,lod);
        return
    }
    for s in [-1.,1.]{
        let x=s*0.548;
        // Real recessed double door panels and gasket seam.
        panel_rect(m,f,x-0.45,x+0.45,0.23,H-0.23,-0.076,-0.076,f.axis(),palette);
        for y in [0.24,H-0.24]{
            f.box_at(m,x,y,-0.045,0.96,0.12,0.08,trim);
        }
        for dx in [-0.46,0.46]{
            f.box_at(m,x+dx,H*0.5,-0.046,0.10,2.02,0.08,trim);
        }
        for (y,h) in [(0.55,0.09),(1.90,0.09)]{
            f.box_at(m,x,y,-0.057,0.82,h,0.053,trim);
        }
        if lod==2{
            for dx in [-0.27,0.27]{
                let rod=x+dx;
                m.pipe(f.at(rod,0.19,-0.033),f.at(rod,H-0.17,-0.033),0.027,0.027,ZINC,6);
                for y in [0.29,0.87,1.70,H-0.28]{
                    f.box_at(m,rod,y,-0.017,0.10,0.071,0.032,ZINC);
                }
                let direction=if dx<0.{1.}else{-1.};
                f.box_at(m,rod+direction*0.13,0.78,-0.012,0.27,0.045,0.026,ZINC);
                f.box_at(m,rod+direction*0.23,0.78,-0.016,0.09,0.078,0.030,DARK);
            }
            // Hinges and latch receiver plates.
            for y in [0.36,1.03,1.69,2.19]{
                f.box_at(m,s*1.04,y,-0.012,0.19,0.078,0.024,ZINC);
            }
        }
    }
    f.rect(m,-0.035,0.035,0.20,H-0.20,-0.050,-0.050,DARK,0);
    casting(m,f,W*0.5,trim,lod);
    if lod==2{
        // Serial number and 42G1 (40ft general purpose class), separate
        // safety/inspection plate. Fictional operator, no borrowed branding.
        let light=if color==0xd1c8ba{BLACK}else{WHITE};
        letters(m,f,0.54,2.34,-0.039,0.018,"MDRU",light);
        letters(m,f,0.54,2.20,-0.062,0.014,&format!("{:06}",id%1000000),light);
        letters(m,f,0.54,2.06,-0.061,0.017,"42G1",light);
        f.box_at(m,-0.59,0.40,-0.039,0.34,0.24,0.015,ZINC);
        for y in [0.36,0.40,0.44]{f.rect(m,-0.73,-0.46,y,y+0.010,-0.030,-0.030,BLACK,0);}
    }
}
pub(super) fn build(m:&mut Mesh,bottom:Vec3,t:Vec3,n:Vec3,color:u32,lod:u8,id:u32,door_sign:f32){
    if lod==0{
        m.obb(bottom+Y*H*0.5,t*L,Y*H,n*W,STEEL|color);
        return
    }
    let body=PANEL|color;
    let trim=STEEL|color;
    for side in [-1.,1.]{
        let f=face(bottom+n*side*W*0.5,n*side);
        let detail=if side<0.{lod}else{lod.min(1)};
        let label=if side<0.{(id%4+1) as u8}else{0};
        ribs(m,f,L*0.5,color_code(color,label),detail);
        rail(m,f,L*0.5,color,detail);
        casting(m,f,L*0.5,trim,detail);
    }
    let end=face(bottom+t*door_sign*L*0.5,t*door_sign);
    door(m,end,color,lod,id);
    let back=face(bottom-t*door_sign*L*0.5,-t*door_sign);
    ribs(m,back,W*0.5,color_code(color,0),lod.min(1));
    rail(m,back,W*0.5,color,lod.min(1));
    casting(m,back,W*0.5,trim,lod.min(1));
    // Thin separate roof, below the top castings; no faces at identical Y.
    let roof=bottom+Y*(H-0.08);
    let start=m.0.len();
    let a=roof-t*(L*0.5-0.17)-n*(W*0.5-0.11);
    let b=roof-t*(L*0.5-0.17)+n*(W*0.5-0.11);
    let c=roof+t*(L*0.5-0.17)+n*(W*0.5-0.11);
    let d=roof+t*(L*0.5-0.17)-n*(W*0.5-0.11);
    if n.cross(t).y>0.{m.quad(a,b,c,d,body)}else{m.quad(a,d,c,b,body)}
    for v in &mut m.0[start..]{
        v.n[3]=if t.x.abs()>0.5{5}else{6};
        let p=Vec3::from_array(v.p)-bottom;
        v.c[0]=((p.dot(t)/L+0.5)*255.).round().clamp(0.,255.) as u8;
        v.c[1]=((p.dot(n)/W+0.5)*255.).round().clamp(0.,255.) as u8;
        v.c[2]=color_code(color,0);
    }
    // Underframe slab, dark floor with fork-pocket appearance.
    if lod==2{m.obb(bottom+Y*0.105,t*(L-0.34),Y*0.18,n*(W-0.24),DARK);}
    else{let p=bottom+Y*0.015;let a=t*(L*0.5-0.17);let b=n*(W*0.5-0.12);m.quad(p-a-b,p+a-b,p+a+b,p-a+b,DARK);}

}

#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn all_tiers_fit_original_40ft_envelope(){
        for t in [X,Z,-X,-Z] {let n=Y.cross(t);
            let mut counts=[0;3];
            for lod in 0..=2{
                let mut m=Mesh::default();build(&mut m,Vec3::ZERO,t,n,0x92382d,lod,19402,1.);
                counts[lod as usize]=m.0.len();
                for v in m.0{let p=Vec3::from_array(v.p);assert!(p.dot(t).abs()<=L*0.5+0.001,"{:?}",p);assert!(p.dot(n).abs()<=W*0.5+0.001,"{:?}",p);assert!(p.y>=-0.001&&p.y<=H+0.001,"{:?}",p);}
            }
            assert!(counts[0]<counts[1]&&counts[1]<550&&counts[1]<counts[2]&&counts[2]<4500,"{counts:?}");
        }
    }
    #[test] fn palette_and_label_indices_survive_compact_vertex_bytes(){
        for (i,c) in COLORS.into_iter().enumerate(){
            for label in 0..5{
                let code=color_code(c,label);
                assert_eq!(code/5,i as u8);
                assert_eq!(code%5,label);
            }
        }
        let mut m=Mesh::default();
        build(&mut m,Vec3::ZERO,X,Z,COLORS[2],1,4,1.);
        assert!(m.0.iter().filter(|v|v.c[3]==182).all(|v|v.c[2]/5==2));
        assert!(m.0.iter().any(|v|v.c[3]==182&&v.c[2]%5==1));
    }
    #[test] fn folds_are_monotonic_and_have_true_depth(){
        for h in [L*0.5,W*0.5]{let f=folds(h);
            assert!(f.windows(2).all(|p|p[1].0>p[0].0));
            assert!(f.iter().any(|p|p.1<=-0.085)&&f.iter().any(|p|p.1>=-0.022));
        }
    }
}
