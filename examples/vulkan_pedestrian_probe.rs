#[cfg(all(feature="npc-test",target_os="linux"))]
fn main()->Result<(),String>{
    let path=std::env::args().nth(1).unwrap_or("target/pedestrian-frames".into());
    veyra::engine2::vulkan::material::verify_pedestrian_runtime(std::path::Path::new(&path))
}
#[cfg(not(all(feature="npc-test",target_os="linux")))]
fn main(){}
