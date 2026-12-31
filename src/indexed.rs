//! Exact indexed geometry and sub-tile batches. No position quantization,
//! vertex decimation, texture changes or discarded scene triangles.
use crate::{mesh::Vertex,scenery::{MapMesh,Tile},visibility::Bounds};
use glam::Vec3;
use std::collections::BTreeMap;
use crate::vertex_table::VertexTable;
#[cfg(test)]
use crate::vertex_table::key;

#[derive(Default)]
pub(crate) struct Geometry {pub(crate) vertices:Vec<Vertex>,pub(crate) indices:Vec<u32>}
// Streaming indexed builder for already ordered triangle lists. Avoid
// constructing an additional expanded mesh, and avoid computing unused
// per-triangle bounds/material flags for a single indexed buffer.
pub(crate) struct GeometryBuilder{g:Geometry,cache:VertexTable}
impl GeometryBuilder{
    pub(crate) fn new(expected:usize)->Self{
        Self{g:Geometry{vertices:Vec::with_capacity(expected/2),indices:Vec::with_capacity(expected)},
             cache:VertexTable::new(expected)}
    }
    pub(crate) fn triangle(&mut self,tri:&[Vertex]){
        debug_assert_eq!(tri.len(),3);
        for &v in tri{
            let id=self.cache.intern(&mut self.g.vertices,v);
            self.g.indices.push(id);
        }
    }
    pub(crate) fn finish(self)->Geometry{self.g}
}
#[derive(Clone,Copy)]
pub(crate) struct Chunk {pub(crate) bounds:Bounds,pub(crate) first:usize,pub(crate) count:usize,pub(crate) reflects_wet:bool,pub(crate) uses_wet:bool,pub(crate) terrain_class:u8,pub(crate) shadow_cutout:bool,pub(crate) color_cutout:bool,pub(crate) sub_first:usize,pub(crate) sub_count:usize,pub(crate) road_first:usize,pub(crate) road_count:usize}
pub(crate) struct DrawTile {pub(crate) legacy:Tile,pub(crate) bounds:Bounds,pub(crate) chunks:Vec<Chunk>,pub(crate) terrain_class:u8,pub(crate) shadow_cutout:bool,pub(crate) color_cutout:bool}
fn material_class(m:u8)->u8{
    match m {40=>1,2|90|91=>2,100=>5,
        1 if cfg!(feature="material-streams")=>7,
        13 if cfg!(feature="material-streams")=>8,
        10 if cfg!(feature="material-streams")=>9,
        206 if cfg!(feature="material-streams")=>10,
        207 if cfg!(feature="material-streams")=>11,
        0 if cfg!(feature="material-streams")=>12,
        9 if cfg!(feature="material-streams")=>13,
        36 if cfg!(feature="material-streams")=>14,
        17 if cfg!(feature="material-streams")=>15,
        55 if cfg!(feature="material-streams")=>16,
        17|25|32..=35|106=>0,
        _ if cfg!(feature="material-streams")=>17,
        _=>0}
}
#[derive(Default)]
struct Flags {reflects:bool,uses:bool,class:Option<u8>,cutout:bool,color_cutout:bool}
impl Flags{
    fn add(&mut self,m:u8){
        self.reflects|=!matches!(m,1|2|13|40|90|91|100);
        self.uses|=matches!(m,1|13|40);
        let class=material_class(m);
        self.class=Some(match self.class {None=>class,Some(c) if c==class=>class,_=>0});
        self.cutout|=m==17||m==106||(32..=35).contains(&m);
        // Material 25 has a fence/panel discard in the color shader only.
        self.color_cutout |= matches!(m,17|25|32..=35|106);
    }
    fn chunk(self,bounds:Bounds,first:usize,count:usize)->Chunk{Chunk{bounds,first,count,reflects_wet:self.reflects,uses_wet:self.uses,terrain_class:self.class.unwrap_or(0),shadow_cutout:self.cutout,color_cutout:self.color_cutout,sub_first:0,sub_count:0,road_first:0,road_count:0}}
}
pub(crate) struct PreparedWorld {pub(crate) geometry:Geometry,pub(crate) tiles:Vec<DrawTile>,pub(crate) meadow:Vec<crate::scenery::flora::Patch>,pub(crate) original_vertices:usize,pub(crate) micro_chunks:Vec<MicroChunk>,pub(crate) road_ranges:Vec<(usize,usize,u8)>}

