#[cfg(all(feature = "vulkan-lab", target_os = "linux"))]
fn main() -> Result<(), String> {
    let target = std::env::args()
        .nth(1)
        .unwrap_or("target/vulkan-effect-frames".into());
    let selected = std::env::args()
        .nth(2)
        .and_then(|i| i.parse::<usize>().ok());
    if target == "--clip" {
        let output = std::env::args()
            .nth(2)
            .unwrap_or("target/effect-clips".into());
        let selected = std::env::args().nth(3).and_then(|i| i.parse().ok());
        veyra::engine2::vulkan::material::capture_effect_clips(
            std::path::Path::new(&output),
            selected,
        )?;
    } else if target == "--native-sample" {
        let p =
            veyra::engine2::vulkan::material::render_offscreen_effect_scene(selected.unwrap_or(3))?;
        println!("PASS native particle frame {} bytes", p.len());
    } else {
        let n = veyra::engine2::vulkan::material::compare_effect_scenes(
            std::path::Path::new(&target),
            selected,
        )?;
        println!("PASS {n} actual Vulkan particle motion scenarios");
    }
    Ok(())
}
#[cfg(not(all(feature = "vulkan-lab", target_os = "linux")))]
fn main() {
    eprintln!("Linux + vulkan-lab required");
}
