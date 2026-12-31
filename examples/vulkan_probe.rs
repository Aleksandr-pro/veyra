//! Headless Vulkan dispatch verification; not an FPS benchmark of the game.
#[cfg(all(
    feature = "vulkan-lab",
    any(target_os = "linux", target_os = "android", target_os = "windows")
))]
fn main() -> Result<(), String> {
    use glam::{Mat4, Vec3};
    use veyra::engine2::{
        culling::{
            existing_city_candidates, existing_world_candidates, legacy_gl_visible, Candidate,
            ClipDepth, PlaneSet,
        },
        vulkan::{verify_indirect_raster, ComputeCuller, Context},
    };
    let ctx = Context::new()?;
    println!(
        "Vulkan loader baseline {} device {:?}",
        ctx.instance_api(),
        ctx.caps
    );
    let world = std::env::args().any(|a| a == "--world");
    let city = std::env::args().any(|a| a == "--city");
    let mut input = if city {
        existing_city_candidates()
    } else if world {
        existing_world_candidates()
    } else {
        (0..10001)
            .map(|i| {
                let x = (i % 103) as f32 * 2. - 100.;
                let z = -((i / 103) as f32) * 3.;
                let p = Vec3::new(x, 5., z);
                Candidate::new(p - 1., p + 1., 36, i * 36)
            })
            .collect()
    };
    // Boundary and malformed entries, plus nontrivial byte layout.
    input.push(Candidate::new(
        Vec3::new(-0.01, -0.01, -0.101),
        Vec3::new(0.01, 0.01, -0.099),
        3,
        99,
    ));
    input.push(Candidate::new(Vec3::splat(f32::NAN), Vec3::ZERO, 3, 102));
    input.push(Candidate {
        vertex_offset: -12,
        ..Candidate::new(Vec3::ZERO, Vec3::ONE, 18, 108)
    });
    let mut lab = ComputeCuller::new(&ctx, input.len())?;
    let mut total = 0usize;
    let mut timings = vec![];
    let origins = if city {
        [
            Vec3::new(100., 12., -1894.),
            Vec3::new(100., 12., -2304.),
            Vec3::new(-600., 14., -2600.),
            Vec3::new(650., 16., -2050.),
        ]
    } else if world {
        [
            Vec3::new(0., 10., 0.),
            Vec3::new(-350., 12., -160.),
            Vec3::new(1450., 14., 230.),
            Vec3::new(1900., 31., 500.),
        ]
    } else {
        [
            Vec3::new(0., 7., 1.),
            Vec3::new(30., 8., -100.),
            Vec3::new(-20., 9., -130.),
            Vec3::new(80., 30., -45.),
        ]
    };
    for o in origins {
        for yaw in [0f32, 0.73, 1.54, 3.19, 5.9] {
            let vp = Mat4::perspective_rh_gl(62f32.to_radians(), 2., 0.1, 2400.)
                * Mat4::look_at_rh(o, o + Vec3::new(yaw.cos(), -0.04, yaw.sin()), Vec3::Y);
            let planes = PlaneSet::from_matrix(vp, ClipDepth::GlMinusOneToOne);
            let expected = planes.commands(&input);
            let actual = lab.dispatch(&planes, &input)?;
            if let Some(ns) = lab.last_compute_ns() {
                timings.push(ns / 1e6);
            }
            assert_eq!(actual.len(), expected.len());
            let mut retained = 0usize;
            for (i, (a, e)) in actual.iter().zip(expected.iter()).enumerate() {
                assert_eq!(a.instance_count, e.instance_count, "instance count {i}");
                assert_eq!(a.first_index, e.first_index, "index offset {i}");
                assert_eq!(a.vertex_offset, e.vertex_offset, "vertex offset {i}");
                assert_eq!(a.first_instance, e.first_instance, "first instance {i}");
                // Extra visible commands are conservative; missing visible
                // commands or altered source index counts are correctness failures.
                assert!(
                    a.index_count == input[i].index_count || a.index_count == 0,
                    "changed draw {i}"
                );
                assert!(
                    e.index_count == 0 || a.index_count == e.index_count,
                    "false reject {i}"
                );
                assert!(
                    a.index_count != 0
                        || input[i].index_count == 0
                        || !legacy_gl_visible(vp, &input[i]),
                    "legacy-visible draw rejected {i}"
                );
                if a.index_count != 0 {
                    retained += 1
                }
            }
            println!(
                "view {o:?} yaw {yaw:.2}: candidates={} retained={} rejected={}",
                input.len(),
                retained,
                input.len() - retained
            );
            total += actual.len();
        }
    }
    if !timings.is_empty() {
        timings.sort_by(f64::total_cmp);
        println!("diagnostic GPU timestamp: median {:.4} ms, p95 {:.4} ms (software driver, not game FPS)",timings[timings.len()/2],timings[(timings.len()*95/100).min(timings.len()-1)]);
    }
    assert!(lab
        .dispatch(
            &PlaneSet::from_matrix(Mat4::IDENTITY, ClipDepth::VulkanZeroToOne),
            &[]
        )?
        .is_empty());
    // Reuse the same descriptor/pipeline/buffers on a shortened dispatch.
    let p = PlaneSet::from_matrix(Mat4::IDENTITY, ClipDepth::VulkanZeroToOne);
    assert_eq!(lab.dispatch(&p, &input[..1])?, p.commands(&input[..1]));
    println!(
        "PASS {} ordered GPU commands; source ranges unchanged; no false rejection",
        total
    );
    println!(
        "PASS direct vs GPU indirect RGBA bit-identical: {:?}",
        verify_indirect_raster(&ctx)?
    );
    Ok(())
}
#[cfg(not(all(
    feature = "vulkan-lab",
    any(target_os = "linux", target_os = "android", target_os = "windows")
)))]
fn main() {
    eprintln!("Build with --features vulkan-lab on a supported native platform.");
}