impl Geometry {
 fn emit(&mut self,cache:&mut VertexTable,triangle:&[Vertex],bounds:&mut Bounds,flags:&mut Flags){
   debug_assert_eq!(triangle.len(),3);
   // Fragment shader uses the last provoking vertex; preserve its order.
   flags.add(triangle[2].c[3]);
   for &v in triangle{
     bounds.add(Vec3::from(v.p));
     let id=cache.intern(&mut self.vertices,v);
     self.indices.push(id);
   }
 }
 pub(crate) fn single(data:&[Vertex])->Self{
   let mut builder=GeometryBuilder::new(data.len());
   for tri in data.chunks_exact(3){builder.triangle(tri);}
   builder.finish()
 }
 // Spatial subchunks within the original 64m tile. Parent range and LOD
 // decisions remain untouched. Large triangles are assigned by centroid, but
 // their COMPLETE bounds are retained (not clipped to the cell).
 pub(crate) fn append(&mut self,data:&[Vertex],cell:f32,min_triangles:usize,pad:f32)->Vec<Chunk>{
   assert_eq!(data.len()%3,0);
   let mut cache=VertexTable::new(data.len());let mut chunks=Vec::new();
   let mut bins:BTreeMap<(i32,i32),Vec<usize>>=BTreeMap::new();
   let partition=data.len()/3>min_triangles;
   if partition {
      for (i,tri) in data.chunks_exact(3).enumerate(){
       let c=(Vec3::from(tri[0].p)+Vec3::from(tri[1].p)+Vec3::from(tri[2].p))/3.;
       let b=((c.x/cell).floor()as i32,(c.z/cell).floor()as i32);bins.entry(b).or_default().push(i*3);
      }
   }
   if !partition || bins.len()<=1{
      let first=self.indices.len();let mut bounds=Bounds::empty();let mut flags=Flags::default();
      for tri in data.chunks_exact(3){self.emit(&mut cache,tri,&mut bounds,&mut flags);}
      if !data.is_empty(){chunks.push(flags.chunk(bounds.padded(pad),first,self.indices.len()-first));}
   }else{
      for indices in bins.values(){
        let first=self.indices.len();let mut bounds=Bounds::empty();let mut flags=Flags::default();
        for &i in indices{self.emit(&mut cache,&data[i..i+3],&mut bounds,&mut flags);}
        chunks.push(flags.chunk(bounds.padded(pad),first,self.indices.len()-first));
      }
   }
   chunks
 }
}

// Fine ordered runs within large original spatial chunks. They are used
// only for boundary/clip intersections: fully-in-view chunks keep one draw.
// Every triangle retains its original index order, vertices and materials.
#[derive(Clone, Copy)]
pub(crate) struct MicroChunk {
    pub bounds: Bounds,
    pub first: u32,
    pub count: u16,
    pub reflects_wet: bool,
}

