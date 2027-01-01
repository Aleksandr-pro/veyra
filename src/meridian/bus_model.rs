//! Original third-party author bus. See source asset manifest and
//! ATTRIBUTION.md for license and conversion details. No generated body.
use super::*;
use super::transit::{COLORS,NUMBERS};
use miniz_oxide::inflate::decompress_to_vec_zlib_with_limit;
const SOLID:[&[u8];3]=[
 include_bytes!("../../assets/meridian/transit/kurtis_lod0_solid.vymx.zlib"),
 include_bytes!("../../assets/meridian/transit/kurtis_lod1_solid.vymx.zlib"),
 include_bytes!("../../assets/meridian/transit/kurtis_lod2_solid.vymx.zlib")];
const GLASS:[&[u8];3]=[
 include_bytes!("../../assets/meridian/transit/kurtis_lod0_glass.vymx.zlib"),
 include_bytes!("../../assets/meridian/transit/kurtis_lod1_glass.vymx.zlib"),
 include_bytes!("../../assets/meridian/transit/kurtis_lod2_glass.vymx.zlib")];
fn panel(m:&mut Mesh,p:Vec3,a:Vec3,b:Vec3,c:u32){m.quad(p-a-b,p+a-b,p+a+b,p-a+b,c);}
fn glyph(ch:char)->[u8;7]{match ch{
    '0'=>[14,17,19,21,25,17,14],'1'=>[4,12,4,4,4,4,14],
    '2'=>[14,17,1,2,4,8,31],'4'=>[2,6,10,18,31,2,2],
    '7'=>[31,1,2,4,8,8,8],'P'=>[30,17,17,30,16,16,16],
    'O'=>[14,17,17,17,17,17,14],'R'=>[30,17,17,30,20,18,17],
    'M'=>[17,27,21,21,17,17,17],'T'=>[31,4,4,4,4,4,4],'C'=>[14,17,16,16,16,17,14],
    'E'=>[31,16,16,30,16,16,31],'N'=>[17,25,25,21,19,19,17],
    'A'=>[14,17,17,31,17,17,17],'S'=>[14,17,16,14,1,17,14],
    _=>[0;7]}}
pub(super) fn ink(m:&mut Mesh,p:Vec3,u:Vec3,v:Vec3,text:&str,cell:f32,col:u32){
    let n=text.chars().count();
    for (k,ch) in text.chars().enumerate(){
        let rows=glyph(ch);
        for (y,row) in rows.into_iter().enumerate(){
            // Merge adjacent LED cells into continuous strokes, not 35
            // individual cards; readable at low resolutions.
            let mut x=0;
            while x<5{
                if (row&(1<<(4-x)))==0{x+=1;continue;}
                let lo=x;while x<5&&(row&(1<<(4-x)))!=0{x+=1;}
                let at=p+u*((k as f32*6.+(lo+x-1)as f32*0.5-(n as f32*6.-1.)*0.5)*cell)+v*((3.-y as f32)*cell);
                let a=u*((x-lo)as f32*cell*0.48);let b=v*cell*0.47;
                // Text direction describes reading order, not face winding.
                // Both sides preserve glyph visibility after the mirrored
                // local-to-world vehicle transform.
                panel(m,at,a,b,col);panel(m,at,-a,b,col);
            }
        }
    }
}

pub(crate) fn color(route:usize)->u32{COLORS[route]}
pub(crate) fn mesh(route:usize,lod:usize)->Mesh{
 assert!(route<NUMBERS.len()&&lod<3);decode(SOLID[lod])
}
pub(crate) fn glazing(lod:usize)->Mesh{
 assert!(lod<3);decode(GLASS[lod])
}
fn decode(source:&[u8])->Mesh{
 let bytes=decompress_to_vec_zlib_with_limit(source,8*1024*1024).expect("embedded original KurtisMedia transit mesh");
 assert_eq!(&bytes[..4],b"VBUS");
 let count=u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
 let index_count=u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
 assert!(count>0&&count<190000&&index_count%3==0&&index_count<450000);
 let offset=12+count*14;
 assert_eq!(bytes.len(),offset+index_count*4);
 let mut v=Vec::with_capacity(count);
 for a in bytes[12..offset].chunks_exact(14){
  let p=|i|i16::from_le_bytes([a[i],a[i+1]]) as f32*0.001;
  v.push(Vertex{p:[p(0),p(2),p(4)],n:[a[6] as i8,a[7] as i8,a[8] as i8,a[9] as i8],c:[a[10],a[11],a[12],a[13]]});
 }
 Mesh(bytes[offset..].chunks_exact(4).map(|a|v[u32::from_le_bytes(a.try_into().unwrap()) as usize]).collect())
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]
 fn author_bus_has_dense_original_geometry_and_moving_doors(){
  let lods=[mesh(0,0),mesh(0,1),mesh(0,2)];
  let tris=lods.each_ref().map(|m|m.0.len()/3);
  println!("KurtisMedia source LOD triangles {:?}",tris);
  assert!(tris[0]<tris[1]&&tris[1]<tris[2]&&tris[2]>35000&&tris[2]<90000&&tris[0]<12000);
  for (lod,m) in lods.iter().enumerate(){
   let mut min=Vec3::splat(999.);let mut max=Vec3::splat(-999.);
   for v in &m.0{
    let p=Vec3::from(v.p);min=min.min(p);max=max.max(p);
    assert!(p.is_finite()&&p.x.abs()<1.62&&p.y>=-0.002&&p.y<3.08&&p.z.abs()<6.12);
   }
   assert!(min.y<0.06&&max.y>2.8&&min.z< -5.70&&max.z>5.70);
   for mat in [225,228,230,231,235,236]{assert!(m.0.iter().any(|v|v.c[3]==mat),"missing material {mat} at LOD {lod}");}
   let glass=glazing(lod);
   assert!(glass.0.len()>1200&&glass.0.iter().all(|v|v.c[3]==219));
   // All actual window and opaque leaves move together around source hinges.
   for d in 1..=4 {
    assert!(glass.0.iter().any(|v|v.n[3]==d)&&m.0.iter().any(|v|v.n[3]==d));
   }
  }
  let w=super::super::transit::WHEEL;
  assert!(w[0]>3.&&w[2]< -2.&&w[4]>0.43&&w[4]<0.50);
 }
}
