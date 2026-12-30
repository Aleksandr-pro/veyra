//! Lossless city mesh preparation. No source geometry, draw order, material,
//! LOD distances, transparency, or shader parameters are changed.
use super::*;
use crate::{indexed::Geometry, visibility::{Bounds,Frustum,Visibility}};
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
}
// Preserve raster order (including equal-depth surfaces and transparent panes).
// Contiguous bounded runs of triangles are cheap to classify; consecutive
// visible ranges collapse back into a single draw. Do not clip by centroid.
fn ranges(vertices:&[Vertex])->Vec<Range>{
    let mut out=Vec::new();
    // Tiny sectors should remain one call. Detailed sector geometry is
    // already emitted object-by-object, so ordered runs retain locality.
    let limit=if vertices.len()<=3000{vertices.len().max(3)}else{768};
    let partition=vertices.len()>3000;
    let mut first=0;
    let mut end=0;
    let mut bounds=Bounds::empty();
    let mut previous=Vec3::ZERO;
    for tri in vertices.chunks_exact(3){
        let center=(Vec3::from(tri[0].p)+Vec3::from(tri[1].p)+Vec3::from(tri[2].p))/3.;
        // Cut at object/face jumps instead of joining distant decorations
        // in a huge bounding box. Preserve submission order exactly.
        if end>first&&(end-first>=limit||(partition&&end-first>=6&&center.distance_squared(previous)>16.*16.)){
            out.push(Range{first,count:end-first,bounds:bounds.padded(0.05)});
            first=end;bounds=Bounds::empty();
        }
        for v in tri{bounds.add(v.p.into());}
        previous=center;end+=3;
    }
    if end>first{out.push(Range{first,count:end-first,bounds:bounds.padded(0.05)});}

    out
}
pub(super) fn prepare(id:usize,lod:u8)->Prepared{
    let mesh=sector(id,lod);
    let mut bounds=Bounds::empty();
    for v in &mesh.0{bounds.add(v.p.into());}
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
    let mut opaque=Vec::with_capacity(mesh.0.len());
    let mut glass=Vec::new();
    for tri in mesh.0.chunks_exact(3){
        if tri[0].c[3]==SHELTER_GLASS||tri[0].c[3]==facades::STORE_GLASS{glass.extend_from_slice(tri);}
        else{opaque.extend_from_slice(tri);}
    }
    Prepared{ranges:ranges(&opaque),glass_ranges:ranges(&glass),opaque:Geometry::single(&opaque),glass:Geometry::single(&glass),bounds,walls}
}
pub(super) fn visible_runs(ranges:&[Range],f:Frustum,clip:Option<Vec4>,mut draw:impl FnMut(usize,usize)){
    let mut run:Option<(usize,usize)>=None; // first, end
    for r in ranges{
        let outside=f.classify(r.bounds)==Visibility::Outside
            || clip.is_some_and(|p|r.bounds.projection(p).1<0.014);
        if outside{continue;}
        if let Some((first,end))=run{
            // A mobile GLES draw call has a fixed cost. Bridge tiny holes
            // instead of flooding the driver with miniature draws; the
            // few restored off-screen triangles are still clipped by GPU.
            if r.first-end<=384{run=Some((first,r.first+r.count));}
            else{draw(first,end-first);run=Some((r.first,r.first+r.count));}
        }else{run=Some((r.first,r.first+r.count));}
    }
    if let Some((first,end))=run{draw(first,end-first);}
}

#[cfg(test)]
mod tests{
 use super::*;
 use glam::{Mat4,vec3};
 fn bits(v:Vertex)->([u32;3],[i8;4],[u8;4]){(v.p.map(f32::to_bits),v.n,v.c)}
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
        let mut runs=vec![];visible_runs(&p.ranges,f,None,|first,count|runs.push((first,count)));
        assert!(runs.windows(2).all(|w|w[0].0+w[0].1<w[1].0));
        for r in &p.ranges{
            if f.classify(r.bounds)!=Visibility::Outside{assert!(runs.iter().any(|&(a,n)|a<=r.first&&a+n>=r.first+r.count));}
        }
    }
 }
}

