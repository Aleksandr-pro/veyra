//! Lossless immutable assets compiled offline, independently compressed per
//! sector/tier. A failed/missing archive falls back to the original generator.
use super::{SectorUpload,Range,SECTORS};
use crate::{mesh::Vertex,indexed::{Upload,Elements},visibility::Bounds};
use glam::Vec3;
const MAGIC:&[u8;8]=b"VEYSEC03";
const COUNT:usize=SECTORS*3;
const HEADER:usize=16+4+COUNT*12;
const LIMIT:usize=16*1024*1024;
static ARCHIVE:&[u8]=include_bytes!(concat!(env!("OUT_DIR"),"/city-cache.bin"));
static SOURCE:&[u8;8]=include_bytes!(concat!(env!("OUT_DIR"),"/city-source.bin"));

struct Read<'a>(&'a [u8]);
impl<'a> Read<'a>{
    fn take(&mut self,n:usize)->Option<&'a[u8]>{let v=self.0.get(..n)?;self.0=&self.0[n..];Some(v)}
    fn u32(&mut self)->Option<u32>{Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))}
    fn n(&mut self)->Option<usize>{Some(self.u32()? as usize)}
    fn f(&mut self)->Option<f32>{Some(f32::from_bits(self.u32()?))}
    fn v(&mut self)->Option<Vec3>{Some(Vec3::new(self.f()?,self.f()?,self.f()?))}
    fn bounds(&mut self)->Option<Bounds>{Some(Bounds{lo:self.v()?,hi:self.v()?})}
    fn upload(&mut self)->Option<Upload>{
        let n=self.n()?;let m=self.n()?;let width=self.n()?;
        if n>LIMIT/20||m>LIMIT/2||![2,4].contains(&width)||m%3!=0||n.checked_mul(20)?>self.0.len(){return None;}
        // Three exact XOR delta streams, byte-shuffled so DEFLATE sees
        // long runs in the exponent/high mantissa bytes.
        let coords=[self.take(n*4)?,self.take(n*4)?,self.take(n*4)?];
        let normals=self.take(n*4)?;let colors=self.take(n*4)?;
        let mut previous=[0u32;3];let mut vertices=Vec::with_capacity(n);
        for i in 0..n{
            let p=std::array::from_fn(|axis|{
                let x=u32::from_le_bytes(std::array::from_fn(|b|coords[axis][b*n+i]));
                previous[axis]^=x;f32::from_bits(previous[axis])
            });
            let normal:[u8;4]=normals[i*4..i*4+4].try_into().ok()?;
            let c=colors[i*4..i*4+4].try_into().ok()?;
            vertices.push(Vertex{p,n:normal.map(|x|x as i8),c});
        }
        // Zig-zag variable-length signed index deltas preserve original
        // provoking vertices and avoid wasting bytes on repeated local IDs.
        let mut previous=0i64;
        let mut index=||->Option<u32>{
            let mut value=0u64;let mut ended=false;
            for shift in (0..35).step_by(7){let b=*self.take(1)?.first()?;value|=((b&127) as u64)<<shift;if b&128==0{ended=true;break;}}
            if !ended{return None;}
            let delta=((value>>1) as i64)^(-((value&1) as i64));
            previous=previous.checked_add(delta)?;
            if previous<0||previous>=n as i64{return None;}
            Some(previous as u32)
        };
        let elements=if width==2{let mut v=Vec::with_capacity(m);for _ in 0..m{v.push(u16::try_from(index()?).ok()?);}Elements::Short(v)}
        else{let mut v=Vec::with_capacity(m);for _ in 0..m{v.push(index()?);}Elements::Wide(v)};
        Some(Upload{vertices,elements})
    }
    fn ranges(&mut self,upload:&Upload)->Option<Vec<Range>>{
        let n=self.n()?;
        if n>self.0.len()/32{return None;}
        let total=match &upload.elements{Elements::Short(v)=>v.len(),Elements::Wide(v)=>v.len()};
        let mut out=Vec::with_capacity(n);let mut end=0usize;
        for _ in 0..n{
            let first=self.n()?;let count=self.n()?;let bounds=self.bounds()?;
            if first!=end||count==0||count%3!=0{return None;}
            end=end.checked_add(count)?;if end>total{return None;}
            out.push(Range{first,count,bounds});
        }
        if end!=total{return None;}
        Some(out)
    }
}
fn decode(raw:&[u8])->Option<SectorUpload>{
    let mut r=Read(raw);let bounds=r.bounds()?;let cutout=match r.n()?{0=>false,1=>true,_=>return None};
    let opaque=r.upload()?;let glass=r.upload()?;
    let ranges=r.ranges(&opaque)?;let glass_ranges=r.ranges(&glass)?;
    let n=r.n()?;if n>r.0.len()/48{return None;}
    let mut walls=Vec::with_capacity(n);
    for _ in 0..n{walls.push([r.v()?,r.v()?,r.v()?,r.v()?]);}
    if !r.0.is_empty(){return None;}
    Some(SectorUpload{opaque,glass,ranges,glass_ranges,bounds,walls,cutout})
}
fn load_from(archive:&[u8],id:usize,lod:u8)->Option<SectorUpload>{
    if id>=SECTORS||lod>2||archive.get(..8)?!=MAGIC||archive.get(8..16)?!=SOURCE{return None;}
    let mut header=Read(archive.get(16..HEADER)?);
    if header.n()?!=COUNT{return None;}
    let k=id*3+lod as usize;
    let mut entry=Read(header.0.get(k*12..k*12+12)?);
    let offset=entry.n()?;let len=entry.n()?;let raw_len=entry.n()?;
    if offset<HEADER||raw_len>LIMIT||raw_len==0{return None;}
    let data=archive.get(offset..offset.checked_add(len)?)?;
    let raw=miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(data,raw_len).ok()?;
    if raw.len()!=raw_len{return None;}
    decode(&raw)
}
pub(super) fn load(id:usize,lod:u8)->Option<SectorUpload>{load_from(ARCHIVE,id,lod)}

