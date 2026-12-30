// The original SDC PERFORMANCE model is distributed under CC BY 4.0.
// See assets/vehicles/huracan/ATTRIBUTION.md and manifest.json.
// Vertex positions are millimetre-quantized; normals and materials are preserved.
use crate::mesh::{Mesh, Vertex};
use miniz_oxide::inflate::decompress_to_vec_zlib_with_limit;

const BODY: &[u8] = include_bytes!("../assets/vehicles/huracan/body.vymx.zlib");
const WHEEL: &[u8] = include_bytes!("../assets/vehicles/huracan/wheel.vymx.zlib");
const COCKPIT: &[u8] = include_bytes!("../assets/vehicles/huracan/cockpit.vymx.zlib");
const STEERING: &[u8] = include_bytes!("../assets/vehicles/huracan/steering.vymx.zlib");
const CALIPER: &[u8] = include_bytes!("../assets/vehicles/huracan/caliper.vymx.zlib");

fn decode(compressed: &[u8]) -> Option<Mesh> {
    let data = decompress_to_vec_zlib_with_limit(compressed, 4 * 1024 * 1024).ok()?;
    if data.len() < 12 || &data[..4] != b"VYMX" {
        return None;
    }
    let vertices = u32::from_le_bytes(data[4..8].try_into().ok()?) as usize;
    let indices = u32::from_le_bytes(data[8..12].try_into().ok()?) as usize;
    if vertices == 0 || vertices > 200_000 || indices == 0 || indices > 360_000 || indices % 3 != 0 {
        return None;
    }
    let stride = if vertices > u16::MAX as usize { 4 } else { 2 };
    let offset = 12 + vertices * 13;
    if data.len() != offset + indices * stride {
        return None;
    }
    let mut unique = Vec::with_capacity(vertices);
    for s in data[12..offset].chunks_exact(13) {
        let pos = |i: usize| i16::from_le_bytes([s[i], s[i + 1]]) as f32 * 0.001;
        let n = [s[6] as i8, s[7] as i8, s[8] as i8, 0];
        if n[0] == 0 && n[1] == 0 && n[2] == 0 {
            // Decimation may generate a degenerate triangle; a finite fallback
            // avoids a zero-normal shader division without altering its positions.
            unique.push(Vertex { p: [pos(0), pos(2), pos(4)], n: [0, 127, 0, 0], c: [s[9], s[10], s[11], s[12]] });
        } else {
            unique.push(Vertex { p: [pos(0), pos(2), pos(4)], n, c: [s[9], s[10], s[11], s[12]] });
        }
    }
    // The imported quantized mesh contains some exactly coincident
    // faces (not just shared edges) and zero-area triangles. Keep one
    // geometrical face independent of winding. This removes real Z-fighting
    // without remeshing, changing the source silhouettes, or moving parts.
    let mut triangles:Vec<Vertex> = Vec::with_capacity(indices);
    let mut faces=std::collections::HashMap::<[[i32;3];3],usize>::new();
    let priority=|m:u8|if m==7||m==8{3}else if m==5||m==14{2}else{1};
    for s in data[offset..].chunks_exact(3*stride) {
        let mut vertices=[unique[0];3];let mut key=[[0i32;3];3];
        for (j,v) in s.chunks_exact(stride).enumerate(){
            let i=if stride==4{u32::from_le_bytes(v.try_into().ok()?) as usize}else{u16::from_le_bytes(v.try_into().ok()?) as usize};
            vertices[j]=*unique.get(i)?;
            key[j]=vertices[j].p.map(|x|(x*1000.).round()as i32);
        }
        let a=std::array::from_fn::<i64,3,_>(|j|(key[1][j]-key[0][j])as i64);
        let b=std::array::from_fn::<i64,3,_>(|j|(key[2][j]-key[0][j])as i64);
        if a[1]*b[2]==a[2]*b[1]&&a[2]*b[0]==a[0]*b[2]&&a[0]*b[1]==a[1]*b[0]{continue;}
        key.sort_unstable();
        if let Some(&offset)=faces.get(&key){
            // Two coincident trim/lighting faces in the original cabin:
            // retain its intended emissive material instead of fighting it.
            if priority(vertices[0].c[3])>priority(triangles[offset].c[3]){
                triangles[offset..offset+3].copy_from_slice(&vertices);
            }
        }else{
            faces.insert(key,triangles.len());
            triangles.extend(vertices);
        }
    }
    Some(Mesh(triangles))
}

pub fn body() -> Mesh {
    let mut body = decode(BODY).expect("embedded Huracan body");
    // Adapt the front overhang to the existing collision envelope without
    // changing the 2.72m wheelbase, steering, suspension or handling.
    let nose_scale = (2.365 - 1.48) / (2.586 - 1.48);
    for v in &mut body.0 {
        if v.p[2] < -1.48 {
            v.p[2] = -1.48 + (v.p[2] + 1.48) * nose_scale;
            let n = glam::vec3(v.n[0] as f32, v.n[1] as f32, v.n[2] as f32 / nose_scale).normalize_or_zero();
            v.n = [(n.x * 127.).round() as i8, (n.y * 127.).round() as i8, (n.z * 127.).round() as i8, 0];
        }
    }
    body
}