fn refine(g: &Geometry, chunk: &mut Chunk, out: &mut Vec<MicroChunk>) {
    const LIMIT: usize = 288; // 96 triangles
    if chunk.count <= LIMIT { return; }
    let mut first = chunk.first;
    let mut original = first;
    let mut b = Bounds::empty();
    let mut flags = Flags::default();
    let mut previous = Vec3::ZERO;
    chunk.sub_first = out.len();
    let end = first + chunk.count;
    let mut finish = |a: usize, z: usize, bounds: Bounds, flags: Flags| {
        out.push(MicroChunk {
            first: a.try_into().expect("world element offset"),
            count: (z - a).try_into().expect("micro chunk length"),
            bounds: bounds.padded(0.30),
            reflects_wet: flags.reflects,
        });
    };
    for i in (chunk.first..end).step_by(3) {
        let v = std::array::from_fn::<_,3,_>(|j| g.vertices[g.indices[i+j] as usize]);
        let center = (Vec3::from(v[0].p) + Vec3::from(v[1].p) + Vec3::from(v[2].p)) / 3.;
        // Retain every previous split. A finer cut may never merge across
        // an old rejection boundary or change the provoking vertex.
        let split = chunk.count > 768 && (i-original >= 768 ||
            (i-original >= 96 && center.distance_squared(previous) > 8.*8.));
        if split { original = i; }
        if split || i-first >= LIMIT {
            finish(first, i, b, flags);
            first = i;
            b = Bounds::empty();
            flags = Flags::default();
        }
        flags.add(v[2].c[3]);
        for x in v { b.add(Vec3::from(x.p)); }
        previous = center;
    }
    if end > first { finish(first, end, b, flags); }
    chunk.sub_count = out.len() - chunk.sub_first;
}
pub(crate) fn prepare(map:MapMesh,fine_culling:bool)->PreparedWorld{
    let MapMesh{meadow,blocks,tiles,count}=map;
    // Consuming blocks one by one limits the coexistence of the old and new
    // mesh in CPU memory. GPU only receives compact positions and indices.
    let mut geometry=Geometry::default();
    geometry.indices.reserve_exact(count);
    // Avoid relocating a large, half-built VBO on the final capacity jump.
    geometry.vertices.reserve_exact(count * 3 / 8);
    let mut out=Vec::with_capacity(tiles.len());
    let mut micro_chunks=Vec::with_capacity(if fine_culling { count / 160 } else { 0 });
    if cfg!(feature="material-streams") {
        // Compile the same immutable world into material-major GPU pages.
        // Only one temporary tile/class vector at a time; do not duplicate
        // the whole scenery mesh in CPU memory.
        out.extend(tiles.into_iter().map(|legacy|DrawTile{
            legacy,bounds:Bounds::empty(),chunks:vec![],terrain_class:0,
            shadow_cutout:false,color_cutout:false,
        }));
        let mut groups=vec![0u32;blocks.len()];
        for (mask,block) in groups.iter_mut().zip(&blocks) {
            for tri in block.0.chunks_exact(3){*mask|=1<<material_class(tri[2].c[3]);}
        }
        let mut scratch=Vec::new();
        for class in 0..=17 {
            for (i,block) in blocks.iter().enumerate() {
                if groups[i]&(1<<class)==0 {continue;}
                let cell=if out[i].legacy.lod>=7{32.}else{16.};
                let data=if groups[i]==1<<class {&block.0[..]}else{
                    scratch.clear();
                    for tri in block.0.chunks_exact(3) {
                        if material_class(tri[2].c[3])==class {scratch.extend_from_slice(tri);}
                    }
                    &scratch[..]
                };
                let mut chunks=geometry.append(data,cell,1700,0.30);
                if fine_culling{for c in &mut chunks{refine(&geometry,c,&mut micro_chunks);}}
                for c in &chunks{
                    out[i].bounds.union(c.bounds);
                    out[i].shadow_cutout|=c.shadow_cutout;
                    out[i].color_cutout|=c.color_cutout;
                }
                out[i].chunks.append(&mut chunks);
            }
        }
        for tile in &mut out {
            let class=tile.chunks.first().map_or(0,|c|c.terrain_class);
            tile.terrain_class=if tile.chunks.iter().all(|c|c.terrain_class==class){class}else{0};
        }
    } else {
        for (legacy,block) in tiles.into_iter().zip(blocks){
            let cell=if legacy.lod>=7 {32.}else{16.};
            let mut chunks=geometry.append(&block.0,cell,1700,0.30);
            let mut bounds=Bounds::empty();for c in &chunks{bounds.union(c.bounds);}
            let class=chunks.first().map_or(0,|c|c.terrain_class);
            let terrain_class=if chunks.iter().all(|c|c.terrain_class==class){class}else{0};
            let shadow_cutout=chunks.iter().any(|c|c.shadow_cutout);
            if fine_culling{for c in &mut chunks{refine(&geometry,c,&mut micro_chunks);}}
            let color_cutout=chunks.iter().any(|c|c.color_cutout);
            out.push(DrawTile{legacy,bounds,chunks,terrain_class,shadow_cutout,color_cutout});
        }
    }
    let mut road_ranges=Vec::new();
    if cfg!(feature="road-depth-prepass")&&!cfg!(feature="material-streams") {
        for c in out.iter_mut().flat_map(|t|&mut t.chunks){
            c.road_first=road_ranges.len();
            let mut run:Option<(usize,usize)>=None;
            for i in (c.first..c.first+c.count).step_by(3){
                let m=geometry.vertices[geometry.indices[i+2] as usize].c[3];
                if matches!(m,1|13|40) {
                    if let Some((a,n))=run{run=Some((a,n+3));}else{run=Some((i,3));}
                }else if let Some((a,n))=run.take(){road_ranges.push((a,n,0));}
            }
            if let Some((a,n))=run{road_ranges.push((a,n,0));}
            c.road_count=road_ranges.len()-c.road_first;
        }
    }
    assert_eq!(geometry.indices.len(),count);
    PreparedWorld{geometry,tiles:out,meadow,original_vertices:count,micro_chunks,road_ranges}
}

