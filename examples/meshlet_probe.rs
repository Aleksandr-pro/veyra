#[cfg(all(feature="software-meshlets",target_os="linux"))]
fn main()->Result<(),String>{veyra::engine2::vulkan::material::verify_software_meshlets()}
#[cfg(not(all(feature="software-meshlets",target_os="linux")))]
fn main(){}
