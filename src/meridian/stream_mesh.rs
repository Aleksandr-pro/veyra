//! Lossless city mesh preparation. No source geometry, draw order, material,
//! LOD distances, transparency, or shader parameters are changed.
use super::*;
use crate::{indexed::{Geometry,GeometryBuilder}, visibility::{Bounds,Frustum}};
use glam::Vec4;
#[derive(Clone, Copy)]
pub(super) struct Range { pub first:usize, pub count:usize, pub bounds:Bounds }
pub(super) struct Prepared {
    pub opaque:Geometry,
    pub glass:Geometry,
    pub ranges:Vec<Range>,
    pub glass_ranges:Vec<Range>,
    pub bounds:Bounds,
    pub walls:Vec<[Vec3;4]>,
    pub cutout:bool,
}
use crate::indexed::Upload;
use std::sync::Arc;

pub(super) struct SectorUpload {
    pub opaque: Upload,
    pub glass: Upload,
    pub ranges: Vec<Range>,
    pub glass_ranges: Vec<Range>,
    pub bounds: Bounds,
    pub walls: Vec<[Vec3; 4]>,
    pub cutout: bool,
}

impl SectorUpload {
    fn build(id: usize, lod: u8) -> Arc<Self> {
        Arc::new(cache::load(id,lod).unwrap_or_else(||Self::build_live(id,lod)))
    }
    fn build_live(id: usize,lod:u8)->Self {
        let p = prepare(id, lod);
        Self {
            opaque: Upload::pack(p.opaque),
            glass: Upload::pack(p.glass),
            ranges: p.ranges,
            glass_ranges: p.glass_ranges,
            bounds: p.bounds,
            walls: p.walls,
            cutout: p.cutout,
        }
    }

    pub(super) fn bytes(&self) -> usize {
        self.opaque.bytes() + self.glass.bytes()
            + (self.ranges.capacity() + self.glass_ranges.capacity()) * std::mem::size_of::<Range>()
            + self.walls.capacity() * std::mem::size_of::<[Vec3; 4]>()
    }
}

// Preserve raster order (including equal-depth surfaces and transparent panes).
// Contiguous bounded runs of triangles are cheap to classify; consecutive
// visible ranges collapse back into a single draw. Do not clip by centroid.
struct RangeBuilder{
    out:Vec<Range>,limit:usize,partition:bool,first:usize,end:usize,bounds:Bounds,previous:Vec3,
}
impl RangeBuilder{
    fn new(vertices:usize)->Self{
        Self{out:Vec::new(),limit:if vertices<=3000{vertices.max(3)}else{768},
             partition:vertices>3000,first:0,end:0,bounds:Bounds::empty(),previous:Vec3::ZERO}
    }
    fn triangle(&mut self,tri:&[Vertex]){
        let center=(Vec3::from(tri[0].p)+Vec3::from(tri[1].p)+Vec3::from(tri[2].p))/3.;
        if self.end>self.first&&(self.end-self.first>=self.limit||
           (self.partition&&self.end-self.first>=6&&center.distance_squared(self.previous)>16.*16.)){
            self.out.push(Range{first:self.first,count:self.end-self.first,bounds:self.bounds.padded(0.05)});
            self.first=self.end;self.bounds=Bounds::empty();
        }
        for v in tri{self.bounds.add(v.p.into());}
        self.previous=center;self.end+=3;
    }
    fn finish(mut self)->Vec<Range>{
        if self.end>self.first{self.out.push(Range{first:self.first,count:self.end-self.first,bounds:self.bounds.padded(0.05)});}
        self.out
    }
}
fn is_glass(tri:&[Vertex])->bool{
    tri[0].c[3]==SHELTER_GLASS||tri[0].c[3]==facades::STORE_GLASS
}
pub(super) fn prepare(id:usize,lod:u8)->Prepared{
    let mesh=sector(id,lod);
    let mut bounds=Bounds::empty();
    let mut walls=vec![];
    if lod==2{
        for f in mesh.0.chunks_exact(6){
            if !matches!(f[0].c[3],110|111|112|116|157..=163)||f[0].p!=f[3].p||f[2].p!=f[4].p{continue;}
            let corners=[0,1,2,5].map(|k|Vec3::from(f[k].p));
            let [a,b,d,e]=corners;
            if (a+d-b-e).length_squared()<0.000001&&(b-a).length_squared()>324.&&(e-a).y.abs()>12.&&(b-a).y.abs()<0.01{
                walls.push(corners);
            }
        }
    }
    // Count only the two streams first; build exact indices and bounds in
    // one subsequent pass. Previously the entire expanded sector was copied
    // into opaque/glass arrays, then both traversed twice more.
    let mut glass_size = 0;
    let mut cutout = false;
    for tri in mesh.0.chunks_exact(3) {
        glass_size += 3 * is_glass(tri) as usize;
        if !is_glass(tri) { cutout |= matches!(tri[2].c[3],32..=35|138); }
        for v in tri { bounds.add(v.p.into()); }
    }
    let opaque_size=mesh.0.len()-glass_size;
    let mut opaque=GeometryBuilder::new(opaque_size);
    let mut glass=GeometryBuilder::new(glass_size);
    let mut ranges=RangeBuilder::new(opaque_size);
    let mut glass_ranges=RangeBuilder::new(glass_size);
    for tri in mesh.0.chunks_exact(3){
        if is_glass(tri){glass.triangle(tri);glass_ranges.triangle(tri);}
        else{opaque.triangle(tri);ranges.triangle(tri);}
    }
    Prepared{ranges:ranges.finish(),glass_ranges:glass_ranges.finish(),opaque:opaque.finish(),glass:glass.finish(),bounds,walls,cutout}
}
pub(super) fn visible_runs(ranges:&[Range],f:Frustum,planes:u8,clip:Option<Vec4>,merge_gap:usize,draw:impl FnMut(usize,usize)){
    visible_runs_filtered(ranges,f,planes,clip,merge_gap,|_|false,draw);
}
pub(super) fn visible_runs_filtered(ranges:&[Range],f:Frustum,planes:u8,clip:Option<Vec4>,merge_gap:usize,mut occluded:impl FnMut(Bounds)->bool,mut draw:impl FnMut(usize,usize)){
    let mut run:Option<(usize,usize)>=None; // first, end
    for r in ranges{
        let outside=f.mask(r.bounds,planes).is_none()
            || clip.is_some_and(|p|r.bounds.projection(p).1<0.014);
        if outside||occluded(r.bounds){continue;}
        if let Some((first,end))=run{
            // A mobile GLES draw call has a fixed cost. Bridge tiny holes
            // instead of flooding the driver with miniature draws; the
            // few restored off-screen triangles are still clipped by GPU.
            if r.first-end<=merge_gap{run=Some((first,r.first+r.count));}
            else{draw(first,end-first);run=Some((r.first,r.first+r.count));}
        }else{run=Some((r.first,r.first+r.count));}
    }
    if let Some((first,end))=run{draw(first,end-first);}
}

