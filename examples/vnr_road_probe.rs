// Linux-only real material-render comparison. Android production unaffected.
#[cfg(all(feature="vulkan-lab",target_os="linux"))]
fn main()->Result<(),String>{
    let mut args=std::env::args().skip(1);
    let root=std::path::PathBuf::from(args.next().unwrap_or("target/vnr-road-probe".into()));
    std::fs::create_dir_all(&root).map_err(|e|e.to_string())?;
    let scenes:Vec<usize>=args.map(|v|v.parse::<usize>().expect("scene index")).collect();
    let scenes=if scenes.is_empty(){vec![0,1,8,9,10,12,13,14]}else{scenes};
    for i in scenes{
        let b=veyra::engine2::vulkan::material::render_offscreen_material_scene(i)?;
        assert_eq!(b.len(),960*540*4);
        std::fs::write(root.join(format!("scene-{i}.rgba")),b).map_err(|e|e.to_string())?;
        println!("VNR_REAL_FRAME {i}");
    }
    Ok(())
}
#[cfg(not(all(feature="vulkan-lab",target_os="linux")))]
fn main(){panic!("Linux Vulkan laboratory only")}
