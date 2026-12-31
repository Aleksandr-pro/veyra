#[cfg(all(feature = "vulkan-lab", target_os = "linux"))]
fn main() -> Result<(), String> {
    let output = std::env::args()
        .nth(1)
        .unwrap_or("target/vulkan-vehicle-frames".into());
    if output == "--native-sample" {
        let i = std::env::args()
            .nth(2)
            .and_then(|s| s.parse().ok())
            .unwrap_or(8);
        let b = veyra::engine2::vulkan::material::render_offscreen_vehicle_scene(i)?;
        println!("PASS Vulkan-only vehicle sample {} RGBA bytes", b.len());
        return Ok(());
    }
    let filter = std::env::args().nth(2);
    let r = veyra::engine2::vulkan::material::compare_vehicle_passes(
        std::path::Path::new(&output),
        filter.as_deref(),
    )?;
    println!(
        "PASS {} actual vehicle, traffic and dynamic-shadow comparison views",
        r.len()
    );
    Ok(())
}
#[cfg(not(all(feature = "vulkan-lab", target_os = "linux")))]
fn main() {
    eprintln!("Use Linux + vulkan-lab")
}
