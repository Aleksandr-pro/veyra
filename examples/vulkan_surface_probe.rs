#[cfg(all(feature = "vulkan-lab", target_os = "linux"))]
fn main() -> Result<(), String> {
    let output = std::env::args()
        .nth(1)
        .unwrap_or("target/vulkan-surface-frames".into());
    if output == "--native-sample" {
        let i = std::env::args()
            .nth(2)
            .and_then(|a| a.parse().ok())
            .unwrap_or(15);
        let bytes = veyra::engine2::vulkan::material::render_offscreen_surface_scene(i)?;
        println!(
            "PASS Vulkan-only surface sample: {} RGBA bytes",
            bytes.len()
        );
        return Ok(());
    }
    let select = std::env::args().nth(2);
    let r = veyra::engine2::vulkan::material::compare_surface_passes(
        std::path::Path::new(&output),
        select.as_deref(),
    )?;
    println!(
        "PASS {} geometry shadow sky water reflection and glass comparison views",
        r.len()
    );
    Ok(())
}
#[cfg(not(all(feature = "vulkan-lab", target_os = "linux")))]
fn main() {
    eprintln!("Use Linux and --features vulkan-lab")
}
