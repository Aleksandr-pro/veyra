#[cfg(all(feature = "vulkan-lab", target_os = "linux"))]
fn main() -> Result<(), String> {
    let output = std::env::args()
        .nth(1)
        .unwrap_or("target/vulkan-material-frames".into());
    if output == "--native-sample" {
        let i = std::env::args()
            .nth(2)
            .and_then(|a| a.parse().ok())
            .unwrap_or(0);
        let b = veyra::engine2::vulkan::material::render_offscreen_material_scene(i)?;
        println!("PASS Vulkan-only material sample: {} RGBA bytes", b.len());
        return Ok(());
    }
    let results =
        veyra::engine2::vulkan::material::compare_material_passes(std::path::Path::new(&output))?;
    println!(
        "PASS {} real geometry/material comparison views; isolated opaque pass, not gameplay FPS",
        results.len()
    );
    Ok(())
}
#[cfg(not(all(feature = "vulkan-lab", target_os = "linux")))]
fn main() {
    eprintln!("Use Linux + --features vulkan-lab for the paired Vulkan/GLES material probe.")
}
