#[cfg(all(feature="meridian-transit",target_os="linux"))]
fn main()->Result<(),String>{
    let path=std::env::args().nth(1).unwrap_or("target/transit-frames".into());
    veyra::engine2::vulkan::material::verify_transit_runtime(std::path::Path::new(&path))
}
#[cfg(not(all(feature="meridian-transit",target_os="linux")))]
fn main(){}
