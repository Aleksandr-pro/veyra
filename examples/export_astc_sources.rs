#[cfg(feature="astc-baker")]
fn main(){
    let out=std::env::args_os().nth(1).expect("export directory");
    veyra::engine2::vulkan::material::export_sources(std::path::Path::new(&out)).unwrap();
}
#[cfg(not(feature="astc-baker"))]
fn main(){eprintln!("Use --features astc-baker");}