pub fn wheel() -> Mesh {
    decode(WHEEL).expect("embedded Huracan wheel")
}

pub fn caliper() -> Mesh {
    decode(CALIPER).expect("embedded Huracan brake caliper")
}

/// Original source cabin geometry, preserving all driver-visible components
/// (roof, pillars, dash, air vents, door panels and seats). Source exterior
/// glazing is excluded only for the first-person view.
pub fn cockpit() -> Mesh {
    decode(COCKPIT).expect("embedded original Huracan cockpit")
}

/// Original wheel ring/spokes/hub isolated by its measured steering plane;
/// vertices retain chassis coordinates, so rotation is about the source pivot.
pub fn steering_wheel() -> Mesh {
    decode(STEERING).expect("embedded original Huracan steering wheel")
}

pub const STEERING_PIVOT: glam::Vec3 = glam::vec3(-0.358, 0.686, -0.644);
fn steering_axis() -> glam::Vec3 {
    glam::vec3(0.0, 0.34, 0.9404).normalize()
}

/// Smooth display of actual wheel steer through a plausible steering ratio;
/// this only affects cabin animation, not vehicle handling.
pub fn steering_transform(steer: f32) -> glam::Mat4 {
    let angle = -steer.clamp(-0.78, 0.78) * 8.0;
    glam::Mat4::from_translation(STEERING_PIVOT)
        * glam::Mat4::from_axis_angle(steering_axis(), angle)
        * glam::Mat4::from_translation(-STEERING_PIVOT)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn imported_faces_are_unique_and_nonzero_area(){
        for data in [BODY,WHEEL,CALIPER,COCKPIT,STEERING]{
            let mesh=decode(data).unwrap();
            let mut seen=std::collections::HashSet::new();
            for t in mesh.0.chunks_exact(3){
                let mut key=t.iter().map(|v|v.p.map(|p|(p*1000.).round()as i32)).collect::<Vec<_>>();
                key.sort_unstable();
                assert!(seen.insert([key[0],key[1],key[2]]));
                let a=glam::Vec3::from(t[1].p)-glam::Vec3::from(t[0].p);
                let b=glam::Vec3::from(t[2].p)-glam::Vec3::from(t[0].p);
                assert!(a.cross(b).length_squared()>0.);
            }
        }
    }
    #[test]
    fn authentic_cockpit_and_steering_geometry() {
        let cabin = cockpit();
        let steering = steering_wheel();
        assert_eq!(cabin.0.len(), 71836 * 3);
        assert_eq!(steering.0.len(), 808 * 3);
        for v in cabin.0.iter().chain(&steering.0) {
            assert!(v.p.iter().all(|x| x.is_finite()));
            assert!(v.n[..3].iter().any(|n| *n != 0));
            assert_ne!(v.c[3], 5, "no opaque original windshield/side glass in driver pass");
        }
        let roof = cabin.0.iter().map(|v| v.p[1]).fold(0., f32::max);
        assert!((1.148..1.152).contains(&roof));
        let center = steering.0.iter().fold(glam::Vec3::splat(0.), |a,v| a + glam::Vec3::from_array(v.p)) / steering.0.len() as f32;
        assert!((center.x - STEERING_PIVOT.x).abs() < 0.035);
        assert!(steering.0.iter().all(|v| (glam::Vec3::from_array(v.p) - STEERING_PIVOT).length() < 0.225));
        let zero = steering_transform(0.);
        assert!(zero.abs_diff_eq(glam::Mat4::IDENTITY, 1e-5));
        for angle in [-0.78, -0.3, 0.2, 0.78] {
            let transform = steering_transform(angle);
            assert!((transform.transform_point3(STEERING_PIVOT) - STEERING_PIVOT).length() < 1e-5);
            let p = glam::Vec3::from_array(steering.0[0].p);
            assert!(((transform.transform_point3(p) - STEERING_PIVOT).length() - (p - STEERING_PIVOT).length()).abs() < 1e-5);
        }
    }
    #[test]
    fn mesh_matches_vehicle_and_is_mobile_bounded() {
        let body = body();
        let wheel = wheel();
        let caliper = caliper();
        assert_eq!(body.0.len(), 50963 * 3);
        assert_eq!(wheel.0.len(), 8560 * 3);
        assert_eq!(caliper.0.len(), 1000 * 3);
        for v in body.0.iter().chain(&wheel.0).chain(&caliper.0) {
            assert!(v.p.iter().all(|x| x.is_finite()));
            assert!(v.n[..3].iter().any(|n| *n != 0));
            assert!([0, 4, 5, 6, 7, 8, 11, 14].contains(&v.c[3]));
        }
        let front = body.0.iter().map(|v| v.p[2]).fold(f32::INFINITY, f32::min);
        let rear = body.0.iter().map(|v| v.p[2]).fold(f32::NEG_INFINITY, f32::max);
        assert!((-2.367..=-2.363).contains(&front));
        assert!((2.047..=2.051).contains(&rear));
        let wheel_radius = wheel.0.iter().map(|v| v.p[1].abs()).fold(0., f32::max);
        assert!((wheel_radius - crate::physics::RADIUS).abs() < 0.003);
        assert!(body.0.len()/3 + 4*(wheel.0.len()+caliper.0.len())/3 < 100_000);
        assert!(decode(b"bad").is_none());
    }
}