// A bounded speculative CPU worker. GL upload remains on the render thread.
// If a sector is needed before preparation completes, exact synchronous
// fallback is retained: no missing geometry, lower LOD or delayed shadows.
#[cfg(not(target_arch="wasm32"))]
mod worker{
 use super::*;
 use std::{collections::VecDeque,sync::mpsc::{self,Receiver,SyncSender},thread};
 type Key=(usize,u8);
 pub(super) struct Prefetch{
    tx:Option<SyncSender<Key>>,rx:Receiver<(Key,Prepared)>,
    pending:Vec<Key>,ready:VecDeque<(Key,Prepared)>,
 }
 impl Prefetch{
    pub(super) fn new()->Self{
        let (tx,jobs)=mpsc::sync_channel::<Key>(2);
        let (done,rx)=mpsc::channel();
        let started=thread::Builder::new().name("veyra-city-prep".into()).spawn(move||{
            while let Ok((id,lod))=jobs.recv(){
                let mesh=prepare(id,lod);
                if done.send(((id,lod),mesh)).is_err(){break;}
            }
        }).is_ok();
        Self{tx:if started{Some(tx)}else{None},rx,pending:vec![],ready:VecDeque::new()}
    }
    pub(super) fn poll(&mut self){
        while let Ok((key,mesh))=self.rx.try_recv(){
            if let Some(i)=self.pending.iter().position(|&k|k==key){
                self.pending.swap_remove(i);
                if self.ready.len()>=6{self.ready.pop_front();}
                self.ready.push_back((key,mesh));
            }
        }
    }
    pub(super) fn take(&mut self,id:usize,lod:u8)->Prepared{
        self.poll();
        let key=(id,lod);
        if let Some(i)=self.ready.iter().position(|(k,_)|*k==key){
            return self.ready.remove(i).unwrap().1;
        }
        prepare(id,lod)
    }
    pub(super) fn request(&mut self,id:usize,lod:u8){
        let key=(id,lod);
        if self.pending.len()>=3||self.pending.contains(&key)||self.ready.iter().any(|(k,_)|*k==key){return;}
        if let Some(tx)=&self.tx{if tx.try_send(key).is_ok(){self.pending.push(key);}}
    }
    pub(super) fn clear(&mut self){self.ready.clear();self.pending.clear();}
 }
 #[cfg(test)]
 #[test]
 fn speculative_worker_prepares_exact_mesh_and_does_not_keep_stale_entries(){
    let mut worker=Prefetch::new();
    worker.request(98,2);
    let start=std::time::Instant::now();
    while worker.ready.is_empty()&&start.elapsed()<std::time::Duration::from_secs(3){
        std::thread::sleep(std::time::Duration::from_millis(5));worker.poll();
    }
    assert_eq!(worker.ready.len(),1,"native worker did not prepare sector");
    let cached=worker.take(98,2);let direct=prepare(98,2);
    assert_eq!(cached.opaque.indices,direct.opaque.indices);
    assert_eq!(cached.glass.indices,direct.glass.indices);
    for (a,b) in cached.opaque.vertices.iter().zip(&direct.opaque.vertices){
        assert_eq!((a.p.map(f32::to_bits),a.n,a.c),(b.p.map(f32::to_bits),b.n,b.c));
    }
    assert!(worker.ready.is_empty());
    worker.request(98,1);worker.clear();
    assert!(worker.ready.is_empty()&&worker.pending.is_empty());
 }
}
#[cfg(not(target_arch="wasm32"))]
pub(super) struct Prefetch(worker::Prefetch);
#[cfg(not(target_arch="wasm32"))]
impl Prefetch{
 pub(super) fn new()->Self{Self(worker::Prefetch::new())}
 pub(super) fn take(&mut self,id:usize,lod:u8)->Prepared{self.0.take(id,lod)}
 pub(super) fn poll(&mut self){self.0.poll()}
 pub(super) fn request(&mut self,id:usize,lod:u8){self.0.request(id,lod)}
 pub(super) fn clear(&mut self){self.0.clear()}
}
#[cfg(target_arch="wasm32")]
pub(super) struct Prefetch;
#[cfg(target_arch="wasm32")]
impl Prefetch{
 pub(super) fn new()->Self{Self}
 pub(super) fn take(&mut self,id:usize,lod:u8)->Prepared{prepare(id,lod)}
 pub(super) fn poll(&mut self){}
 pub(super) fn request(&mut self,_:usize,_:u8){}
 pub(super) fn clear(&mut self){}
}
