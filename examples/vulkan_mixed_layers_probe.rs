#[cfg(all(feature = "vulkan-lab", target_os = "linux"))]
fn main() -> Result<(), String> {
    let dir = std::env::args()
        .nth(1)
        .unwrap_or("target/mixed-layers".into());
    veyra::engine2::vulkan::material::verify_mixed_layers(std::path::Path::new(&dir))
}
#[cfg(not(all(feature = "vulkan-lab", target_os = "linux")))]
fn main() {
    eprintln!("Linux + vulkan-lab required");
}
