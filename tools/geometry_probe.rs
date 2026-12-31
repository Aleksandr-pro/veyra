// Loaded into meridian::stream_mesh by the A/B job in both source trees.
// Profile optimized Rust on identical generated data without GLES or vsync.
#[test]
fn geometry_probe() {
    use std::{hash::{Hash, Hasher}, time::Instant};
    let mut digest = std::collections::hash_map::DefaultHasher::new();
    let mut absorb = |g: &crate::indexed::Geometry| {
        for v in &g.vertices {
            v.p.map(f32::to_bits).hash(&mut digest);
            v.n.hash(&mut digest);
            v.c.hash(&mut digest);
        }
        g.indices.hash(&mut digest);
    };
    let map = crate::scenery::build(&mut crate::road::World::new());
    let start = Instant::now();
    let world = crate::indexed::prepare(map, true);
    let world_ms = start.elapsed().as_secs_f64() * 1000.;
    absorb(&world.geometry);
    drop(world);
    let mut samples = Vec::new();
    for run in 0..3 {
        for id in [0, 22, 52, 57, 98, 105, 147, 196, 208] {
            for lod in 0..=2 {
                let start = Instant::now();
                let p = prepare(id, lod);
                samples.push(start.elapsed().as_micros());
                if run == 0 {
                    absorb(&p.opaque);
                    absorb(&p.glass);
                }
            }
        }
    }
    samples.sort_unstable();
    println!("INDEX world_ms={world_ms:.2} city_us={} p50_us={} p95_us={}",
             samples.iter().sum::<u128>(), samples[40], samples[76]);
    println!("GEOMETRY {:016x}", digest.finish());
}
