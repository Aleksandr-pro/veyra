#[cfg(all(feature="vulkan-lab",target_os="linux"))]
fn main()->Result<(),String>{
 let args=std::env::args().collect::<Vec<_>>();
 if args.get(1).is_some_and(|s|s=="--startup"){
     let path=args.get(2).map(String::as_str).unwrap_or("target/loading-startup");
     return veyra::engine2::vulkan::material::verify_loading_startup(std::path::Path::new(path));
 }
 let path=args.get(1).map(String::as_str).unwrap_or("target/loading-scenes");
 veyra::engine2::vulkan::material::capture_loading_scenes(std::path::Path::new(path))
}
#[cfg(not(all(feature="vulkan-lab",target_os="linux")))]
fn main(){}
