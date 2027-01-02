use std::{env,fs,path::{Path,PathBuf}};
fn walk(dir:&Path,files:&mut Vec<PathBuf>){
    for entry in fs::read_dir(dir).unwrap(){
        let p=entry.unwrap().path();
        if p.is_dir(){walk(&p,files);}else if p.is_file(){files.push(p);}
    }
}
fn fingerprint()->[u8;8]{
    // Deterministic source identity: a stale compiled archive must never be
    // silently linked after changing the world generator or its assets.
    let mut files=vec![PathBuf::from("Cargo.lock")];
    for folder in ["src","assets","shaders"]{
        println!("cargo:rerun-if-changed={folder}");
        walk(Path::new(folder),&mut files);
    }
    println!("cargo:rerun-if-changed=Cargo.lock");
    files.sort();
    let mut hash=0xcbf29ce484222325u64;
    for path in files{
        for b in path.to_string_lossy().as_bytes().iter().copied().chain([0]).chain(fs::read(&path).unwrap()){
            hash=(hash^b as u64).wrapping_mul(0x100000001b3);
        }
    }
    hash.to_le_bytes()
}
// Accepted entry dimensions are fixed by the authored material arrays. A
// missing entry keeps its JPEG; a malformed bank must fail packaging.
fn dedup_cfgs(bytes:Option<&[u8]>){
    let specs=[
        ("pavement",1024,1024,1,6),("variation",768,768,1,6),
        ("ground",640,640,1,6),("panorama",1536,768,1,2),
        ("masonry",768,768,1,6),("biome",768,768,1,6),
        ("earthColor",768,768,19,7),("earthNrm",768,768,19,7),
        ("earthRelief",512,512,14,7),("ruralColor",640,640,19,7),("ruralNrm",640,640,19,7),
        ("winterPanorama",1024,512,1,2),("winterSky",1024,512,1,2),("warehouseRelief",640,640,1,6)];
    for (name,_,_,_,_) in specs {println!("cargo:rustc-check-cfg=cfg(veyra_astc_{})",name.to_ascii_lowercase());}
    let Some(bytes)=bytes else{return;};
    let n=|i:usize|u32::from_le_bytes(bytes[i..i+4].try_into().expect("ASTC entry field"));
    let count=n(16);assert!(count>0&&count<=specs.len() as u32);
    let mut i=20;let mut seen=std::collections::BTreeSet::new();
    for _ in 0..count{
        let len=bytes[i] as usize;i+=1;
        let name=std::str::from_utf8(&bytes[i..i+len]).unwrap();i+=len;
        let (_,w,h,layers,flags)=specs.iter().find(|s|s.0==name).copied().expect("unknown ASTC entry");
        let (w,h,layers,flags):(u32,u32,u32,u32)=(w,h,layers,flags);
        assert!(seen.insert(name),"duplicate ASTC entry");
        assert_eq!((n(i),n(i+4),n(i+8),n(i+12),n(i+16)),(w,h,layers,3,flags));
        let levels=32-w.max(h).leading_zeros();
        let size=(0..levels).map(|m|((w>>m).max(1).div_ceil(4))*((h>>m).max(1).div_ceil(4))*layers*16).sum::<u32>();
        assert_eq!(n(i+20),size);
        i+=24+size as usize;
        println!("cargo:rustc-cfg=veyra_astc_{}",name.to_ascii_lowercase());
    }
    assert_eq!(i,bytes.len());
}
fn main() {
    println!("cargo:rerun-if-env-changed=VEYRA_CITY_CACHE");
    let out=PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let source=fingerprint();
    dedup_cfgs(None);
    println!("cargo:rerun-if-env-changed=VEYRA_ASTC_BANK");
    if env::var_os("CARGO_FEATURE_ASTC_TEXTURES").is_some() {
        let path=PathBuf::from(env::var_os("VEYRA_ASTC_BANK").expect("ASTC test requires baked bank"));
        println!("cargo:rerun-if-changed={}",path.display());
        let bytes=fs::read(path).expect("read ASTC bank");
        assert!(bytes.get(..8)==Some(b"VEYAST01")&&bytes.get(8..16)==Some(&source),
            "ASTC bank is stale; rebake from exact source");
        if env::var_os("CARGO_FEATURE_ASTC_DEDUP").is_some(){dedup_cfgs(Some(&bytes));}
    }
    fs::write(out.join("city-source.bin"),source).unwrap();
    let output=out.join("city-cache.bin");
    if let Some(path)=env::var_os("VEYRA_CITY_CACHE") {
        println!("cargo:rerun-if-changed={}",PathBuf::from(&path).display());
        let bytes=fs::read(path).expect("compiled city asset cache");
        assert!(bytes.get(..8)==Some(b"VEYSEC03")&&bytes.get(8..16)==Some(&source),
                "Compiled sectors are stale; regenerate from this exact checkout");
        fs::write(output,bytes).expect("copy city asset cache");
    } else { fs::write(output, []).unwrap(); }
}
