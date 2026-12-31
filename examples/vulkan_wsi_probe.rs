//! Real headless Vulkan swapchain/presentation verification. Never gameplay
//! FPS or a substitute for physical Android tests.
#[cfg(all(feature = "vulkan-lab", target_os = "linux"))]
fn main() -> Result<(), String> {
    use ash::vk;
    use veyra::engine2::vulkan::{
        wsi::{FrameOutcome, Presenter},
        Context,
    };
    let extent = |width, height| vk::Extent2D { width, height };
    let ctx = Context::headless_present()?;
    println!("WSI device {:?}", ctx.caps);
    let mut p = Presenter::new(&ctx)?;
    let run = |presenter: &mut Presenter<'_>, size, frames| {
        let mut n = 0;
        for _ in 0..frames * 20 {
            match presenter.frame(size)? {
                FrameOutcome::Presented { .. } => n += 1,
                FrameOutcome::Deferred | FrameOutcome::Rebuild => {}
            }
            if n == frames {
                break;
            }
        }
        if n != frames {
            return Err(format!("only {n}/{frames} presents arrived"));
        }
        println!(
            "Presented {n} frames at {:?}, images={}, format={:?}",
            presenter.extent(),
            presenter.image_count(),
            presenter.format()
        );
        Ok(())
    };
    run(&mut p, extent(640, 360), 120)?;
    run(&mut p, extent(720, 1280), 80)?;
    run(&mut p, extent(1280, 720), 80)?;
    assert_eq!(p.frame(extent(0, 0))?, FrameOutcome::Deferred);
    assert!(p.extent().is_none());
    run(&mut p, extent(512, 512), 60)?;
    p.suspend()?;
    let before = p.stats.presented;
    for _ in 0..5 {
        assert_eq!(p.frame(extent(512, 512))?, FrameOutcome::Deferred)
    }
    assert_eq!(p.stats.presented, before);
    assert!(p.extent().is_none());
    p.resume();
    run(&mut p, extent(512, 512), 60)?;
    p.invalidate_surface();
    run(&mut p, extent(512, 512), 40)?;
    assert_eq!(p.stats.presented, 440);
    assert!(p.stats.rebuilds >= 6);
    println!("PASS lifecycle {:?}", p.stats);
    drop(p);
    drop(ctx);
    // Surface and logical device destruction/recreation, including new
    // queue/frame objects, not just swapping dimensions.
    let mut ctx = Context::headless_present()?;
    // Force per-draw fallback even on a driver advertising multi-draw.
    ctx.caps.multi_draw_indirect = false;
    let mut p = Presenter::new(&ctx)?;
    run(&mut p, extent(320, 240), 30)?;
    println!("PASS fresh-surface single-indirect presents {:?}", p.stats);
    drop(p);
    let mut external = Presenter::for_renderer(&ctx)?;
    let mut n = 0;
    let mut generations = std::collections::BTreeSet::new();
    for (stage, size) in [extent(640, 360), extent(360, 640)].into_iter().enumerate() {
        let target = (stage + 1) * 25;
        for _ in 0..500 {
            let status = unsafe {
                external.record_frame(size, |d, t| {
                    // Genuine terminal swapchain render pass without a fixture.
                    generations.insert(t.generation);
                    let c = [vk::ClearValue {
                        color: vk::ClearColorValue {
                            float32: [0.1, 0.3, 0.7, 1.],
                        },
                    }];
                    d.cmd_begin_render_pass(
                        t.command,
                        &vk::RenderPassBeginInfo::default()
                            .render_pass(t.render_pass)
                            .framebuffer(t.framebuffer)
                            .render_area(vk::Rect2D {
                                offset: vk::Offset2D { x: 0, y: 0 },
                                extent: t.extent,
                            })
                            .clear_values(&c),
                        vk::SubpassContents::INLINE,
                    );
                    d.cmd_end_render_pass(t.command);
                    Ok(())
                })
            }?;
            if matches!(status, FrameOutcome::Presented { .. }) {
                n += 1
            }
            if n == target {
                break;
            }
        }
        assert_eq!(n, target);
    }
    assert_eq!(n, 50);
    assert_eq!(generations.len(), 2);
    println!("PASS reusable external recorder {:?}", external.stats);
    // Inject a recorder failure after acquire. No submission or reuse of
    // the acquired semaphore is permitted; this presenter stays poisoned.
    let e = unsafe {
        external.record_frame(extent(360, 640), |_, _| {
            Err("injected recorder failure".into())
        })
    }
    .unwrap_err();
    assert!(e.contains("injected"));
    assert!(unsafe {
        external.record_frame(extent(360, 640), |_, _| {
            panic!("poisoned presenter should not record")
        })
    }
    .is_err());
    drop(external);
    let mut recovered = Presenter::new(&ctx)?;
    run(&mut recovered, extent(360, 640), 10)?;
    println!(
        "PASS poisoned recorder teardown and new presenter {:?}",
        recovered.stats
    );
    Ok(())
}
#[cfg(not(all(feature = "vulkan-lab", target_os = "linux")))]
fn main() {
    eprintln!("Build on Linux with vulkan-lab and VK_EXT_headless_surface.");
}
