//! Optional offline ASTC bank. Source identity, dimensions and complete mip
//! chains are checked. Deduplicated releases decode the same bank on devices
//! without native ASTC; unqualified maps retain their original JPEGs.
const MAGIC: &[u8;8] = b"VEYAST01";
const SOURCE: &[u8;8] = include_bytes!(concat!(env!("OUT_DIR"),"/city-source.bin"));

#[cfg(feature="astc-baker")]
pub fn export_sources(out:&std::path::Path)->std::io::Result<()> {
    use std::io::Write;
    std::fs::create_dir_all(out)?;
    std::fs::write(out.join("source.bin"), SOURCE)?;
    let mut meta=std::fs::File::create(out.join("manifest.tsv"))?;
    // Preserve masks/alpha-tested foliage, UI, packed vehicle metalness,
    // depth, noise and generated waves exactly. Static RGB maps only.
    for name in ["pavement","variation","ground","panorama","masonry","biome",
        "earthColor","earthNrm","earthRelief","ruralColor","ruralNrm",
        "winterPanorama","winterSky","warehouseRelief"] {
        let src=crate::materials::lab_texture(name).expect("authored material");
        assert_eq!(src.channels,3);
        let flags=(src.array as u32)|((src.repeat_x as u32)<<1)|((src.repeat_y as u32)<<2);
        writeln!(meta,"{name}\t{}\t{}\t{}\t{}\t{flags}",src.width,src.height,src.layers,src.channels)?;
        std::fs::write(out.join(format!("{name}.rgb")),src.bytes)?;
    }
    Ok(())
}
#[cfg(feature="astc-textures")]
static BANK:&[u8] = include_bytes!(env!("VEYRA_ASTC_BANK"));
#[derive(Clone,Copy,Debug)]
pub(super) struct Entry<'a>{
    pub w:u32,pub h:u32,pub layers:u32,pub channels:u32,pub flags:u32,pub payload:&'a[u8],
}
impl Entry<'_>{
    pub fn mips(&self)->u32{32-self.w.max(self.h).leading_zeros()}
    pub fn array(&self)->bool{self.flags&1!=0}
    pub fn repeat_x(&self)->bool{self.flags&2!=0}
    pub fn repeat_y(&self)->bool{self.flags&4!=0}
    pub fn level_size(&self,i:u32)->usize{
        let w=(self.w>>i).max(1);let h=(self.h>>i).max(1);
        w.div_ceil(4) as usize*h.div_ceil(4) as usize*self.layers as usize*16
    }
    pub fn decoded_bytes(&self)->usize{self.w as usize*self.h as usize*self.layers as usize*self.channels as usize}
}
fn u32_at(b:&[u8],i:usize)->Option<u32>{Some(u32::from_le_bytes(b.get(i..i+4)?.try_into().ok()?))}
fn parse<'a>(b:&'a[u8],name:&str,source:&[u8;8])->Option<Entry<'a>>{
    if b.get(..8)?!=MAGIC||b.get(8..16)?!=source{return None;}
    let count=u32_at(b,16)?;
    if count==0||count>32{return None;}
    let mut i=20usize;let mut result=None;
    for _ in 0..count{
        let len=*b.get(i)? as usize;i+=1;
        if len==0||len>32{return None;}
        let key=std::str::from_utf8(b.get(i..i+len)?).ok()?;i+=len;
        let (w,h,layers,channels,flags,size)=(u32_at(b,i)?,u32_at(b,i+4)?,u32_at(b,i+8)?,u32_at(b,i+12)?,u32_at(b,i+16)?,u32_at(b,i+20)?);i+=24;
        if w==0||h==0||w>8192||h>8192||layers==0||layers>64||channels!=3||flags>7||(flags&1==0&&layers!=1){return None;}
        let end=i.checked_add(size as usize)?;
        let entry=Entry{w,h,layers,channels,flags,payload:b.get(i..end)?};
        if (0..entry.mips()).map(|n|entry.level_size(n)).sum::<usize>()!=size as usize{return None;}
        if key==name{if result.is_some(){return None;}result=Some(entry);}
        i=end;
    }
    if i!=b.len(){return None;}result
}
#[cfg(feature="astc-textures")]
pub(super) fn get(name:&str)->Option<Entry<'static>>{parse(BANK,name,SOURCE)}

#[cfg(feature="astc-dedup")]
impl Entry<'_> {
    /// Decode one layer of one baked mip. Preserve independent RGB channels.
    pub fn decode_layer(&self, mip:u32, layer:u32, channels:usize)->Result<Vec<u8>,String>{
        if mip>=self.mips() || layer>=self.layers || !(channels==3||channels==4) {
            return Err("invalid ASTC layer".into());
        }
        let w=(self.w>>mip).max(1);
        let h=(self.h>>mip).max(1);
        let cols=w.div_ceil(4);
        let rows=h.div_ceil(4);
        let layer_bytes=(cols*rows*16) as usize;
        let offset=(0..mip).map(|i|self.level_size(i)).sum::<usize>()+layer as usize*layer_bytes;
        let data=self.payload.get(offset..offset+layer_bytes).ok_or("truncated ASTC layer")?;
        let mut dst=vec![0u8;w as usize*h as usize*channels];
        for (i,block) in data.chunks_exact(16).enumerate(){
            let bx=(i as u32%cols)*4;let by=(i as u32/cols)*4;
            let valid=astc_decode::astc_decode_block(block.try_into().unwrap(),astc_decode::Footprint::ASTC_4X4,|x,y,rgba|{
                let (x,y)=(bx+x,by+y);
                if x<w&&y<h {
                    let at=(y as usize*w as usize+x as usize)*channels;
                    dst[at..at+channels].copy_from_slice(&rgba[..channels]);
                }
            });
            if !valid{return Err(format!("invalid ASTC block {i}"));}
        }
        Ok(dst)
    }
}
#[cfg(feature="astc-dedup")]
pub(crate) fn decode_astc_rgb(name:&str,layer:u32)->Result<Vec<u8>,String>{
    get(name).ok_or_else(||format!("missing ASTC map {name}"))?.decode_layer(0,layer,3)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn validates_npot_mips_layers_and_fingerprint(){
        let mut b=MAGIC.to_vec();b.extend(SOURCE);b.extend(1u32.to_le_bytes());
        b.push(1);b.push(b'x');
        // 7x5 -> 3x2 -> 1x1, each layer is tightly packed in 16B blocks.
        for n in [7u32,5,2,3,7,(4+1+1)*2*16]{b.extend(n.to_le_bytes());}
        b.resize(b.len()+192,0);
        let e=parse(&b,"x",SOURCE).unwrap();
        assert_eq!(e.mips(),3);assert_eq!(e.level_size(0),128);assert_eq!(e.level_size(1),32);assert_eq!(e.level_size(2),32);
        assert!(e.array()&&e.repeat_x()&&e.repeat_y());assert_eq!(e.decoded_bytes(),210);
        assert!(parse(&b,"y",SOURCE).is_none());assert!(parse(&b,"x",b"00000000").is_none());
        assert!(parse(&b[..b.len()-1],"x",SOURCE).is_none());b.push(0);assert!(parse(&b,"x",SOURCE).is_none());
    }
}
