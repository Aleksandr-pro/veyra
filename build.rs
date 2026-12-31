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
fn main() {
    println!("cargo:rerun-if-env-changed=VEYRA_CITY_CACHE");
    let out=PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let source=fingerprint();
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
