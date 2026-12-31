#[cfg(all(target_os="linux",feature="vulkan-lab"))]
fn main()->Result<(),String>{
    veyra::engine2::vulkan::material::verify_village_runtime()
}
#[cfg(not(all(target_os="linux",feature="vulkan-lab")))]
fn main(){}
