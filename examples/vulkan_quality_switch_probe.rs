#[cfg(all(feature="vulkan-lab",target_os="linux"))]
fn main()->Result<(),String>{
 let path=std::env::args().nth(1).unwrap_or("target/live-quality-switch".into());
 veyra::engine2::vulkan::material::verify_live_quality_switch(std::path::Path::new(&path))
}
#[cfg(not(all(feature="vulkan-lab",target_os="linux")))]
fn main(){}
