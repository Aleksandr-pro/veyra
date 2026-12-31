#[cfg(all(feature = "vulkan-lab", target_os = "linux"))]
fn main() -> Result<(), String> {
    let dir = std::env::args()
        .nth(1)
        .unwrap_or("target/split-quality".into());
    veyra::engine2::vulkan::material::verify_split_quality(std::path::Path::new(&dir))
}
#[cfg(not(all(feature = "vulkan-lab", target_os = "linux")))]
fn main() {
    eprintln!("Linux + vulkan-lab required");
}