#[cfg(test)]
mod tests {
 use super::*;use crate::mesh::{Mesh,Vertex};use glam::vec3;
 #[test]
 fn indexing_reconstructs_every_vertex_bit_exactly(){
  let mut m=Mesh::default();m.block(vec3(0.,2.,0.),vec3(2.,4.,2.),0x123456);
  let g=Geometry::single(&m.0);
  assert!(g.vertices.len()<m.0.len());assert_eq!(g.indices.len(),m.0.len());
  for (&i,&v) in g.indices.iter().zip(&m.0){assert!(key(g.vertices[i as usize])==key(v));}
 }
 #[test]
 fn subchunks_cover_all_original_triangles_without_loss(){
  use std::collections::HashMap;
  let mut data=vec![];
  for z in 0..64 {for x in 0..64{
    let p=vec3(x as f32,0.,z as f32);let m=if x%2==0{40<<24}else{90<<24};
    data.extend([p,p+Vec3::Z,p+Vec3::X].map(|v|Vertex::new(v,Vec3::Y,m)));
  }}
  let mut g=Geometry::default();let chunks=g.append(&data,16.,5,0.30);
  assert_eq!(chunks.len(),16);assert!(chunks.iter().all(|c|!c.reflects_wet));
  let mut source=HashMap::new();for t in data.chunks_exact(3){*source.entry([key(t[0]),key(t[1]),key(t[2])]).or_insert(0i32)+=1;}
  for c in chunks{
   for t in g.indices[c.first..c.first+c.count].chunks_exact(3){
    let a=[g.vertices[t[0]as usize],g.vertices[t[1]as usize],g.vertices[t[2]as usize]];
    for v in a{let p=Vec3::from(v.p);assert!(p.cmpge(c.bounds.lo).all()&&p.cmple(c.bounds.hi).all());}
    *source.get_mut(&[key(a[0]),key(a[1]),key(a[2])]).unwrap()-=1;
   }
  }
  assert!(source.values().all(|&n|n==0));
 }
}
#[cfg(test)]
#[test]
fn complete_world_fits_compact_indexed_storage_without_dropping_triangles(){
    let mut w=crate::road::World::new();let old=crate::scenery::build(&mut w);
    fn digest(tris:impl Iterator<Item=[Vertex;3]>)->(u64,u64,u64) {
        let (mut sum,mut mix,mut n)=(0u64,0u64,0u64);
        for tri in tris {
            use std::hash::{Hash,Hasher};
            let mut h=std::collections::hash_map::DefaultHasher::new();
            [key(tri[0]),key(tri[1]),key(tri[2])].hash(&mut h);
            let x=h.finish();
            sum=sum.wrapping_add(x);mix=mix.wrapping_add(x.rotate_left(23)^x.wrapping_mul(0x9e3779b185ebca87));
            n+=1;
        }
        (sum,mix,n)
    }
    let original=digest(old.blocks.iter().flat_map(|b|b.0.chunks_exact(3).map(|t|[t[0],t[1],t[2]])));
    let count=old.count;let prepared=prepare(old,true);
    let candidate=digest(prepared.geometry.indices.chunks_exact(3).map(|t|[0,1,2].map(|i|prepared.geometry.vertices[t[i] as usize])));
    assert_eq!(original,candidate,"world triangle positions, normals or materials changed");
    eprintln!("Exact triangle multiset checksum: {original:?}");

    assert_eq!(prepared.geometry.indices.len(),count);
    assert_eq!(prepared.original_vertices,count);
    if cfg!(feature="road-depth-prepass")&&!cfg!(feature="material-streams"){
        let actual=prepared.road_ranges.iter().map(|&(a,n,_)|{
            assert_eq!(a%3,0);assert_eq!(n%3,0);
            for ids in prepared.geometry.indices[a..a+n].chunks_exact(3){
                assert!(matches!(prepared.geometry.vertices[ids[2] as usize].c[3],1|13|40));
            }
            n/3
        }).sum::<usize>();
        let expected=prepared.geometry.indices.chunks_exact(3).filter(|t|
            matches!(prepared.geometry.vertices[t[2] as usize].c[3],1|13|40)).count();
        assert_eq!(actual,expected,"depth-only pass must contain exactly the original opaque road triangles");
    }
    let bytes=prepared.geometry.vertices.len()*20+prepared.geometry.indices.len()*4;
    let chunks:usize=prepared.tiles.iter().map(|t|t.chunks.len()).sum();
    let all_tri:usize=prepared.tiles.iter().flat_map(|t|&t.chunks).map(|c|c.count/3).sum();
    assert_eq!(all_tri,count/3);
    let mut n=0;
    for c in prepared.tiles.iter().flat_map(|t|&t.chunks){
        if c.sub_count==0{continue}
        let runs=&prepared.micro_chunks[c.sub_first..c.sub_first+c.sub_count];
        let mut end=c.first;
        for r in runs{
            assert_eq!(r.first as usize,end);end+=r.count as usize;
            assert_eq!(r.count%3,0);
            assert!(r.count <= 288);
            for &i in &prepared.geometry.indices[r.first as usize..end]{
                let p=Vec3::from(prepared.geometry.vertices[i as usize].p);
                assert!(p.cmpge(r.bounds.lo).all()&&p.cmple(r.bounds.hi).all());
            }
        }
        assert_eq!(end,c.first+c.count);n+=runs.len();
    }
    assert!(n>0);eprintln!("Fine conservative index ranges {n}, {} metadata bytes",n*std::mem::size_of::<MicroChunk>());
    assert!(chunks>2000&&bytes<(count*20)*7/10,"buffer size {bytes}/{}, chunks {chunks}",count*20);
    let pages=index_pages(&prepared.geometry.indices).expect("world fits 16-bit index pages");
    let compact=prepared.geometry.vertices.len()*20+prepared.geometry.indices.len()*2;
    assert!(pages.len()>1&&pages.len()<200&&compact<bytes);
    assert_eq!(pages.iter().map(|p|p.count).sum::<usize>(),count);
    eprintln!("World: {count} original vertices, {} unique, {bytes} legacy indexed GPU bytes, {compact} compact bytes, {} pages",prepared.geometry.vertices.len(),pages.len());
}