#[cfg(test)]
mod tests{
 use super::*;
 use glam::{Mat4,vec3};
 use crate::visibility::Visibility;
 fn bits(v:Vertex)->([u32;3],[i8;4],[u8;4]){(v.p.map(f32::to_bits),v.n,v.c)}
 #[test]
 fn streaming_sector_builder_matches_legacy_ranges_and_indices(){
    // Compare the former expanded-array path against the streaming path.
    // Record representative CPU time without a flaky timing assertion.
    let mut old_time=std::time::Duration::ZERO;let mut new_time=std::time::Duration::ZERO;
    let mut eliminated_bytes=0usize;let mut max_scratch=0usize;
    for id in [0,22,52,57,98,105,147,196,208]{
      for lod in 0..=2{
        let src=sector(id,lod);
        let t=std::time::Instant::now();
        let mut opaque=Vec::with_capacity(src.0.len());let mut glass=Vec::new();
        for tri in src.0.chunks_exact(3){if is_glass(tri){glass.extend_from_slice(tri);}else{opaque.extend_from_slice(tri);}}
        let legacy_ranges=|v:&[Vertex]|{
            let limit=if v.len()<=3000{v.len().max(3)}else{768};
            let partition=v.len()>3000;let mut out=Vec::new();
            let(mut first,mut end,mut bounds,mut previous)=(0,0,Bounds::empty(),Vec3::ZERO);
            for tri in v.chunks_exact(3){
                let center=(Vec3::from(tri[0].p)+Vec3::from(tri[1].p)+Vec3::from(tri[2].p))/3.;
                if end>first&&(end-first>=limit||(partition&&end-first>=6&&center.distance_squared(previous)>16.*16.)){
                    out.push(Range{first,count:end-first,bounds:bounds.padded(0.05)});first=end;bounds=Bounds::empty();
                }
                for x in tri{bounds.add(x.p.into());}previous=center;end+=3;
            }
            if end>first{out.push(Range{first,count:end-first,bounds:bounds.padded(0.05)});}out
        };
        let or=legacy_ranges(&opaque);let gr=legacy_ranges(&glass);
        let og=Geometry::single(&opaque);let gg=Geometry::single(&glass);
        old_time+=t.elapsed();
        let scratch=(opaque.capacity()+glass.capacity())*std::mem::size_of::<Vertex>();eliminated_bytes+=scratch;max_scratch=max_scratch.max(scratch);
        let t=std::time::Instant::now();
        let mut ob=GeometryBuilder::new(opaque.len());let mut gb=GeometryBuilder::new(glass.len());
        let mut orb=RangeBuilder::new(opaque.len());let mut grb=RangeBuilder::new(glass.len());
        for tri in src.0.chunks_exact(3){if is_glass(tri){gb.triangle(tri);grb.triangle(tri);}else{ob.triangle(tri);orb.triangle(tri);}}
        let ob=ob.finish();let gb=gb.finish();let orb=orb.finish();let grb=grb.finish();
        new_time+=t.elapsed();
        for (old,new) in [(&og,&ob),(&gg,&gb)]{
            assert_eq!(old.indices,new.indices);
            assert_eq!(old.vertices.len(),new.vertices.len());
            assert!(old.vertices.iter().zip(&new.vertices).all(|(&a,&b)|bits(a)==bits(b)));
        }
        for (old,new) in [(&or,&orb),(&gr,&grb)]{
            assert_eq!(old.len(),new.len());
            for (a,b) in old.iter().zip(new){assert_eq!((a.first,a.count,a.bounds.lo,a.bounds.hi),(b.first,b.count,b.bounds.lo,b.bounds.hi));}
        }
      }
    }
    eprintln!("27 sectors: legacy copy/index {:.2}ms, stream {:.2}ms, eliminated {} scratch bytes (peak {})",old_time.as_secs_f64()*1000.,new_time.as_secs_f64()*1000.,eliminated_bytes,max_scratch);
 }
 #[test]
 fn every_city_tier_preserves_order_geometry_and_glazing(){
    let mut old=0;let mut compact=0;
    for id in [0,22,52,98,147,196,208]{
      for lod in 0..=2{
        let src=sector(id,lod);
        let p=prepare(id,lod);
        for (glass,g,ranges) in [(false,&p.opaque,&p.ranges),(true,&p.glass,&p.glass_ranges)]{
          let expected:Vec<_>=src.0.chunks_exact(3).filter(|t|(t[0].c[3]==SHELTER_GLASS||t[0].c[3]==facades::STORE_GLASS)==glass).flatten().map(|&v|bits(v)).collect();
          assert_eq!(g.indices.len(),expected.len());
          for (i,&v) in g.indices.iter().zip(&expected){assert_eq!(bits(g.vertices[*i as usize]),v);}
          let mut end=0;
          for r in ranges{
            assert_eq!(r.first,end);end+=r.count;
            for &i in &g.indices[r.first..end]{
                let v=Vec3::from(g.vertices[i as usize].p);assert!(v.cmpge(r.bounds.lo).all()&&v.cmple(r.bounds.hi).all());
            }
          }
          assert_eq!(end,g.indices.len());
          old+=expected.len()*20;compact+=g.vertices.len()*20+g.indices.len()*if g.vertices.len()<=65536{2}else{4};
        }
      }
    }
    eprintln!("City representative tiers: {old} expanded bytes, {compact} lossless indexed bytes");
    assert!(compact<old*8/10);
 }
 #[test]
 fn culled_ranges_never_remove_visible_vertices_and_keep_order(){
    let p=prepare(98,2);
    let center=center(98);
    for yaw in [0.,0.7,1.4,2.9,4.7,5.9]{
        let eye=vec3(center.x,9.,center.y);
        let vp=Mat4::perspective_rh_gl(1.1,2.,0.1,500.)*Mat4::look_at_rh(eye,eye+vec3(f32::cos(yaw),0.,f32::sin(yaw)),Vec3::Y);
        let f=Frustum::from_matrix(vp);
        let mut runs=vec![];visible_runs(&p.ranges,f,63,None,384,|first,count|runs.push((first,count)));
        assert!(runs.windows(2).all(|w|w[0].0+w[0].1<w[1].0));
        for r in &p.ranges{
            if f.classify(r.bounds)!=Visibility::Outside{assert!(runs.iter().any(|&(a,n)|a<=r.first&&a+n>=r.first+r.count));}
        }
        let mut exact=vec![];visible_runs(&p.ranges,f,63,None,0,|a,n|exact.push((a,n)));
        for r in &p.ranges{
            assert_eq!(exact.iter().any(|&(a,n)|a<=r.first&&a+n>=r.first+r.count),f.classify(r.bounds)!=Visibility::Outside);
        }
        assert!(exact.iter().map(|&(_,n)|n).sum::<usize>()<=runs.iter().map(|&(_,n)|n).sum::<usize>());

    }
 }
}

