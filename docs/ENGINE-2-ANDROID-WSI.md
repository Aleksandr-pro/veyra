# VEYRA Engine 2.0 — native Vulkan WSI milestone (not a release)

Parent: `b52201182aca7f60bc9d52e57dfd9a388352379d`, Vulkan render graph and GPU visibility laboratory. The whole game's stable fallback remains 0.9.7 GLES. No package, APK, tag, release, updater change or new gameplay visual was shipped.

## Scope and implemented architecture

* Vulkan 1.0 runtime loading, WSI surface creation for a live Android ANativeWindow, device selection constrained to one graphics + compute + present queue, swapchain extension, SDR 8-bit attachment and FIFO mode. No mandatory Vulkan loader link dependency; unsupported systems can still run GLES.
* A real swapchain with negotiated current/variable extent, native surface transform, alpha mode, and available image-count bounds. Zero dimensions defer without rendering. Rebuild on changed size, explicit same-size surface invalidation, OUT_OF_DATE or SUBOPTIMAL. Retire old resources only after the queue's work is complete. Android focus/pause/destruction handling for the future game presenter uses the same resource-owning interface.
* Two reusable in-flight frame slots: separate pools, command buffers, acquisition semaphores, fences, and GPU culling buffers. Render-finished (present-wait) semaphores are per **swapchain image**, not frame slot; they are reused only on reacquisition of that image. Normal frames have no device-wide wait or host readback. Fences reset only after successful acquire + complete command recording. Acquire/fence timeouts return deferred rather than busy waiting in the renderer.
* Fatal device/surface/recording/submission errors poison the presenter. An acquired-but-unsubmitted semaphore is consumed by a one-time empty wait submission before GPU object teardown. An injected recorder failure was tested, then a fresh presenter successfully reused the surface. Real device loss is handled by the fatal error route; hardware loss was not induced.
* Existing GPU-visibility compute writes ordered indirect commands. The WSI calibration reads them directly through DRAW_INDIRECT in the same submission. Devices without multi-draw use individual indirect commands. A reusable external recorder API supplies frame-local target, render pass, framebuffer, extent, slot, swapchain image index and generation; future gameplay code can record offscreen and terminal passes without the calibration fixture or its pipeline.
* A separate explicit `android-vulkan-presenter-lab` feature builds an Android NativeActivity calibration which attempts at most one short four-present calibration before starting the current game's GLES path. A failure is logged and never retried during that Activity lifetime. Successful calibration is also torn down before EGL claims the native window. The default feature set does **not** run or compile this laboratory into the game. Never enable it in a production package.

The experiment has not ported world materials or swapped the gameplay renderer to Vulkan. The calibration triangle is a diagnostic, not an image of the game. On a hung driver, safe retirement may still wait for the device; no general guarantee against vendor driver hangs.

## Tested WSI sequence

Mesa lavapipe software Vulkan, Khronos validation with synchronization validation enabled; loader confirmed insertion. Genuine `vkAcquireNextImageKHR`, queue submit and `vkQueuePresentKHR` through `VK_EXT_headless_surface`:
- 440 accepted presentation calls over six swapchain recreations: 640×360, 720×1280, 1280×720, a zero drawable window then 512×512, pause/resume, same-size invalidation.
- Six deliberate deferred frames during zero size and suspension.
- 30 additional accepted presentations after destroying and rebuilding surface/device, forced single-indirect fallback.
- 50 accepted presentations from the independent external recorder across two different extents, then injected recorder error after acquisition, poisoned presenter refuses more work, teardown; another presenter accepted 10 frames on the same surface.
- **530 accepted headless presentations**, no Vulkan validation errors in the test. Headless is not a physical display, Android WSI driver or FPS measurement. OUT_OF_DATE, SUBOPTIMAL, DEVICE_LOST and SURFACE_LOST classification tested with synthetic API result values; hardware loss/out-of-date not induced on headless.

The 1,745,660 real world/city visibility comparisons and pixel-identical direct/indirect offscreen fixture from stage 1 were rechecked. Existing gameplay assets and GLES shader files are untouched.

## Test / build instructions

On Linux, Mesa lavapipe (or a Vulkan driver with headless-surface support), EGL/GLES, Rust 1.85.1, and Khronos validation:
```sh
export VK_INSTANCE_LAYERS=VK_LAYER_KHRONOS_validation
export VK_LAYER_ENABLES=VK_VALIDATION_FEATURE_ENABLE_SYNCHRONIZATION_VALIDATION_EXT
tools/verify_vulkan_lab.sh
```
For native ARM64 link validation (NDK r27d or equivalent), with the Rust Android ARM64 target installed:
```sh
export ANDROID_NDK_HOME=/path/to/ndk
tools/verify_android_wsi_link.sh
```
No APK or release is made by these scripts.

## Next stage

Port opaque world geometry and existing material math to Vulkan with identical texture bytes, lighting conventions, draw ordering, precision, and camera depth. Use the WSI recorder with device-local resident buffers and explicit frame graphs; include all islands and Meridian. Add dynamic cars, shadows, reflections, waters/particles/transparent passes, post and HUD before any gameplay backend switch. After native physical acceptance, exercise the existing actual-present 30 Hz gate on Galaxy A15 at full selected graphics, including repeated winter, forest, village, quarry, city rain/night, bridge, garage and apartments routes and thermal soak. Keep release blocked until physical evidence, not synthetic timing.

Final integration checks:
- All **196 release-mode Rust tests** passed (189 from the foundation and seven new WSI planning/error tests).
- Native NDK r27d ARM64 release-profile linkage, both the explicit laboratory and default GLES build. AArch64 shared ELF, exported NativeActivity entry point, every LOAD segment aligned at 16 KiB, no direct `libvulkan` dynamic dependency. No APK was packaged. Missing software Vulkan ICD was also exercised: a clean error, not a process panic.
- Five existing gameplay **GLES** renders at 1440×720 compared against stable 0.9.7: start, wetpad, Meridian night, winter forest, X6 garage. All RGB pixels, triangle counts and draw counts exactly match. Host software timings are not used to claim performance gains.
- Machine-readable evidence: [engine2-wsi-evidence.json](engine2-wsi-evidence.json).
