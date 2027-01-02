#[cfg(all(feature="software-hiz",target_os="linux"))]
fn main()->Result<(),String>{
    veyra::engine2::vulkan::material::verify_hiz_indirect()
}
#[cfg(not(all(feature="software-hiz",target_os="linux")))]
fn main(){}
