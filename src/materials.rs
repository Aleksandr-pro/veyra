// Decoded one at a time at context creation. No runtime downloads or per-frame uploads.
use crate::gl::*;
struct Map {
    data: &'static [u8],
    w: u16,
    h: u16,
    #[cfg(feature="astc-dedup")]
    baked: Option<(&'static str,u32)>,
}
// build.rs emits these cfgs only for entries actually present in the bank.
// The unused include_bytes branch is not compiled.
macro_rules! source_map {
    ($file:literal, $w:expr, $h:expr, $flag:ident, $name:literal, $layer:expr) => {{
        #[cfg($flag)]
        { Map { data: &[], w:$w,h:$h,baked:Some(($name,$layer)) } }
        #[cfg(not($flag))]
        { Map { data:include_bytes!($file), w:$w,h:$h,
            #[cfg(feature="astc-dedup")] baked:None } }
    }};
}
const MAPS: [Map; 6] = [
    source_map!("../assets/materials/pavement.jpg",1024,1024,veyra_astc_pavement,"pavement",0),
    source_map!("../assets/materials/variation.jpg",768,768,veyra_astc_variation,"variation",0),
    source_map!("../assets/materials/ground.jpg",640,640,veyra_astc_ground,"ground",0),
    source_map!("../assets/materials/light.jpg",1536,768,veyra_astc_panorama,"panorama",0),
    source_map!("../assets/materials/architecture.jpg",768,768,veyra_astc_masonry,"masonry",0),
    source_map!("../assets/materials/biome.jpg",768,768,veyra_astc_biome,"biome",0),
];
fn rgb(map: &Map) -> Vec<u8> {
    #[cfg(feature="astc-dedup")]
    if let Some((name,layer))=map.baked {
        return crate::engine2::vulkan::material::decode_astc_rgb(name,layer)
            .expect("verified ASTC bank layer");
    }
    let mut decoder = jpeg_decoder::Decoder::new(map.data);
    let bytes = decoder.decode().expect("bundled JPEG");
    let info = decoder.info().unwrap();
    assert_eq!((info.width, info.height), (map.w, map.h));
    assert_eq!(bytes.len(), map.w as usize * map.h as usize * 3);
    bytes
}
const EARTH:[Map;38]=[
    source_map!("../assets/terrain/gravel_road_color.jpg",768,768,veyra_astc_earthcolor,"earthColor",0),
    source_map!("../assets/terrain/gravel_road_nrm.jpg",768,768,veyra_astc_earthnrm,"earthNrm",0),
    source_map!("../assets/earth/gravel_color.jpg",768,768,veyra_astc_earthcolor,"earthColor",1),
    source_map!("../assets/earth/gravel_nrm.jpg",768,768,veyra_astc_earthnrm,"earthNrm",1),
    source_map!("../assets/terrain/red_dirt_mud_01_color.jpg",768,768,veyra_astc_earthcolor,"earthColor",2),
    source_map!("../assets/terrain/red_dirt_mud_01_nrm.jpg",768,768,veyra_astc_earthnrm,"earthNrm",2),
    source_map!("../assets/taiga/forrest_ground_01_color.jpg",768,768,veyra_astc_earthcolor,"earthColor",3),
    source_map!("../assets/taiga/forrest_ground_01_nrm.jpg",768,768,veyra_astc_earthnrm,"earthNrm",3),
    source_map!("../assets/taiga/forrest_ground_03_color.jpg",768,768,veyra_astc_earthcolor,"earthColor",4),
    source_map!("../assets/taiga/forrest_ground_03_nrm.jpg",768,768,veyra_astc_earthnrm,"earthNrm",4),
    source_map!("../assets/taiga/rock_face_04_color.jpg",768,768,veyra_astc_earthcolor,"earthColor",5),
    source_map!("../assets/taiga/rock_face_04_nrm.jpg",768,768,veyra_astc_earthnrm,"earthNrm",5),
    source_map!("../assets/earth/rocks_ground_02_color.jpg",768,768,veyra_astc_earthcolor,"earthColor",6),
    source_map!("../assets/earth/rocks_ground_02_nrm.jpg",768,768,veyra_astc_earthnrm,"earthNrm",6),
    source_map!("../assets/earth/grass_path_3_color.jpg",768,768,veyra_astc_earthcolor,"earthColor",7),
    source_map!("../assets/earth/grass_path_3_nrm.jpg",768,768,veyra_astc_earthnrm,"earthNrm",7),

    source_map!("../assets/quarry/stadium_limestone_gravel_floor_color.jpg",768,768,veyra_astc_earthcolor,"earthColor",8),
    source_map!("../assets/quarry/stadium_limestone_gravel_floor_nrm.jpg",768,768,veyra_astc_earthnrm,"earthNrm",8),
    source_map!("../assets/quarry/rocks_ground_01_color.jpg",768,768,veyra_astc_earthcolor,"earthColor",9),
    source_map!("../assets/quarry/rocks_ground_01_nrm.jpg",768,768,veyra_astc_earthnrm,"earthNrm",9),
    source_map!("../assets/quarry/quarry_wall_02_color.jpg",768,768,veyra_astc_earthcolor,"earthColor",10),
    source_map!("../assets/quarry/quarry_wall_02_nrm.jpg",768,768,veyra_astc_earthnrm,"earthNrm",10),
    source_map!("../assets/winter/snow_02_color.jpg",768,768,veyra_astc_earthcolor,"earthColor",11),
    source_map!("../assets/winter/snow_02_nrm.jpg",768,768,veyra_astc_earthnrm,"earthNrm",11),
    source_map!("../assets/winter/snow_floor_color.jpg",768,768,veyra_astc_earthcolor,"earthColor",12),
    source_map!("../assets/winter/snow_floor_nrm.jpg",768,768,veyra_astc_earthnrm,"earthNrm",12),
    source_map!("../assets/winter/snow_01_color.jpg",768,768,veyra_astc_earthcolor,"earthColor",13),
    source_map!("../assets/winter/snow_01_nrm.jpg",768,768,veyra_astc_earthnrm,"earthNrm",13),
    source_map!("../assets/winter/snow_03_color.jpg",768,768,veyra_astc_earthcolor,"earthColor",14),
    source_map!("../assets/winter/snow_03_nrm.jpg",768,768,veyra_astc_earthnrm,"earthNrm",14),
    source_map!("../assets/coast/seaside_rock_color.jpg",768,768,veyra_astc_earthcolor,"earthColor",15),
    source_map!("../assets/coast/seaside_rock_nrm.jpg",768,768,veyra_astc_earthnrm,"earthNrm",15),
    source_map!("../assets/coast/coast_sand_rocks_02_color.jpg",768,768,veyra_astc_earthcolor,"earthColor",16),
    source_map!("../assets/coast/coast_sand_rocks_02_nrm.jpg",768,768,veyra_astc_earthnrm,"earthNrm",16),
    source_map!("../assets/taiga/rock_face_exposed_color.jpg",768,768,veyra_astc_earthcolor,"earthColor",17),
    source_map!("../assets/taiga/rock_face_exposed_nrm.jpg",768,768,veyra_astc_earthnrm,"earthNrm",17),
    source_map!("../assets/quarry/limestone_loose_color.jpg",768,768,veyra_astc_earthcolor,"earthColor",18),
    source_map!("../assets/quarry/limestone_loose_nrm.jpg",768,768,veyra_astc_earthnrm,"earthNrm",18),
];
const RURAL:[Map;38]=[
    source_map!("../assets/rural/weathered_planks_color.jpg",640,640,veyra_astc_ruralcolor,"ruralColor",0),
    source_map!("../assets/rural/weathered_planks_nrm.jpg",640,640,veyra_astc_ruralnrm,"ruralNrm",0),
    source_map!("../assets/rural/distressed_painted_planks_color.jpg",640,640,veyra_astc_ruralcolor,"ruralColor",1),
    source_map!("../assets/rural/distressed_painted_planks_nrm.jpg",640,640,veyra_astc_ruralnrm,"ruralNrm",1),
    source_map!("../assets/rural/corrugated_iron_color.jpg",640,640,veyra_astc_ruralcolor,"ruralColor",2),
    source_map!("../assets/rural/corrugated_iron_nrm.jpg",640,640,veyra_astc_ruralnrm,"ruralNrm",2),
    source_map!("../assets/rural/rusty_metal_color.jpg",640,640,veyra_astc_ruralcolor,"ruralColor",3),
    source_map!("../assets/rural/rusty_metal_nrm.jpg",640,640,veyra_astc_ruralnrm,"ruralNrm",3),
    source_map!("../assets/rural/brick_wall_02_color.jpg",640,640,veyra_astc_ruralcolor,"ruralColor",4),
    source_map!("../assets/rural/brick_wall_02_nrm.jpg",640,640,veyra_astc_ruralnrm,"ruralNrm",4),
    source_map!("../assets/rural/farm_furrows_color.jpg",640,640,veyra_astc_ruralcolor,"ruralColor",5),
    source_map!("../assets/rural/farm_furrows_nrm.jpg",640,640,veyra_astc_ruralnrm,"ruralNrm",5),
    source_map!("../assets/rural/garage_floor_color.jpg",640,640,veyra_astc_ruralcolor,"ruralColor",6),
    source_map!("../assets/rural/garage_floor_nrm.jpg",640,640,veyra_astc_ruralnrm,"ruralNrm",6),
    source_map!("../assets/workshop/cardboard_color.jpg",640,640,veyra_astc_ruralcolor,"ruralColor",7),
    source_map!("../assets/workshop/cardboard_nrm.jpg",640,640,veyra_astc_ruralnrm,"ruralNrm",7),
    source_map!("../assets/workshop/brushed_steel_color.jpg",640,640,veyra_astc_ruralcolor,"ruralColor",8),
    source_map!("../assets/workshop/brushed_steel_nrm.jpg",640,640,veyra_astc_ruralnrm,"ruralNrm",8),
    source_map!("../assets/workshop/plywood_color.jpg",640,640,veyra_astc_ruralcolor,"ruralColor",9),
    source_map!("../assets/workshop/plywood_nrm.jpg",640,640,veyra_astc_ruralnrm,"ruralNrm",9),
    source_map!("../assets/meridian/pavement_color.jpg",640,640,veyra_astc_ruralcolor,"ruralColor",10),
    source_map!("../assets/meridian/pavement_normal_rough.jpg",640,640,veyra_astc_ruralnrm,"ruralNrm",10),
    source_map!("../assets/meridian/park_grass_color.jpg",640,640,veyra_astc_ruralcolor,"ruralColor",11),
    source_map!("../assets/meridian/park_grass_normal_rough.jpg",640,640,veyra_astc_ruralnrm,"ruralNrm",11),
    source_map!("../assets/meridian/tree_bark_color.jpg",640,640,veyra_astc_ruralcolor,"ruralColor",12),
    source_map!("../assets/meridian/tree_bark_normal_rough.jpg",640,640,veyra_astc_ruralnrm,"ruralNrm",12),
    source_map!("../assets/meridian/facade_cast_color.jpg",640,640,veyra_astc_ruralcolor,"ruralColor",13),
    source_map!("../assets/meridian/facade_cast_normal_rough.jpg",640,640,veyra_astc_ruralnrm,"ruralNrm",13),
    source_map!("../assets/meridian/facade_cladding_color.jpg",640,640,veyra_astc_ruralcolor,"ruralColor",14),
    source_map!("../assets/meridian/facade_cladding_normal_rough.jpg",640,640,veyra_astc_ruralnrm,"ruralNrm",14),
    source_map!("../assets/meridian/facade_dark_tile_color.jpg",640,640,veyra_astc_ruralcolor,"ruralColor",15),
    source_map!("../assets/meridian/facade_dark_tile_normal_rough.jpg",640,640,veyra_astc_ruralnrm,"ruralNrm",15),
    source_map!("../assets/meridian/warehouse_siding_color.jpg",640,640,veyra_astc_ruralcolor,"ruralColor",16),
    source_map!("../assets/meridian/warehouse_siding_normal_rough.jpg",640,640,veyra_astc_ruralnrm,"ruralNrm",16),
    source_map!("../assets/meridian/warehouse_shutter_color.jpg",640,640,veyra_astc_ruralcolor,"ruralColor",17),
    source_map!("../assets/meridian/warehouse_shutter_normal_rough.jpg",640,640,veyra_astc_ruralnrm,"ruralNrm",17),
    source_map!("../assets/meridian/warehouse_concrete_color.jpg",640,640,veyra_astc_ruralcolor,"ruralColor",18),
    source_map!("../assets/meridian/warehouse_concrete_normal_rough.jpg",640,640,veyra_astc_ruralnrm,"ruralNrm",18),
];
// Layered color and normal/roughness arrays preserve exact texel sampling
// without an atlas seam or adding texture units beyond GLES3's minimum.
unsafe fn paired_array(maps:&[Map])->[u32;2]{
    let w=maps[0].w as i32;let h=maps[0].h as i32;let count=maps.len()/2;
    assert_eq!(maps.len()%2,0);
    std::array::from_fn(|kind|{
        let t=begin_texture_array(w,h,count as i32);
        for (i,map) in maps.iter().skip(kind).step_by(2).enumerate(){
            assert_eq!((map.w,map.h),(w as u16,h as u16));
            let bytes=rgb(map);texture_array_layer(w,h,i as i32,&bytes);
        }
        finish_texture_array();t
    })
}
unsafe fn load_maps(maps:&[Map;6],panorama:bool)->[u32;6]{
    std::array::from_fn(|i| {
        let map = &maps[i];
        let pixels = rgb(map);
        let t = texture();
        glTexParameteri(TEX, 0x2802, 0x2901);
        if !panorama || i != 3 {
            glTexParameteri(TEX, 0x2803, 0x2901);
        }
        glTexImage2D(
            TEX,
            0,
            0x8051,
            map.w.into(),
            map.h.into(),
            0,
            0x1907,
            0x1401,
            pixels.as_ptr().cast(),
        );
        glGenerateMipmap(TEX);
        glTexParameteri(TEX, 0x2801, 0x2703);
        t
    })
}
pub(super) unsafe fn upload()->[u32;6]{load_maps(&MAPS,true)}
const WINTER_ENV:Map=source_map!("../assets/winter/snowy_forest_panorama.jpg",1024,512,veyra_astc_winterpanorama,"winterPanorama",0);
const WINTER_SKY:Map=source_map!("../assets/winter/snow_clouds.jpg",1024,512,veyra_astc_wintersky,"winterSky",0);
pub(super) unsafe fn upload_winter_env()->u32{upload_panorama(&WINTER_ENV)}
pub(super) unsafe fn upload_winter_sky()->u32{upload_panorama(&WINTER_SKY)}
unsafe fn upload_panorama(map:&Map)->u32{
    let pixels=rgb(map);let t=texture();
    glTexParameteri(TEX,0x2802,0x2901); // Repeat azimuth
    glTexParameteri(TEX,0x2803,0x812F); // Clamp elevation
    glTexImage2D(TEX,0,0x8051,1024,512,0,0x1907,0x1401,pixels.as_ptr().cast());
    glGenerateMipmap(TEX);glTexParameteri(TEX,0x2801,0x2703);t
}
#[test]
fn winter_env_map_decodes(){assert_eq!(rgb(&WINTER_ENV).len(),1024*512*3);assert_eq!(rgb(&WINTER_SKY).len(),1024*512*3);}

const SOIL_RELIEF:[Map;14]=[
    source_map!("../assets/earth/rocks_ground_02_relief.jpg",512,512,veyra_astc_earthrelief,"earthRelief",0),
    source_map!("../assets/earth/grass_path_3_relief.jpg",512,512,veyra_astc_earthrelief,"earthRelief",1),
    source_map!("../assets/earth/gravel_relief.jpg",512,512,veyra_astc_earthrelief,"earthRelief",2),
    source_map!("../assets/quarry/stadium_limestone_gravel_floor_relief.jpg",512,512,veyra_astc_earthrelief,"earthRelief",3),
    source_map!("../assets/quarry/rocks_ground_01_relief.jpg",512,512,veyra_astc_earthrelief,"earthRelief",4),
    source_map!("../assets/quarry/quarry_wall_02_relief.jpg",512,512,veyra_astc_earthrelief,"earthRelief",5),
    source_map!("../assets/winter/snow_01_relief.jpg",512,512,veyra_astc_earthrelief,"earthRelief",6),
    source_map!("../assets/winter/snow_05_tread.jpg",512,512,veyra_astc_earthrelief,"earthRelief",7),
    source_map!("../assets/winter/snow_03_relief.jpg",512,512,veyra_astc_earthrelief,"earthRelief",8),
    source_map!("../assets/coast/seaside_rock_relief.jpg",512,512,veyra_astc_earthrelief,"earthRelief",9),
    source_map!("../assets/coast/coast_sand_rocks_02_relief.jpg",512,512,veyra_astc_earthrelief,"earthRelief",10),
    source_map!("../assets/taiga/rock_face_04_relief.jpg",512,512,veyra_astc_earthrelief,"earthRelief",11),
    source_map!("../assets/taiga/rock_face_exposed_relief.jpg",512,512,veyra_astc_earthrelief,"earthRelief",12),
    source_map!("../assets/quarry/limestone_loose_relief.jpg",512,512,veyra_astc_earthrelief,"earthRelief",13),
];
pub(super) unsafe fn upload_earth()->[u32;3]{
    let [color,normal]=paired_array(&EARTH);
    let relief=begin_texture_array(512,512,SOIL_RELIEF.len()as i32);
    for (i,map) in SOIL_RELIEF.iter().enumerate(){texture_array_layer(512,512,i as i32,&rgb(map));}
    finish_texture_array();
    [color,normal,relief]
}
#[test]
fn scanned_relief_channels_are_not_constant(){
    for m in &SOIL_RELIEF {
        let p=rgb(m);
        for c in 0..2 {let lo=*p[c..].iter().step_by(3).min().unwrap();let hi=*p[c..].iter().step_by(3).max().unwrap();assert!(hi-lo>40);}
    }
}
pub(super) unsafe fn upload_rural()->[u32;2]{paired_array(&RURAL)}
#[test]
fn rural_scan_maps_decode(){for m in &RURAL{assert_eq!(rgb(m).len(),640*640*3);}}
#[test]
fn earth_maps_decode(){for map in &EARTH{let pixels=rgb(map);assert_eq!(pixels.len(),768*768*3);}}
#[test]
fn material_layout_and_normal_bias() {
    for (i, m) in MAPS.iter().enumerate() {
        let p = rgb(m);
        assert_eq!(m.w % 4, 0);
        if i == 0 {
            for channel in [0, 1] {
                let sum: u64 = p[channel..].iter().step_by(3).map(|&v| v as u64).sum();
                assert!((124..=130).contains(&(sum / (p.len() as u64 / 3))));
            }
        }
    }
}

pub(crate) fn warehouse_relief_rgb()->Vec<u8>{
    rgb(&source_map!("../assets/meridian/warehouse_relief.jpg",640,640,veyra_astc_warehouserelief,"warehouseRelief",0))
}
#[test]
fn warehouse_relief_preserves_three_nonconstant_height_scans(){
    let p=warehouse_relief_rgb();
    for c in 0..3{
        let lo=*p[c..].iter().step_by(3).min().unwrap();
        let hi=*p[c..].iter().step_by(3).max().unwrap();
        assert!(hi-lo>40,"warehouse height channel {c} is not useful");
    }
}


// VNR 0.6: four world-locked signed detail layers. Only the added signal is
// cached; the original source material bank and all of its mips are unchanged.
const VNR_SIDE:usize=128;
const VNR_LAYERS:usize=4;
fn vnr_detail_rgb()->Vec<u8>{
    #[cfg(all(feature="vnr-detail",target_os="linux"))]
    if std::env::var_os("VEYRA_VNR_DETAIL_NEUTRAL_TEST").is_some(){return vec![128;VNR_SIDE*VNR_SIDE*VNR_LAYERS*3];}
    #[cfg(feature="vnr-detail")]
    {
        let bytes=miniz_oxide::inflate::decompress_to_vec_zlib(include_bytes!("../assets/meridian/vnr_detail.rgb.zlib")).expect("VNR 0.6 detail atlas");
        assert_eq!(bytes.len(),VNR_SIDE*VNR_SIDE*VNR_LAYERS*3);return bytes
    }
    #[cfg(not(feature="vnr-detail"))]
    {vec![128;VNR_SIDE*VNR_SIDE*VNR_LAYERS*3]}
}
pub(crate) unsafe fn upload_vnr_detail()->u32{
    let pixels=vnr_detail_rgb();
    let t=begin_texture_array(VNR_SIDE as i32,VNR_SIDE as i32,VNR_LAYERS as i32);
    for (i,layer) in pixels.chunks_exact(VNR_SIDE*VNR_SIDE*3).enumerate(){
        texture_array_layer(VNR_SIDE as i32,VNR_SIDE as i32,i as i32,layer);
    }
    finish_texture_array();t
}
#[test] fn vnr_detail_mip_two_is_exact_neutral(){
    let a=vnr_detail_rgb();assert_eq!(a.len(),4*128*128*3);
    for k in 0..4 {for y in (0..128).step_by(4){for x in (0..128).step_by(4){for c in 0..3{
        let mut sum=0u32;for yy in y..y+4{for xx in x..x+4{sum+=a[((k*128+yy)*128+xx)*3+c] as u32;}}
        assert_eq!(sum,16*128,"VNR detail must retain zero mean");
    }}}}
    #[cfg(feature="vnr-detail")] assert!(a.iter().any(|&v|v!=128));
}
#[test] fn vnr_detail_uv_edges_are_neutral(){
    let a=vnr_detail_rgb();
    for k in 0..4{for y in 0..128{for x in 0..128{
        if x==0||x==127||y==0||y==127{for c in 0..3{assert_eq!(a[((k*128+y)*128+x)*3+c],128);}}
    }}}
}

// Shared source decoder for the Vulkan material migration. The regular GLES
// upload functions above retain their exact old code and sampler parameters.
// Each returned image has the same source dimensions and original layer order.
#[cfg(feature="vulkan-lab")]
pub(crate) struct LabTexture {
    pub width:u32,pub height:u32,pub layers:u32,pub channels:u32,
    pub array:bool,pub repeat_x:bool,pub repeat_y:bool,pub bytes:Vec<u8>,
}
#[cfg(feature="vulkan-lab")]
pub(crate) fn lab_texture(name:&str)->Option<LabTexture>{
    fn one(m:&Map,repeat_y:bool)->LabTexture{LabTexture{width:m.w as u32,height:m.h as u32,layers:1,channels:3,array:false,
        repeat_x:true,repeat_y,bytes:rgb(m)}}
    fn array(maps:&[Map],indices:impl Iterator<Item=usize>)->LabTexture{
        let mut bytes=Vec::new();let mut layers=0;
        for i in indices {bytes.extend(rgb(&maps[i]));layers+=1}
        LabTexture{width:maps[0].w as u32,height:maps[0].h as u32,layers,channels:3,array:true,repeat_x:true,repeat_y:true,bytes}
    }
    fn decoded(bytes:&[u8])->Vec<u8>{jpeg_decoder::Decoder::new(bytes).decode().expect("bundled material JPEG")}
    fn masked(color:&[u8],alpha:&[u8])->Vec<u8>{
        let c=decoded(color);let a=decoded(alpha);
        assert_eq!(c.len(),a.len());
        c.chunks_exact(3).zip(a.chunks_exact(3)).flat_map(|(c,a)|[c[0],c[1],c[2],a[0]]).collect()
    }
    Some(match name {
        "pavement"=>one(&MAPS[0],true),"variation"=>one(&MAPS[1],true),
        "ground"|"groundMap"=>one(&MAPS[2],true),"panorama"=>one(&MAPS[3],false),
        "masonry"=>one(&MAPS[4],true),"biome"=>one(&MAPS[5],true),
        "winterPanorama"=>one(&WINTER_ENV,false),
        "winterSky"=>one(&WINTER_SKY,false),
        "earthColor"=>array(&EARTH,(0..EARTH.len()).step_by(2)),
        "earthNrm"=>array(&EARTH,(1..EARTH.len()).step_by(2)),
        "earthRelief"=>array(&SOIL_RELIEF,0..SOIL_RELIEF.len()),
        "ruralColor"|"scans"=>array(&RURAL,(0..RURAL.len()).step_by(2)),
        "ruralNrm"|"normalMap"=>array(&RURAL,(1..RURAL.len()).step_by(2)),
        "foliage"=>LabTexture{width:1024,height:512,layers:1,channels:3,array:false,repeat_x:false,repeat_y:false,bytes:crate::foliage::generate()},
        "grain"|"mirror"=>{
            let mut rng=crate::mesh::Rng(39397);
            LabTexture{width:256,height:256,layers:1,channels:1,array:false,repeat_x:true,repeat_y:true,
                bytes:(0..65536).map(|_|(rng.next_f()*256.)as u8).collect()}
        }
        "streetSigns"=>LabTexture{width:1024,height:512,layers:1,channels:3,array:false,repeat_x:false,repeat_y:false,
            bytes:decoded(include_bytes!("../assets/meridian/street_signs.jpg"))},
        "canopyAtlas"=>LabTexture{width:1024,height:1024,layers:1,channels:4,array:false,repeat_x:false,repeat_y:false,
            bytes:masked(include_bytes!("../assets/meridian/canopy_color.jpg"),include_bytes!("../assets/meridian/canopy_alpha.jpg"))},
        "vnrDetail"=>LabTexture{width:VNR_SIDE as u32,height:VNR_SIDE as u32,layers:VNR_LAYERS as u32,channels:3,array:true,repeat_x:true,repeat_y:true,bytes:vnr_detail_rgb()},
        "warehouseRelief"=>LabTexture{width:640,height:640,layers:1,channels:3,array:false,repeat_x:true,repeat_y:true,
            bytes:warehouse_relief_rgb()},
        "pbrMap"=>{
            let n=decoded(include_bytes!("../assets/garage/x6/normal.jpg"));
            let m=decoded(include_bytes!("../assets/garage/x6/material.jpg"));
            assert_eq!(n.len(),1024*1024*3);assert_eq!(m.len(),n.len());
            LabTexture{width:1024,height:1024,layers:1,channels:4,array:false,repeat_x:false,repeat_y:false,
                bytes:n.chunks_exact(3).zip(m.chunks_exact(3)).flat_map(|(n,m)|[n[0],n[1],m[1],m[2]]).collect()}
        }
        "trafficAtlas"=>{
            let mut bytes=masked(include_bytes!("../assets/meridian/traffic/exo90_color.jpg"),include_bytes!("../assets/meridian/traffic/exo90_paint.jpg"));
            bytes.extend(masked(include_bytes!("../assets/meridian/traffic/generic_suv_color.jpg"),include_bytes!("../assets/meridian/traffic/generic_suv_paint.jpg")));
            LabTexture{width:1024,height:1024,layers:2,channels:4,array:true,repeat_x:false,repeat_y:false,bytes}
        }
        _=>return None
    })
}
