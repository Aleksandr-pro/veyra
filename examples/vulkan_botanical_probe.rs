#[cfg(all(feature = "vulkan-lab", target_os = "linux"))]
fn main() -> Result<(), String> {
    let target = std::env::args()
        .nth(1)
        .unwrap_or("target/vulkan-botanical".into());
    if target == "--native-sample" {
        let i = std::env::args()
            .nth(2)
            .and_then(|s| s.parse().ok())
            .unwrap_or(4);
        let b = veyra::engine2::vulkan::material::render_offscreen_botanical_scene(i)?;
        println!("PASS native botanical frame {} bytes", b.len());
    } else {
        let n = veyra::engine2::vulkan::material::compare_botanical_scenes(std::path::Path::new(
            &target,
        ))?;
        println!("PASS {n} actual Vulkan botanical before/after views");
    }
    Ok(())
}
#[cfg(not(all(feature = "vulkan-lab", target_os = "linux")))]
fn main() {
    eprintln!("Linux + vulkan-lab required");
}
