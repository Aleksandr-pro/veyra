#[cfg(all(feature="astc-textures",target_os="linux"))]
fn main()->Result<(),String>{
    use veyra::engine2::vulkan::{Context,material};
    let args=std::env::args().collect::<Vec<_>>();
    let path=std::path::Path::new(args.get(1).expect("output directory"));
    std::fs::create_dir_all(path).map_err(|e|e.to_string())?;
    let ctx=Context::new()?;
    println!("ASTC_CAPS device={} feature={}",ctx.caps.name,ctx.caps.astc_ldr);
    drop(ctx);
    for (index,name) in [(0,"coast"),(6,"quarry"),(7,"winter"),(8,"meridian")]{
        let start=std::time::Instant::now();
        let pixels=material::render_offscreen_material_scene(index)?;
        assert_eq!(pixels.len(),960*540*4);
        let mut ppm=format!("P6\n960 540\n255\n").into_bytes();
        for px in pixels.chunks_exact(4){ppm.extend_from_slice(&px[..3]);}
        std::fs::write(path.join(format!("{name}.ppm")),ppm).map_err(|e|e.to_string())?;
        println!("ASTC_FRAME {name} {:.3} s",start.elapsed().as_secs_f64());
    }
    Ok(())
}
#[cfg(not(all(feature="astc-textures",target_os="linux")))]
fn main(){}