// A GLES3-compatible 16-bit page is an index interval whose referenced
// positions fit within a 65536-vertex span. Vertex attributes are bound at
// that page's base offset, so no vertices are re-encoded or duplicated.
#[derive(Clone,Copy,Debug)]
pub(crate) struct IndexPage{pub first:usize,pub count:usize,pub base:u32}
pub(crate) fn index_pages(indices:&[u32])->Option<Vec<IndexPage>>{
    assert_eq!(indices.len()%3,0);
    let mut pages=Vec::new();
    let (mut first,mut lo,mut hi)=(0, u32::MAX, 0);
    for (i,tri) in indices.chunks_exact(3).enumerate(){
        let a=tri[0].min(tri[1]).min(tri[2]);let b=tri[0].max(tri[1]).max(tri[2]);
        if b-a>65535{return None;}
        if hi.max(b)-lo.min(a)>65535{
            pages.push(IndexPage{first,count:i*3-first,base:lo});
            first=i*3;lo=a;hi=b;
        }else{lo=lo.min(a);hi=hi.max(b);}
    }
    if first<indices.len(){pages.push(IndexPage{first,count:indices.len()-first,base:lo});}
    Some(pages)
}
#[cfg(test)]
#[test]
fn sixteen_bit_world_pages_reconstruct_all_indices_and_split_only_at_triangles(){
    let mut indices=Vec::new();
    for i in 0..150000u32{indices.extend([i,i+1,i+2]);}
    let pages=index_pages(&indices).unwrap();
    assert!(pages.len()>=3);
    let mut end=0;
    for p in pages{
        assert_eq!(p.first,end);assert_eq!(p.count%3,0);end+=p.count;
        for &i in &indices[p.first..end]{assert_eq!(p.base+u16::try_from(i-p.base).unwrap() as u32,i);}
    }
    assert_eq!(end,indices.len());
    assert!(index_pages(&[0,70000,1]).is_none());
    assert!(index_pages(&[]).unwrap().is_empty());
}

