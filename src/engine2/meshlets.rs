//! Lossless software meshlets. Each cluster points into the original ordered
//! index buffer (no vertex duplication, quantization, LOD or mesh shader).
//! Conservative CPU visibility and indexed draws work on baseline Vulkan.
use crate::{indexed::Geometry, visibility::Bounds};
use super::culling::{Candidate, DrawCommand, PlaneSet};
use glam::{Vec3, Vec4};
use std::sync::Arc;

pub(crate) const MAX_VERTICES: usize = 64;
pub(crate) const MAX_TRIANGLES: usize = 126;
const EMPTY: u32 = u32::MAX;
const PAD: f32 = 0.35;
// Skip splits on tiny ranges and trade additional draws against actual
// triangle rejection. These are workload gates, never quality thresholds.
const MIN_INDICES: u32 = 96;
const SPLIT_COST_TRIANGLES: u32 = 96;
const MAX_SPANS: usize = 8;
pub(crate) const MAX_TABLE_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone,Copy,Debug)]
pub(crate) struct Meshlet {
    pub(crate) bounds: Bounds,
    pub(crate) first: u32,
    pub(crate) count: u16,
    pub(crate) vertices: u8,
    pub(crate) static_bounds: bool,
}
impl Meshlet {
    fn end(self)->u32{self.first+u32::from(self.count)}
}

// Fixed-size open-addressed per-cluster hash. No allocations per triangle,
// no scratch proportional to the complete world vertex count.
struct LocalIds{keys:[u32;128],count:usize}
impl LocalIds{
    fn new()->Self{Self{keys:[EMPTY;128],count:0}}
    #[inline] fn slot(&self,id:u32)->usize{
        let mut at=(id.wrapping_mul(0x9e3779b1)>>25) as usize;
        while self.keys[at]!=EMPTY&&self.keys[at]!=id{at=(at+1)&127;}
        at
    }
    #[inline] fn contains(&self,id:u32)->bool{self.keys[self.slot(id)]==id}
    fn insert(&mut self,id:u32){
        let at=self.slot(id);if self.keys[at]==EMPTY{self.keys[at]=id;self.count+=1;}
    }
    fn extra(&self,tri:&[u32])->usize{
        tri.iter().enumerate().filter(|(i,v)|!tri[..*i].contains(v)&&!self.contains(**v)).count()
    }
}
fn static_material(id:u8)->bool{
    // Preserve alpha-tested/deformed foliage, bobbing boats and uncertain
    // material classes using original conservative bounds and draw order.
    !matches!(id,17|20|25|32..=35|106|138|199..=205)
}
pub(crate) fn build(g:&Geometry, end:usize)->Option<Arc<[Meshlet]>>{
    if end==0||end>g.indices.len()||end%3!=0||end>u32::MAX as usize{return None;}
    let mut result=Vec::new();
    let mut first=0usize;let mut ids=LocalIds::new();let mut bounds=Bounds::empty();let mut safe=true;
    let emit=|result:&mut Vec<Meshlet>,first:usize,end:usize,ids:&LocalIds,bounds:Bounds,safe:bool|{
        result.push(Meshlet{bounds:bounds.padded(PAD),first:first as u32,count:(end-first) as u16,vertices:ids.count as u8,static_bounds:safe});
    };
    for (i,tri) in g.indices[..end].chunks_exact(3).enumerate(){
        let i=i*3;
        if i>first&&(i-first>=MAX_TRIANGLES*3||ids.count+ids.extra(tri)>MAX_VERTICES){
            emit(&mut result,first,i,&ids,bounds,safe);
            if result.len()*std::mem::size_of::<Meshlet>()>MAX_TABLE_BYTES{return None;}
            first=i;ids=LocalIds::new();bounds=Bounds::empty();safe=true;
        }
        for &id in tri{
            if id==EMPTY{return None;}
            ids.insert(id);let v=g.vertices.get(id as usize)?;let p=Vec3::from(v.p);
            safe &= p.is_finite() && static_material(v.c[3]);
            bounds.add(p);
        }
    }
    if end>first{emit(&mut result,first,end,&ids,bounds,safe);}
    Some(result.into())
}
#[derive(Clone)]
pub(crate) struct Group{base:u32,end:u32,blocks:Arc<[Meshlet]>}
impl Group{
    pub(crate) fn new(base:u32,blocks:Arc<[Meshlet]>)->Option<Self>{
        let end=base.checked_add(blocks.last()?.end())?;
        Some(Self{base,end,blocks})
    }
    pub(crate) fn bytes(&self)->usize{self.blocks.len()*std::mem::size_of::<Meshlet>()}
}
#[derive(Default)]
pub(crate) struct MeshletIndex{groups:Vec<Group>}
impl MeshletIndex{
    pub(crate) fn new(mut groups:Vec<Group>)->Self{
        groups.sort_unstable_by_key(|g|g.base);
        if groups.windows(2).any(|x|x[0].end>x[1].base){return Self::default();}
        Self{groups}
    }
    pub(crate) fn from_geometry(g:&Geometry)->Self{
        let group=build(g,g.indices.len()).and_then(|b|Group::new(0,b));
        Self::new(group.into_iter().collect())
    }
    pub(crate) fn bytes(&self)->usize{self.groups.iter().map(Group::bytes).sum()}
    pub(crate) fn count(&self)->usize{self.groups.iter().map(|g|g.blocks.len()).sum()}
    pub(crate) fn is_empty(&self)->bool{self.groups.is_empty()}
    fn group(&self,first:u32,end:u32)->Option<&Group>{
        let i=self.groups.partition_point(|g|g.end<=first);
        self.groups.get(i).filter(|g|g.base<=first&&g.end>=end)
    }
    #[cfg(feature="software-hiz")]
    pub(crate) fn static_range_bounds(&self,first:u32,count:u32)->Option<Bounds>{
        let end=first.checked_add(count)?;
        if count==0{return None;}
        let g=self.group(first,end)?;
        let start=first-g.base;let stop=end-g.base;
        let i=g.blocks.partition_point(|m|m.end()<=start);
        let mut cursor=start;let mut bounds=Bounds::empty();
        for m in &g.blocks[i..]{
            if cursor>=stop{break;}
            if m.first>cursor||m.end()<=cursor||!m.static_bounds{return None;}
            bounds.add(m.bounds.lo);bounds.add(m.bounds.hi);
            cursor=m.end().min(stop);
        }
        (cursor==stop).then_some(bounds)
    }
    #[cfg(target_os="linux")]
    pub(crate) fn diagnostics(&self)->Vec<Candidate>{
        self.groups.iter().flat_map(|g|g.blocks.iter().filter(|m|m.static_bounds).map(move|m|Candidate::new(m.bounds.lo,m.bounds.hi,m.count as u32,g.base+m.first))).collect()
    }
}

