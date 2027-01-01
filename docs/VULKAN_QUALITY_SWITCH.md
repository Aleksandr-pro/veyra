# Vulkan live quality switching: Android ANR mitigation

## Root cause established in the source

Before this change `AndroidWindow::ensure_extent` dropped the entire
`LiveRenderer` whenever quality changed internal render dimensions or
shadow size. A Balance-to-Ultra tap therefore waited for the Vulkan device,
destroyed all render resources and re-decoded/re-uploaded source textures,
static maps, actors and city streaming state, rebuilt all graphics pipelines,
then synchronously serialized the pipeline cache. This happened on the render
worker that also dispatches Android AInputQueue and acknowledges NativeActivity
window/queue/redraw events. A prolonged rebuild could starve input and
lifecycle callbacks. This is a demonstrated synchronous path, not an on-device
ANR trace; no physical Galaxy A15 was attached.

## New path

The renderer and WSI presenter remain resident. The worker retains only
the newest requested logical extent and current quality. After the existing
bounded 16ms renderer fence wait (Deferred on TIMEOUT), it applies one
transactional attachment update. Compatible Vulkan render passes retain the
compiled pipelines, with viewport and scissor set dynamically to each pass's
actual target. Only changed scene color/depth, AO, static/merged shadow,
framebuffers and bindings are allocated; final output only changes with
logical screen size. Static source textures, meshes, actor buffers, world
and city arena stay resident. Old framebuffer views are destroyed after
all submission fences and after replacement allocations succeed.
No device_wait_idle, shader pipeline creation, source texture upload or
pipeline cache flush is performed on quality changes. Actual surface
replacement still follows the original Android lifetime contracts.

This does not change quality ceilings, image formats, reflection sizes,
shadow filtering, lighting, textures, model geometry or transit logic.
Ultra remains the full previous screen cap and 1536 shadow map.
At 2340x1080 with scale=1, the same original presets are:
Low 1170x540 / 512; Balance 1755x810 / 1024; Ultra 2340x1080 / 1536.

## Verification

`cargo run --locked --release --features meridian-transit --example vulkan_quality_switch_probe -- target/live-quality-switch`

Exercise the real pause-menu Graphics touch coordinates on the native
Vulkan renderer at 2340x1080, repeatedly switch all presets, coalesce rapid
taps, suspend/resume/recreate WSI, change the logical display extent, and
continue in Ultra. Assert unchanged static source image/pipeline/mesh handles,
city arena identity across quality changes, zero city upload delta, unchanged
WSI rebuild counter across quality-only changes, exact target sizes, bounded
attachment allocation for each quality and pixel comparison when returning to
Balance. Capture the GPU image actually presented by WSI.

Observed final isolated software Vulkan run: 35 native presentations (including
15 actual driving frames after Ultra), 16 attachment changes, maximum quality
attachment resize 2.47ms, maximum full switch step 241.65ms, return to Balance
0 changed pixels. The initial isolated run was 20 presentations, 1.79ms max
resize and 290.80ms max step. Attachment bytes were 18,304,768
(Low), 32,062,464 (Balance), 53,042,688 (Ultra) without accumulation.
These are cloud software-Vulkan results, NOT a physical phone FPS or ANR
guarantee. Device confirmation is still needed.

A separate intentionally concurrent development run (another software Vulkan
probe and Rust compilation running simultaneously) reported one 11,864.10 ms
Low-to-Balance resize outlier; its other switches were 0.40–11.68 ms. It is
not an acceptable latency result. The exact isolated rerun removed the outlier.
The timeline suggests shared host contention, but there is no OS/driver trace
to establish the precise reason. Individual driver memory allocations or
actual window teardown can still block under resource pressure.

NDK input dispatch acknowledges the current event with AInputQueue_finishEvent
before rendering; the worker drains lifecycle commands ahead of input, with
a bounded input batch. The existing 16 ms renderer/WSI fence timeouts are
unchanged. Window/input-queue destruction acknowledgements retain their
original safe ownership contract; do not return from those callbacks before
teardown. Control preferences contain only steering settings and do not save
quality changes. No redesign of input ownership is required by this narrowly
scoped correction.
