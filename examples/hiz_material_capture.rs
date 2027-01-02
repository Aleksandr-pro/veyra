#[cfg(all(feature="software-hiz",target_os="linux"))]
fn main()->Result<(),String>{
    use std::{fs,io::Write};
    let out=std::env::args().nth(1).unwrap_or("hiz-material".into());
    fs::create_dir_all(&out).map_err(|e|e.to_string())?;
    for i in 0..15 {
        let b=veyra::engine2::vulkan::material::render_offscreen_material_scene(i)?;
        let mut f=fs::File::create(format!("{out}/{i}.rgba")).map_err(|e|e.to_string())?;
        f.write_all(&b).map_err(|e|e.to_string())?;
    }Ok(())
}
#[cfg(not(all(feature="software-hiz",target_os="linux")))]
fn main(){}
