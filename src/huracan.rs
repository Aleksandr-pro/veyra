// The original SDC PERFORMANCE model is distributed under CC BY 4.0.
// See assets/vehicles/huracan/ATTRIBUTION.md and manifest.json.
// Vertex positions are millimetre-quantized; normals and materials are preserved.
use crate::mesh::{Mesh, Vertex};
use miniz_oxide::inflate::decompress_to_vec_zlib_with_limit;

const BODY: &[u8] = include_bytes!("../assets/vehicles/huracan/body.vymx.zlib");
const WHEEL: &[u8] = include_bytes!("../assets/vehicles/huracan/wheel.vymx.zlib");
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
    let mut triangles = Vec::with_capacity(indices);
    for s in data[offset..].chunks_exact(stride) {
        let i = if stride == 4 {
            u32::from_le_bytes(s.try_into().ok()?) as usize
        } else {
            u16::from_le_bytes(s.try_into().ok()?) as usize
        };
        triangles.push(*unique.get(i)?);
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mesh_matches_vehicle_and_is_mobile_bounded() {
        let body = body();
        let wheel = wheel();
        let caliper = caliper();
        assert_eq!(body.0.len(), 51487 * 3);
        assert_eq!(wheel.0.len(), 8598 * 3);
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