#[derive(Default,Debug,Clone,Copy)]
pub(crate) struct Stats{
    pub(crate) tested:u64,
    pub(crate) rejected:u64,
    pub(crate) removed_triangles:u64,
    pub(crate) refined_ranges:u64,
    pub(crate) extra_ranges:u64,
    pub(crate) cost_rejections:u64,
}
fn entirely_inside(p:&PlaneSet,c:&Candidate)->bool{
    let lo=Vec3::from_array(c.min[..3].try_into().unwrap());let hi=Vec3::from_array(c.max[..3].try_into().unwrap());
    if !lo.is_finite()||!hi.is_finite()||lo.cmpgt(hi).any(){return false;}
    let center=lo*0.5+hi*0.5;let extent=hi*0.5-lo*0.5;
    p.planes.iter().all(|a|{
        let a=Vec4::from_array(*a);let n=a.truncate();
        let margin=0.003+2.0e-6*(n.abs().dot(center.abs()+extent)+a.w.abs());
        let lower=n.dot(center)+a.w-n.abs().dot(extent);
        lower.is_finite()&&margin.is_finite()&&lower>=margin
    })
}
#[cfg(not(target_os="android"))]
fn disabled()->bool{std::env::var_os("VEYRA_MESHLETS_OFF").is_some()}
#[cfg(target_os="android")]
fn disabled()->bool{false}

