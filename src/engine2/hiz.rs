//! Conservative current-view hierarchical occlusion. Occluders are exact,
//! opaque source triangles (or verified coplanar adjacent triangle pairs).
//! A cell is written only when the complete cell is strictly inside a face;
//! the stored depth is the farthest vertex depth, never the nearest sample.
//! Uncovered cells remain infinity, max reduction preserves holes at all mips.
use crate::{indexed::Geometry,visibility::Bounds};
use super::culling::{Candidate,PlaneSet};
use glam::{Mat4,Vec2,Vec3};
use std::collections::BTreeMap;

pub(crate) const SIDE:usize=64;
pub(crate) const DEPTH_WORDS:usize=5461;
const PER_CELL:usize=12;
const MAX_POLYGONS:usize=48;
const MAX_DISTANCE:f32=260.;
const CELL_WORLD:f32=64.;
const EDGE_PAD:f32=0.06;
#[derive(Clone,Copy,Debug)]
pub(crate) struct Face{pub(crate) first:u32, count:u32, points:[Vec3;4], n:usize, area:f32}
impl Face{
    fn center(self)->Vec3{self.points[..self.n].iter().copied().sum::<Vec3>()/self.n as f32}
    pub(crate) fn shifted(mut self,base:u32)->Option<Self>{self.first=self.first.checked_add(base)?;Some(self)}
}
/// Spatial index prevents traversing all the islands every frame. Constructed
/// only when static geometry is built or a streamed city arena changes.
#[derive(Default)]
pub(crate) struct FaceTable{cells:BTreeMap<(i32,i32),Vec<Face>>,count:usize}
impl FaceTable{
    pub(crate) fn new(faces:Vec<Face>)->Self{
        let mut t=Self::default();
        for f in faces{
            let p=f.center();let key=((p.x/CELL_WORLD).floor()as i32,(p.z/CELL_WORLD).floor()as i32);
            t.cells.entry(key).or_default().push(f);t.count+=1;
        }t
    }
    pub(crate) fn is_empty(&self)->bool{self.count==0}
    pub(crate) fn len(&self)->usize{self.count}
    fn nearby(&self,eye:Vec3)->impl Iterator<Item=&Face>{
        let minx=((eye.x-MAX_DISTANCE)/CELL_WORLD).floor()as i32;let maxx=((eye.x+MAX_DISTANCE)/CELL_WORLD).floor()as i32;
        let minz=((eye.z-MAX_DISTANCE)/CELL_WORLD).floor()as i32;let maxz=((eye.z+MAX_DISTANCE)/CELL_WORLD).floor()as i32;
        (minx..=maxx).flat_map(move|x|self.cells.range((x,minz)..=(x,maxz)).flat_map(|(_,faces)|faces.iter()))
    }
}
fn opaque(id:u8,city:bool)->bool{
    // Deliberately narrow allowlist: terrain/road and exact solid city facades.
    // No transparency, cutouts, vegetation, animated vehicles, water or boats.
    if city{matches!(id,1|110|111|112|116|157..=163|173..=177)}
    else{matches!(id,0|1|2|10|12|13|40|45..=50|54|60..=68|90..=95|100|101|206..=208)}
}
pub(crate) fn faces(g:&Geometry,end:usize,city:bool)->Vec<Face>{
    let mut cells=BTreeMap::<(i32,i32,bool),Vec<Face>>::new();
    let end=end.min(g.indices.len());let mut i=0;
    while i+3<=end {
        let vs:Option<[u32;3]>=g.indices[i..i+3].try_into().ok();
        let Some(v)=vs.and_then(|ix|Some([*g.vertices.get(ix[0] as usize)?,*g.vertices.get(ix[1] as usize)?,*g.vertices.get(ix[2] as usize)?])) else{i+=3;continue;};
        let id=v[2].c[3]; if !v.iter().all(|v|v.c[3]==id&&opaque(id,city)){i+=3;continue;}
        let [a,b,c]=v.map(|v|Vec3::from(v.p));
        let normal=(b-a).cross(c-a);let mut area=normal.length()*0.5;
        if !area.is_finite()||area<4.0{i+=3;continue;}
        let mut f=Face{first:i as u32,count:3,points:[a,b,c,c],n:3,area};
        if i+6<=end && g.indices[i]==g.indices[i+3] && g.indices[i+2]==g.indices[i+4] {
            if let Some(dv)=g.vertices.get(g.indices[i+5] as usize).filter(|v|v.c[3]==id){
                let d=Vec3::from(dv.p);
                // Exact shared diagonal and planar convex quad only.
                let n2=(c-a).cross(d-a);
                if normal.dot(n2)>0. && normal.dot(d-a).abs() < 0.00001*normal.length() &&
                    [(b-a).cross(c-b),(c-b).cross(d-c),(d-c).cross(a-d),(a-d).cross(b-a)].iter().all(|n|n.dot(normal)>0.){
                    area+=n2.length()*0.5;f.points[3]=d;f.n=4;f.count=6;f.area=area;
                }
            }
        }
        let p=f.center();
        if p.is_finite(){
            let vertical=normal.y.abs()<normal.length()*0.7;
            let key=((p.x/CELL_WORLD).floor() as i32,(p.z/CELL_WORLD).floor() as i32,vertical);
            let cell=cells.entry(key).or_default();
            if cell.len()<PER_CELL{cell.push(f);}
            else if let Some((k,small))=cell.iter().enumerate().min_by(|a,b|a.1.area.total_cmp(&b.1.area)){
                if f.area>small.area{cell[k]=f;}
            }
        }
        i+=f.count as usize;
    }
    let mut out=cells.into_values().flatten().collect::<Vec<_>>();
    // Bounded build memory even with gigantic scenes; dropping faces is safe.
    out.sort_unstable_by(|a,b|b.area.total_cmp(&a.area));
    out.truncate(24_000);out
}
#[derive(Clone,Copy,Debug)]
struct Projected{p:[Vec2;4],n:usize,far:f32,area:f32}
fn project(f:Face, vp:Mat4)->Option<Projected>{
    let mut p=[Vec2::ZERO;4];let mut far=0f32;
    for (i,&v) in f.points[..f.n].iter().enumerate(){
        let q=vp*v.extend(1.);
        // Reject near/far clipping and invalid inputs, rather than invent an
        // occluder across the camera or beyond the actual clip volume.
        if !q.is_finite()||q.w<0.15||q.z<=-q.w+0.005||q.z>=q.w-0.005{return None;}
        let ndc=q.truncate()/q.w;
        p[i]=(ndc.truncate()*0.5+Vec2::splat(0.5))*SIDE as f32;
        far=far.max(q.w);
    }
    let mut cross=0f32;
    for j in 0..f.n{cross+=p[j].perp_dot(p[(j+1)%f.n]);}
    if !cross.is_finite()||cross.abs()<2.0{return None;}
    if cross<0.{p[..f.n].reverse();}
    // Because the camera is outside the clipped face its projection must
    // remain convex. Fail open for numerically unstable polygons.
    for j in 0..f.n{if (p[(j+1)%f.n]-p[j]).perp_dot(p[(j+2)%f.n]-p[(j+1)%f.n])<=0.{return None;}}
    let (lo,hi)=p[..f.n].iter().fold((Vec2::splat(f32::INFINITY),Vec2::splat(f32::NEG_INFINITY)),|(lo,hi),&v|(lo.min(v),hi.max(v)));
    let screen=(hi.min(Vec2::splat(SIDE as f32))-lo.max(Vec2::ZERO)).max(Vec2::ZERO);
    if screen.x<1.||screen.y<1.{return None;}
    Some(Projected{p,n:f.n,far:far+0.1+far*0.001,area:screen.x*screen.y})
}
#[derive(Clone,Copy,Debug,Default)]
pub(crate) struct Stats{pub faces:usize,pub cells:usize,pub tested:usize,pub rejected:usize,pub triangles:u64,pub prep_us:u64,pub indirect_calls:usize}
#[derive(Clone,Copy,Debug)]
pub(crate) struct Query {pub rect:[u32;4],pub near:f32}
pub(crate) struct Pyramid{pub(crate) depth:Vec<f32>,pub(crate) stats:Stats}
impl Pyramid {
    pub(crate) fn empty()->Self{Self{depth:vec![f32::INFINITY;DEPTH_WORDS],stats:Stats::default()}}
    pub(crate) fn build(faces:&FaceTable,ranges:&[Candidate],vp:Mat4,eye:Vec3)->Self{
        let start=std::time::Instant::now();
        let planes=PlaneSet::from_matrix(vp,super::culling::ClipDepth::GlMinusOneToOne);
        let mut ranges=ranges.iter().filter(|c|c.first_instance==0&&planes.visible(c)).filter_map(|r|Some((r.first_index,r.first_index.checked_add(r.index_count)?))).collect::<Vec<_>>();
        ranges.sort_unstable();
        let mut merged:Vec<(u32,u32)>=Vec::with_capacity(ranges.len());
        for (a,b) in ranges{if let Some(x)=merged.last_mut().filter(|x|a<=x.1){x.1=x.1.max(b);}else{merged.push((a,b));}}
        let mut projected=faces.nearby(eye).filter(|f|f.center().distance_squared(eye)<MAX_DISTANCE*MAX_DISTANCE).filter_map(|f|{
            let at=merged.partition_point(|r|r.1<=f.first);
            if !merged.get(at).is_some_and(|r|r.0<=f.first&&r.1>=f.first+f.count){return None;}
            project(*f,vp)
        }).collect::<Vec<_>>();
        projected.sort_unstable_by(|a,b|b.area.total_cmp(&a.area));
        let mut h=Self::empty();let mut budget=32_768usize;
        for p in projected.into_iter().take(MAX_POLYGONS){
            if budget==0{break;}
            h.raster(p,&mut budget);
        }
        h.reduce();
        h.stats.cells=h.depth[..SIDE*SIDE].iter().filter(|x|x.is_finite()).count();
        h.stats.prep_us=start.elapsed().as_micros() as u64;
        h
    }
    fn raster(&mut self,p:Projected,budget:&mut usize){
        let (lo,hi)=p.p[..p.n].iter().fold((Vec2::splat(f32::INFINITY),Vec2::splat(f32::NEG_INFINITY)),|(lo,hi),&v|(lo.min(v),hi.max(v)));
        let x0=lo.x.floor().max(0.).min(SIDE as f32) as usize;let x1=hi.x.ceil().max(0.).min(SIDE as f32) as usize;
        let y0=lo.y.floor().max(0.).min(SIDE as f32) as usize;let y1=hi.y.ceil().max(0.).min(SIDE as f32) as usize;
        let cost=(x1-x0)*(y1-y0);if cost>*budget{return;}*budget-=cost;
        let mut any=false;let mut edges=[(Vec2::ZERO,Vec2::ZERO,0f32);4];
        for j in 0..p.n{
            let a=p.p[j];let e=p.p[(j+1)%p.n]-a;let n=Vec2::new(-e.y,e.x);
            // Test the worst cell corner, expanded beyond the true raster
            // coverage to exclude edge precision and subpixel ambiguity.
            edges[j]=(a,n,(n.x.abs()+n.y.abs())*(0.5+EDGE_PAD)+0.0001);
        }
        for y in y0..y1{for x in x0..x1{
            let center=Vec2::new(x as f32+0.5,y as f32+0.5);
            if edges[..p.n].iter().all(|&(a,n,r)|n.dot(center-a)>r){
                let z=&mut self.depth[y*SIDE+x];*z=z.min(p.far);any=true;
            }
        }}
        self.stats.faces+=any as usize;
    }
    pub(crate) fn reduce(&mut self){
        let mut n=SIDE;let mut offset=0;
        while n>1{let next=offset+n*n;for y in 0..n/2{for x in 0..n/2{
            let a=offset+y*2*n+x*2;
            self.depth[next+y*(n/2)+x]=self.depth[a].max(self.depth[a+1]).max(self.depth[a+n]).max(self.depth[a+n+1]);
        }}offset=next;n/=2;}
        debug_assert_eq!(offset+1,DEPTH_WORDS);
    }
    // Choose the smallest mip where the rectangle spans at most four cells.
    // An extra uncovered cell makes this test less aggressive, never unsafe.
    pub(crate) fn occluded(&self,q:Query)->bool{
        let [mut x0,mut y0,mut x1,mut y1]=q.rect;
        if !q.near.is_finite()||q.near<=0.||x0>x1||y0>y1||x1>=SIDE as u32||y1>=SIDE as u32{return false;}
        let mut n=SIDE;let mut off=0;
        while x1-x0>1||y1-y0>1{off+=n*n;n/=2;x0/=2;y0/=2;x1/=2;y1/=2;}
        for y in y0..=y1{for x in x0..=x1{
            let d=self.depth[off+y as usize*n+x as usize];if d.is_nan()||d>=q.near{return false;}
        }}true
    }
}
pub(crate) fn query(bounds:Bounds,vp:Mat4)->Option<Query>{
    let (lo,hi)=(bounds.lo,bounds.hi);
    if !lo.is_finite()||!hi.is_finite()||lo.cmpgt(hi).any(){return None;}
    let mut lower=Vec2::splat(f32::INFINITY);let mut upper=Vec2::splat(f32::NEG_INFINITY);let mut near=f32::INFINITY;
    for x in [lo.x,hi.x]{for y in [lo.y,hi.y]{for z in [lo.z,hi.z]{
        let q=vp*Vec3::new(x,y,z).extend(1.);
        if !q.is_finite()||q.w<0.15||q.z<=-q.w+0.005{return None;}
        let p=(q.truncate().truncate()/q.w*0.5+Vec2::splat(0.5))*SIDE as f32;
        lower=lower.min(p);upper=upper.max(p);near=near.min(q.w);
    }}}
    lower-=Vec2::splat(EDGE_PAD);upper+=Vec2::splat(EDGE_PAD);
    if upper.x<0.||upper.y<0.||lower.x>=SIDE as f32||lower.y>=SIDE as f32{return None;}
    let idx=|x:f32|x.floor().clamp(0.,(SIDE-1)as f32)as u32;
    Some(Query{rect:[idx(lower.x),idx(lower.y),idx(upper.x),idx(upper.y)],near:near-0.15-near*0.002})
}
pub(crate) fn active()->bool{
    #[cfg(not(target_os="android"))]{!std::env::var_os("VEYRA_HIZ_OFF").is_some()}
    #[cfg(target_os="android")]{true}
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn pyramid_never_hides_through_holes(){
        let mut p=Pyramid::empty();p.depth[..SIDE*SIDE].fill(10.);
        p.depth[19*SIDE+19]=f32::INFINITY;p.reduce();
        assert!(!p.occluded(Query{rect:[16,16,23,23],near:20.}));
        assert!(p.occluded(Query{rect:[32,32,39,39],near:20.}));
        assert!(!p.occluded(Query{rect:[32,32,39,39],near:10.}));
        assert!(!p.occluded(Query{rect:[64,0,64,0],near:20.}));
    }
    #[test]fn face_requires_whole_cell_coverage(){
        let mut h=Pyramid::empty();let mut budget=1000;
        h.raster(Projected{p:[Vec2::new(1.,1.),Vec2::new(6.,1.),Vec2::new(1.,6.),Vec2::ZERO],n:3,far:5.,area:25.},&mut budget);
        assert!(h.depth[2*SIDE+2].is_finite());
        assert!(h.depth[1*SIDE+1].is_infinite()); // boundary not fully inside
        assert!(h.depth[5*SIDE+5].is_infinite());
    }
    #[test]fn near_plane_and_bad_bounds_fail_open(){
        let vp=Mat4::perspective_rh_gl(1.,1.,0.1,100.);
        assert!(query(Bounds{lo:Vec3::splat(-1.),hi:Vec3::ONE},vp).is_none());
        let q=query(Bounds{lo:Vec3::new(-0.1,-0.1,-5.),hi:Vec3::new(0.1,0.1,-4.)},vp).unwrap();
        assert!(q.near<4.&&q.near>3.);
    }
}
