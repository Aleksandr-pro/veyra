// Decoded one at a time at context creation. No runtime downloads or per-frame uploads.
use crate::gl::*;
struct Map {
    data: &'static [u8],
    w: u16,
    h: u16,
}
const MAPS: [Map; 6] = [
    Map {
        data: include_bytes!("../assets/materials/pavement.jpg"),
        w: 1024,
        h: 1024,
    },
    Map {
        data: include_bytes!("../assets/materials/variation.jpg"),
        w: 768,
        h: 768,
    },
    Map {
        data: include_bytes!("../assets/materials/ground.jpg"),
        w: 640,
        h: 640,
    },
    Map {
        data: include_bytes!("../assets/materials/light.jpg"),
        w: 1536,
        h: 768,
    },
    Map {
        data: include_bytes!("../assets/materials/architecture.jpg"),
        w: 768,
        h: 768,
    },
    Map {
        data: include_bytes!("../assets/materials/biome.jpg"),
        w: 768,
        h: 768,
    },
];
fn rgb(map: &Map) -> Vec<u8> {
    let mut decoder = jpeg_decoder::Decoder::new(map.data);
    let bytes = decoder.decode().expect("bundled JPEG");
    let info = decoder.info().unwrap();
    assert_eq!((info.width, info.height), (map.w, map.h));
    assert_eq!(bytes.len(), map.w as usize * map.h as usize * 3);
    bytes
}
const EARTH:[Map;6]=[
    Map{data:include_bytes!("../assets/terrain/gravel_road_color.jpg"),w:768,h:768},
    Map{data:include_bytes!("../assets/terrain/gravel_road_nrm.jpg"),w:768,h:768},
    Map{data:include_bytes!("../assets/terrain/gravelly_sand_color.jpg"),w:768,h:768},
    Map{data:include_bytes!("../assets/terrain/gravelly_sand_nrm.jpg"),w:768,h:768},
    Map{data:include_bytes!("../assets/terrain/red_dirt_mud_01_color.jpg"),w:768,h:768},
    Map{data:include_bytes!("../assets/terrain/red_dirt_mud_01_nrm.jpg"),w:768,h:768},
];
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
pub(super) unsafe fn upload_earth()->[u32;6]{load_maps(&EARTH,false)}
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
