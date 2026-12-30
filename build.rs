use std::{env,path::Path};
fn main(){
    let root=env::var("CARGO_MANIFEST_DIR").unwrap();
    for (dir,cfg) in [("bmw_f90","fleet_bmw"),("mercedes_w223","fleet_mercedes"),("landcruiser_200","fleet_toyota")]{
        println!("cargo:rustc-check-cfg=cfg({cfg})");
        let p=Path::new(&root).join("assets/vehicles").join(dir);
        println!("cargo:rerun-if-changed={}",p.display());
        if ["body.vymx.zlib","front_wheel.vymx.zlib","rear_wheel.vymx.zlib"].iter().all(|n|p.join(n).is_file()){
            println!("cargo:rustc-cfg={cfg}");
        }
    }
}