/// Only refine a visible original candidate at its boundary. Source page,
/// instance, shader selection and every surviving index remain unchanged.
/// If a range is not completely covered by valid resident metadata, fail open.
pub(crate) fn select(index:&MeshletIndex,planes:&PlaneSet,c:Candidate,out:&mut Vec<Candidate>,stats:&mut Stats,enabled:bool){
    out.clear();
    if c.index_count==0||!planes.visible(&c){return;}
    if !enabled||index.is_empty()||c.index_count<MIN_INDICES||entirely_inside(planes,&c){out.push(c);return;}
    let Some(end)=c.first_index.checked_add(c.index_count) else{out.push(c);return;};
    let Some(g)=index.group(c.first_index,end) else{out.push(c);return;};
    let start=c.first_index-g.base;let stop=end-g.base;
    let i=g.blocks.partition_point(|m|m.end()<=start);
    let mut cursor=start;let mut removed=0u32;let mut lost=0u64;
    for &m in &g.blocks[i..]{
        if cursor>=stop{break;}
        let a=m.first.max(start);let b=m.end().min(stop);
        if a!=cursor||b<=a||(b-a)%3!=0||a%3!=0{
            out.clear();out.push(c);return;
        }
        stats.tested+=1;debug_assert!(usize::from(m.vertices)<=MAX_VERTICES);
        let bounds=Candidate::new(m.bounds.lo,m.bounds.hi,b-a,g.base+a);
        if m.static_bounds&&!planes.visible(&bounds){removed+=b-a;lost+=1;}
        else if let Some(last)=out.last_mut().filter(|x|x.first_index+x.index_count==g.base+a){
            last.index_count+=b-a;
        }else{out.push(Candidate{index_count:b-a,first_index:g.base+a,..c});}
        cursor=b;
    }
    if cursor!=stop {out.clear();out.push(c);return;}
    let extra=out.len().saturating_sub(1);
    if removed==0||out.len()>MAX_SPANS||removed/3 < (extra as u32)*SPLIT_COST_TRIANGLES{
        if removed>0{stats.cost_rejections+=1;}
        out.clear();out.push(c);return;
    }
    stats.rejected+=lost;stats.removed_triangles+=u64::from(removed/3);
    stats.refined_ranges+=1;stats.extra_ranges+=extra as u64;
}
/// Mobile default: trim invisible end clusters from already-coalesced
/// baseline draws. Interior holes stay submitted: no extra draw calls or
/// material transitions. A mostly visible draw costs at most two tests.
pub(crate) fn trim_draw(index:&MeshletIndex,planes:&PlaneSet,mut draw:DrawCommand,stats:&mut Stats)->Option<DrawCommand>{
    if draw.index_count<MIN_INDICES||index.is_empty(){return Some(draw);}
    let Some(end)=draw.first_index.checked_add(draw.index_count) else{return Some(draw);};
    let Some(g)=index.group(draw.first_index,end) else{return Some(draw);};
    let (start,stop)=(draw.first_index-g.base,end-g.base);
    let mut a=start;let mut b=stop;
    let mut lo=g.blocks.partition_point(|m|m.end()<=a);
    let mut hi=g.blocks.partition_point(|m|m.first<b);
    let rejected=|m:Meshlet|m.static_bounds&&!planes.visible(&Candidate::new(m.bounds.lo,m.bounds.hi,m.count as u32,g.base+m.first));
    let mut removed=0u64;
    while a<b&&lo<hi{
        let m=g.blocks[lo];
        if m.first>a||m.end()<=a{return Some(draw);}
        stats.tested+=1;if !rejected(m){break;}
        a=m.end().min(b);lo+=1;removed+=1;
    }
    while a<b&&lo<hi{
        let m=g.blocks[hi-1];
        if m.first>=b||m.end()<b{return Some(draw);}
        stats.tested+=1;if !rejected(m){break;}
        b=m.first.max(a);hi-=1;removed+=1;
    }
    if a>b||(a-start)%3!=0||(stop-b)%3!=0{return Some(draw);}
    let lost=(a-start)+(stop-b);
    if lost==0{return Some(draw);}
    stats.rejected+=removed;stats.removed_triangles+=u64::from(lost/3);stats.refined_ranges+=1;
    if a==b{return None;}
    draw.first_index=g.base+a;draw.index_count=b-a;Some(draw)
}
/// Trim only consecutive, proven-hidden end clusters. Keep interior holes to
/// avoid increasing the number of commands or changing material order.
#[cfg(feature="software-hiz")]
pub(crate) fn trim_hiz(index:&MeshletIndex,vp:glam::Mat4,mut d:DrawCommand,h:&mut super::hiz::Pyramid)->Option<DrawCommand>{
    if d.index_count<96||d.first_instance!=0||d.instance_count!=1{return Some(d);}
    let Some(stop)=d.first_index.checked_add(d.index_count)else{return Some(d)};
    let Some(g)=index.group(d.first_index,stop)else{return Some(d)};
    let (start,stop)=(d.first_index-g.base,stop-g.base);
    let (mut a,mut b)=(start,stop);
    let mut lo=g.blocks.partition_point(|m|m.end()<=a);
    let mut hi=g.blocks.partition_point(|m|m.first<b);
    let mut rejected=0;
    let mut hidden=|m:&Meshlet|{
        h.stats.tested+=1;
        m.static_bounds&&super::hiz::query(m.bounds,vp).is_some_and(|q|h.occluded(q))
    };
    while a<b&&lo<hi{
        let m=&g.blocks[lo];if m.first>a||m.end()<=a{return Some(d);}
        if !hidden(m){break;}a=m.end().min(b);lo+=1;rejected+=1;
    }
    while a<b&&lo<hi{
        let m=&g.blocks[hi-1];if m.first>=b||m.end()<b{return Some(d);}
        if !hidden(m){break;}b=m.first.max(a);hi-=1;rejected+=1;
    }
    if a>b||(a-start)%3!=0||(stop-b)%3!=0{return Some(d);}
    h.stats.rejected+=rejected;h.stats.triangles+=u64::from(((a-start)+(stop-b))/3);
    if a==b{return None;}d.first_index=g.base+a;d.index_count=b-a;Some(d)
}
pub(crate) fn active()->bool{!disabled()}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{mesh::Vertex,engine2::culling::ClipDepth};
    use glam::Mat4;
    fn v(x:f32,y:f32)->Vertex{Vertex{p:[x,y,0.],n:[0;4],c:[0,0,0,1]}}
    fn sample()->Geometry{
        let mut g=Geometry::default();
        for i in 0..120{
            let x=if i<60{0.0}else{10.0};
            let base=g.vertices.len() as u32;
            g.vertices.extend([v(x,0.),v(x+0.1,0.),v(x,0.1)]);
            g.indices.extend([base,base+1,base+2]);
        }
        g
    }
    #[test]fn exact_partition_no_remap_and_bounded_clusters(){
        let g=sample();let m=build(&g,g.indices.len()).unwrap();let mut end=0;
        for x in m.iter(){
            assert_eq!(x.first,end);end=x.end();assert!((x.count as usize)/3<=MAX_TRIANGLES);
            let mut ids=g.indices[x.first as usize..end as usize].to_vec();ids.sort_unstable();ids.dedup();
            assert_eq!(ids.len(),x.vertices as usize);assert!(ids.len()<=MAX_VERTICES);
            for i in ids{let p=Vec3::from(g.vertices[i as usize].p);assert!(p.cmpge(x.bounds.lo).all()&&p.cmple(x.bounds.hi).all());}
        }
        assert_eq!(end as usize,g.indices.len());
    }
    #[test]fn refines_only_original_span_and_retains_base_and_instance(){
        let g=sample();let index=MeshletIndex::from_geometry(&g);
        let p=PlaneSet::from_matrix(Mat4::IDENTITY,ClipDepth::GlMinusOneToOne);
        let mut c=Candidate::new(Vec3::splat(-0.5),Vec3::new(12.,1.,1.),g.indices.len()as u32,0);
        c.vertex_offset=313;c.first_instance=9;
        let mut out=vec![];let mut s=Stats::default();select(&index,&p,c,&mut out,&mut s,true);
        assert!(s.removed_triangles>0);assert_eq!(out.len(),1);assert_eq!(out[0].first_index,0);
        assert!(out[0].index_count>=180&&out[0].index_count<c.index_count);
        assert_eq!((out[0].vertex_offset,out[0].first_instance),(313,9));
        // Clip to a subrange spanning cluster boundaries, never submit outside.
        c.first_index=3;c.index_count-=6;select(&index,&p,c,&mut out,&mut s,true);
        assert!(out.iter().all(|r|r.first_index>=3&&r.first_index+r.index_count<=3+c.index_count));
        select(&index,&p,c,&mut out,&mut s,false);assert_eq!(out,vec![c]);
    }
    #[test]fn unsupported_or_uncovered_or_deformed_ranges_fail_open(){
        let mut g=sample();for v in &mut g.vertices{v.c[3]=32;}
        let index=MeshletIndex::from_geometry(&g);
        let p=PlaneSet::from_matrix(Mat4::IDENTITY,ClipDepth::GlMinusOneToOne);
        let c=Candidate::new(Vec3::splat(-1.),Vec3::splat(12.),g.indices.len() as u32,0);
        let mut out=vec![];let mut s=Stats::default();select(&index,&p,c,&mut out,&mut s,true);assert_eq!(out,vec![c]);
        let missing=Candidate{index_count:c.index_count+3,..c};select(&index,&p,missing,&mut out,&mut s,true);assert_eq!(out,vec![missing]);
    }
    #[test]fn trim_default_never_increases_draws_and_preserves_visible_order(){
        let g=sample();let index=MeshletIndex::from_geometry(&g);
        let p=PlaneSet::from_matrix(Mat4::IDENTITY,ClipDepth::GlMinusOneToOne);
        let d=DrawCommand{index_count:360,first_index:0,instance_count:1,vertex_offset:13,first_instance:4};
        let mut s=Stats::default();let out=trim_draw(&index,&p,d,&mut s).unwrap();
        assert!(out.index_count<d.index_count&&out.index_count>=180);assert_eq!(out.first_index,0);
        assert_eq!((out.vertex_offset,out.first_instance),(13,4));assert_eq!(s.extra_ranges,0);
    }
    #[test]fn duplicated_triangle_vertices_count_once(){
        let mut g=Geometry::default();g.vertices.push(v(0.,0.));g.indices=vec![0;900];
        let b=build(&g,900).unwrap();assert_eq!(b.len(),3);assert!(b.iter().all(|x|x.vertices==1));
    }
}