#[cfg(not(target_arch = "wasm32"))]
#[path = "prefetch.rs"]
mod worker;
#[cfg(not(target_arch = "wasm32"))]
pub(super) use worker::Prefetch;

#[cfg(target_arch = "wasm32")]
pub(super) struct Prefetch;
#[cfg(target_arch = "wasm32")]
impl Prefetch {
    pub(super) fn new() -> Self { Self }
    pub(super) fn take(&mut self, id: usize, lod: u8) -> Arc<SectorUpload> { SectorUpload::build(id, lod) }
    pub(super) fn recycle(&mut self, _: usize, _: u8, _: Arc<SectorUpload>) {}
    pub(super) fn try_take(&mut self, _: usize, _: u8, _:usize) -> Option<Arc<SectorUpload>> { None }
    pub(super) fn poll(&mut self) {}
    pub(super) fn request(&mut self, _: usize, _: u8) {}
    pub(super) fn clear(&mut self) {}
    pub(super) fn warm_room(&self) -> bool { false }
    pub(super) fn room(&self) -> bool { false }
}

#[path="sector_cache.rs"]
pub(super) mod cache;

// Near-tier city crowns already use the original photo-scanned leaf atlas.
// Curved leaf panels retain the original mapped leaf pixels, not enlarged
// generic green polygons. Mid and far tiers remain exactly the source.
#[cfg(feature="vulkan-lab")]
pub(super) fn prepare_botanical(id:usize,lod:u8)->Prepared{
    let mut mesh=sector(id,lod);
    if lod==2 {
        let old=std::mem::take(&mut mesh.0);
        let mut i=0;
        let mut out=Vec::with_capacity(old.len());
        while i<old.len(){
            let a=&old[i..];
            if a.len()>=6&&a[..6].iter().all(|v|v.c[3]==greenery::CANOPY)
                &&a[0].p==a[3].p&&a[2].p==a[4].p&&a[0].c==a[3].c&&a[2].c==a[4].c {
                let [p,q,r,s]=[a[0],a[1],a[2],a[5]];
                let u=Vec3::from(q.p)-Vec3::from(p.p);
                let v=Vec3::from(s.p)-Vec3::from(p.p);
                let normal=u.cross(v).normalize_or_zero();
                let bend=(u.length().min(v.length())*0.12).min(0.4);
                let mid=|a:Vertex,b:Vertex|{
                    let c=std::array::from_fn(|j|((a.c[j]as u16+b.c[j]as u16)/2)as u8);
                    let n=std::array::from_fn(|j|((a.n[j]as i16+b.n[j]as i16)/2)as i8);
                    Vertex{p:((Vec3::from(a.p)+Vec3::from(b.p))*0.5+normal*bend).to_array(),n,c}
                };
                let l=mid(p,q);let h=mid(s,r);
                out.extend([p,l,h,p,h,s,l,q,r,l,r,h]);i+=6;
            }else{out.extend_from_slice(&a[..3]);i+=3;}
        }
        mesh.0=out;
    }
    prepare_botanical_mesh(mesh,lod)
}
#[cfg(feature="vulkan-lab")]
fn prepare_botanical_mesh(mesh:Mesh,lod:u8)->Prepared{
    let mut bounds=Bounds::empty();
    let mut walls=vec![];
    if lod==2{
        for f in mesh.0.chunks_exact(6){
            if !matches!(f[0].c[3],110|111|112|116|157..=163)||f[0].p!=f[3].p||f[2].p!=f[4].p{continue;}
            let corners=[0,1,2,5].map(|k|Vec3::from(f[k].p));
            let [a,b,d,e]=corners;
            if (a+d-b-e).length_squared()<0.000001&&(b-a).length_squared()>324.&&(e-a).y.abs()>12.&&(b-a).y.abs()<0.01{
                walls.push(corners);
            }
        }
    }
    // Count only the two streams first; build exact indices and bounds in
    // one subsequent pass. Previously the entire expanded sector was copied
    // into opaque/glass arrays, then both traversed twice more.
    let mut glass_size = 0;
    let mut cutout = false;
    for tri in mesh.0.chunks_exact(3) {
        glass_size += 3 * is_glass(tri) as usize;
        if !is_glass(tri) { cutout |= matches!(tri[2].c[3],32..=35|138); }
        for v in tri { bounds.add(v.p.into()); }
    }
    let opaque_size=mesh.0.len()-glass_size;
    let mut opaque=GeometryBuilder::new(opaque_size);
    let mut glass=GeometryBuilder::new(glass_size);
    let mut ranges=RangeBuilder::new(opaque_size);
    let mut glass_ranges=RangeBuilder::new(glass_size);
    for tri in mesh.0.chunks_exact(3){
        if is_glass(tri){glass.triangle(tri);glass_ranges.triangle(tri);}
        else{opaque.triangle(tri);ranges.triangle(tri);}
    }
    Prepared{ranges:ranges.finish(),glass_ranges:glass_ranges.finish(),opaque:opaque.finish(),glass:glass.finish(),bounds,walls,cutout}
}