// An immutable GPU upload can be assembled without an EGL context. The same
// representation is usable by future streamed assets that outgrow 16 bits.
pub(crate) enum Elements {
    Short(Vec<u16>),
    Wide(Vec<u32>),
}

pub(crate) struct Upload {
    pub vertices: Vec<Vertex>,
    pub elements: Elements,
}

impl Upload {
    pub fn pack(g: Geometry) -> Self {
        let elements = if g.vertices.len() <= 65536 {
            Elements::Short(g.indices.into_iter().map(|i| u16::try_from(i).expect("mesh index")).collect())
        } else {
            Elements::Wide(g.indices)
        };
        Self { vertices: g.vertices, elements }
    }

    pub fn bytes(&self) -> usize {
        self.vertices.capacity() * std::mem::size_of::<Vertex>() + match &self.elements {
            Elements::Short(v) => v.capacity() * 2,
            Elements::Wide(v) => v.capacity() * 4,
        }
    }

    pub fn is_empty(&self) -> bool {
        match &self.elements {
            Elements::Short(v) => v.is_empty(),
            Elements::Wide(v) => v.is_empty(),
        }
    }
}

#[test]
fn upload_width_changes_only_above_u16_capacity() {
    for n in [0, 65535, 65536, 65537, 150000] {
        let vertices = vec![Vertex { p: [0.;3], n: [0;4], c: [0;4] }; n];
        let indices = if n == 0 { vec![] } else { vec![n as u32-1, 0, 1] };
        let upload = Upload::pack(Geometry { vertices, indices: indices.clone() });
        assert_eq!(upload.is_empty(), n == 0);
        match upload.elements {
            Elements::Short(v) => {
                assert!(n <= 65536);
                assert!(v.into_iter().map(u32::from).eq(indices));
            }
            Elements::Wide(v) => { assert!(n > 65536); assert_eq!(indices, v); }
        }
    }
}
