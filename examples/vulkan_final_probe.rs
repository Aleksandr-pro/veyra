#[cfg(all(feature = "vulkan-lab", target_os = "linux"))]
fn main() -> Result<(), String> {
    let target = std::env::args()
        .nth(1)
        .unwrap_or("target/vulkan-final-frames".into());
    let only = std::env::args().nth(2).and_then(|s| s.parse().ok());
    if target == "--wsi" {
        let stats = veyra::engine2::vulkan::material::verify_composited_present()?;
        println!(
            "PASS native full composition WSI {} presented frames, {} rebuilds",
            stats.presented, stats.rebuilds
        );
    } else if target == "--native-sample" {
        let b = veyra::engine2::vulkan::material::render_offscreen_final_scene(only.unwrap_or(5))?;
        println!("PASS native composited frame {} RGBA bytes", b.len());
    } else {
        let n = veyra::engine2::vulkan::material::compare_final_scenes(
            std::path::Path::new(&target),
            only,
        )?;
        println!("PASS {n} Vulkan final composition scenes");
    }
    Ok(())
}
#[cfg(not(all(feature = "vulkan-lab", target_os = "linux")))]
fn main() {
    eprintln!("Linux + vulkan-lab required");
}
