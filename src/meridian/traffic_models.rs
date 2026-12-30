// Three original author models. The mesh files preserve source UVs and normals,
// reduced offline; only three VBO families are needed for all nine colours.
use super::*;
use miniz_oxide::inflate::decompress_to_vec_zlib_with_limit;
const MODELS:[[&[u8];3];3]=[
 [include_bytes!("../../assets/meridian/traffic/exo90_lod0.vymx.zlib"),include_bytes!("../../assets/meridian/traffic/exo90_lod1.vymx.zlib"),include_bytes!("../../assets/meridian/traffic/exo90_lod2.vymx.zlib")],
 [include_bytes!("../../assets/meridian/traffic/wagon_lod0.vymx.zlib"),include_bytes!("../../assets/meridian/traffic/wagon_lod1.vymx.zlib"),include_bytes!("../../assets/meridian/traffic/wagon_lod2.vymx.zlib")],
 [include_bytes!("../../assets/meridian/traffic/generic_suv_lod0.vymx.zlib"),include_bytes!("../../assets/meridian/traffic/generic_suv_lod1.vymx.zlib"),include_bytes!("../../assets/meridian/traffic/generic_suv_lod2.vymx.zlib")],
];
const WHEELS:[[f32;5];3]=include!("../../assets/meridian/traffic/wheel_data.rs");
pub fn wheel(id:usize)->[f32;5]{WHEELS[id%3]}
pub fn mesh(family:usize,lod:usize)->Mesh{
    let bytes=decompress_to_vec_zlib_with_limit(MODELS[family][lod],3*1024*1024).expect("embedded traffic mesh");
    assert_eq!(&bytes[..4],b"VTMX");
    let count=u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    let index_count=u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
    assert!(count>0&&count<=65535&&index_count%3==0&&index_count<60000);
    let offset=12+count*13;
    assert_eq!(bytes.len(),offset+index_count*2);
    let mut v=Vec::with_capacity(count);
    for a in bytes[12..offset].chunks_exact(13){
        let p=|i|i16::from_le_bytes([a[i],a[i+1]]) as f32*0.001;
        v.push(Vertex{p:[p(0),p(2),p(4)],n:[a[6] as i8,a[7] as i8,a[8] as i8,0],c:[a[9],a[10],a[11],a[12]]});
    }
    Mesh(bytes[offset..].chunks_exact(2).map(|a|v[u16::from_le_bytes([a[0],a[1]]) as usize]).collect())
}
pub unsafe fn atlas()->u32{
    use crate::gl::*;
    let mut handle=0;glGenTextures(1,&mut handle);glBindTexture(TEX_ARRAY,handle);
    glTexParameteri(TEX_ARRAY,0x2802,0x812F);glTexParameteri(TEX_ARRAY,0x2803,0x812F);
    glTexParameteri(TEX_ARRAY,0x2800,0x2601);glTexParameteri(TEX_ARRAY,0x2801,0x2703);
    glTexImage3D(TEX_ARRAY,0,0x8058,1024,1024,2,0,0x1908,0x1401,std::ptr::null());
    let files:[(&[u8],&[u8]);2]=[
      (include_bytes!("../../assets/meridian/traffic/exo90_color.jpg"),include_bytes!("../../assets/meridian/traffic/exo90_paint.jpg")),
      (include_bytes!("../../assets/meridian/traffic/generic_suv_color.jpg"),include_bytes!("../../assets/meridian/traffic/generic_suv_paint.jpg")),
    ];
    for (i,(a,b)) in files.into_iter().enumerate(){
        let c=jpeg_decoder::Decoder::new(a).decode().expect("traffic diffuse");
        let mask=jpeg_decoder::Decoder::new(b).decode().expect("traffic paint mask");
        assert_eq!(c.len(),1024*1024*3);assert_eq!(c.len(),mask.len());
        let rgba=c.chunks_exact(3).zip(mask.chunks_exact(3)).flat_map(|(p,m)|[p[0],p[1],p[2],m[0]]).collect::<Vec<_>>();
        glTexSubImage3D(TEX_ARRAY,0,0,0,i as i32,1024,1024,1,0x1908,0x1401,rgba.as_ptr().cast());
    }
    glGenerateMipmap(TEX_ARRAY);handle
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn original_models_fit_city_collision_envelopes_and_have_three_lods(){
        for i in 0..3{
            let (a,b,c)=(mesh(i,2),mesh(i,1),mesh(i,0));
            eprintln!("Original family {i} triangles {}/{}/{}",a.0.len()/3,b.0.len()/3,c.0.len()/3);
            assert!(a.0.len()<34000 && b.0.len()<a.0.len()&&c.0.len()<b.0.len()&&c.0.len()<3000);
            let w=wheel(i);assert!(w[0]>1.1&&w[2]< -1.1&&w[4]>0.27&&w[4]<0.41);
            for v in &a.0{
                let p=Vec3::from(v.p);assert!(p.is_finite()&&p.x.abs()<1.02&&p.y>=-0.002&&p.y<2.05&&p.z.abs()<2.245);
            }
            assert!(a.0.iter().any(|v|v.c[3]==142));
            assert!(a.0.iter().any(|v|matches!(v.c[3],145|154)));
            assert!(a.0.iter().any(|v|matches!(v.c[3],141|153)));
        }
    }
}