#[cfg(any(test,feature="asset-baker"))]
mod writer{
    use super::*;
    fn n(out:&mut Vec<u8>,n:usize){out.extend(u32::try_from(n).unwrap().to_le_bytes());}
    fn v(out:&mut Vec<u8>,p:Vec3){for x in p.to_array(){n(out,x.to_bits() as usize);}}
    fn b(out:&mut Vec<u8>,b:Bounds){v(out,b.lo);v(out,b.hi);}
    fn upload(out:&mut Vec<u8>,p:&Upload){
        n(out,p.vertices.len());
        match &p.elements {Elements::Short(a)=>{n(out,a.len());n(out,2);},Elements::Wide(a)=>{n(out,a.len());n(out,4);}}
        let count=p.vertices.len();
        for axis in 0..3{
            let start=out.len();out.resize(start+4*count,0);let mut prev=0u32;
            for (i,a) in p.vertices.iter().enumerate(){
                let bits=a.p[axis].to_bits();let delta=(bits^prev).to_le_bytes();prev=bits;
                for byte in 0..4{out[start+byte*count+i]=delta[byte];}
            }
        }
        for a in &p.vertices{out.extend(a.n.map(|x|x as u8));}
        for a in &p.vertices{out.extend(a.c);}
        let mut previous=0i64;
        let mut emit=|i:u32|{
            let delta=i as i64-previous;previous=i as i64;
            let mut value=((delta<<1)^(delta>>63)) as u64;
            while value>=128{out.push((value as u8)|128);value>>=7;}out.push(value as u8);
        };
        match &p.elements {Elements::Short(a)=>for &i in a{emit(i as u32);},Elements::Wide(a)=>for &i in a{emit(i);}}
    }
    fn ranges(out:&mut Vec<u8>,rs:&[Range]){
        n(out,rs.len());for r in rs{n(out,r.first);n(out,r.count);b(out,r.bounds);}
    }
    pub(super) fn encode(p:&SectorUpload)->Vec<u8>{
        let mut out=Vec::with_capacity(p.bytes());b(&mut out,p.bounds);n(&mut out,p.cutout as usize);
        upload(&mut out,&p.opaque);upload(&mut out,&p.glass);
        ranges(&mut out,&p.ranges);ranges(&mut out,&p.glass_ranges);
        n(&mut out,p.walls.len());for w in &p.walls{for &x in w{v(&mut out,x);}}out
    }
    #[cfg(feature="asset-baker")]
    pub(super) fn bake(path:&std::path::Path)->std::io::Result<()>{
        let mut out=vec![0u8;HEADER];out[..8].copy_from_slice(MAGIC);out[8..16].copy_from_slice(SOURCE);out[16..20].copy_from_slice(&(COUNT as u32).to_le_bytes());
        let mut raw_bytes=0;
        for id in 0..SECTORS{for lod in 0..3u8{
            let mesh=SectorUpload::build_live(id,lod);
            let raw=encode(&mesh);assert!(raw.len()<=LIMIT);raw_bytes+=raw.len();
            let compressed=miniz_oxide::deflate::compress_to_vec_zlib(&raw,6);
            let start=20+(id*3+lod as usize)*12;
            let mut header=Vec::new();n(&mut header,out.len());n(&mut header,compressed.len());n(&mut header,raw.len());
            out[start..start+12].copy_from_slice(&header);out.extend(compressed);
        }}
        eprintln!("City compiler: {COUNT} exact meshes, {raw_bytes} bytes raw -> {} bytes indexed archive",out.len());
        std::fs::write(path,out)
    }
}
#[cfg(feature="asset-baker")]
pub(in crate::meridian) fn bake(path:&std::path::Path)->std::io::Result<()>{writer::bake(path)}

#[cfg(test)]
mod tests {
    use super::*;
    use writer::encode;
    #[test]
    fn codec_round_trip_and_corruption_are_safe(){
        for id in [0,22,52,98,147,196,208] { for lod in 0..3{
            let raw=encode(&SectorUpload::build_live(id,lod));
            let restored=decode(&raw).unwrap();
            assert_eq!(encode(&restored),raw);
            assert!(decode(&raw[..raw.len()-1]).is_none());
            if !ARCHIVE.is_empty() {
                assert_eq!(encode(&load(id,lod).expect("archive entry")),raw);
            }
        }}
        assert!(load_from(b"VEYSEC03",0,0).is_none());
        assert!(load_from(ARCHIVE,SECTORS,0).is_none());
    }
    #[test]
    fn every_baked_entry_matches_original_when_archive_is_enabled(){
        if ARCHIVE.is_empty(){return;}
        let mut generated=std::time::Duration::ZERO;let mut decoded=std::time::Duration::ZERO;
        for id in 0..SECTORS { for lod in 0..3{
            let t=std::time::Instant::now();let live=SectorUpload::build_live(id,lod);generated+=t.elapsed();
            let t=std::time::Instant::now();let baked=load(id,lod).unwrap();decoded+=t.elapsed();
            assert_eq!(encode(&live),encode(&baked),"sector {id}, LOD {lod}");
        }}
        eprintln!("Asset preparation 627 entries: live {generated:?}, decoded {decoded:?}");
    }
}
