# VEYRA Engine 2.0 — Vulkan foundation (development branch, not a release)

Base is the **actual stable 0.9.7 tag** (`6469a2bae6e25f09fa923e511129ca60619ec198`), not the older default branch. This work does not change the default GLES presenter, scene generation, existing shader code, textures, models, graphics quality, physics, control, save data, package ID or updater. Nothing is published as an APK.

## Stage 1 implemented

- Optional native Rust Vulkan 1.0 backend via ash (dynamic loader, no compulsory Vulkan dependency at runtime for normal GLES builds). Physical capabilities, one externally synchronized graphics+compute queue, device/memory/limit selection, explicit descriptor, pipeline, buffer, command-pool and fence lifetime management. Vulkan device absence is an error in the lab, not a reason to alter the stable game's renderer.
- Render graph with declared accesses, uninitialized-resource rejection, RAW/WAR/WAW dependencies, deterministic scheduling, cycle detection, buffer barrier derivation and resource lifetime analysis. All 64 combinations of optional main/shadow/glass/coast/wet/AO passes tested. Each distinct camera has its own visibility stream; never reuse the main camera for mirrors or shadows. Imported cached render targets must already be initialized. This is a hazard compiler, not yet a production Vulkan image-layout/aliasing allocator.
- GPU-driven conservative six-plane culling of existing indexed world and full-detail Meridian sector draw ranges. It emits the exact Vulkan indexed indirect record layout, zeroing only rejected index counts. All vertex/index offsets, order, and counts of retained commands are preserved. Invalid/nonfinite bounds stay visible; extra conservative margin protects clip edges. The diagnostic adapter prepares Meridian's 209 sectors in bounded independent CPU jobs (max 4), joins deterministically, and assigns virtual packed arena offsets. Existing runtime sector LOD decisions are not replaced.
- Real offscreen graphics pipeline with an RGBA8 target: compute output consumed immediately as indirect draw commands, without CPU readback or another application submission **between compute and draw**. It compares the entire RGBA image against unculled direct rendering, verifies repeated command/attachment reuse and forced single-command fallback. This is a diagnostic raster fixture, not a screenshot of a ported game.
- Optional queue timestamp profiling; it measures the compute dispatch and synchronization interval, not game FPS. The pipeline cache handle and data query exist; persistent driver-specific cache serialization and warm-up remain future work.
- Android WSI capability probe resolves the required instance/device extensions, checks actual native-window surface formats, present modes and graphics+compute+present queue family. It borrows the live native window and cleans up its surface/instance. Compiles under Android ARM64. **It has not run on a physical phone, does not create a swapchain and is not called by the existing presenter.**

## What is not complete

This is the tested foundation of Engine 2.0, not a drop-in replacement for the 0.9.7 renderer. No Vulkan gameplay FPS has been measured. The culling experiment does not include occlusion/Hi-Z, moving traffic, animated vehicles or transparent scene ordering beyond the diagnostic range ordering. Host-coherent temporary buffers and synchronous readback are deliberately for validation only; production needs device-local arenas, frame-in-flight fencing, and GPU indirect consumption without a per-frame CPU wait.

## Next stages / acceptance gates

1. Native Android swapchain ownership: handle pause, resize, orientation, SurfaceLost/OutOfDate and device loss. Present known Vulkan calibration geometry at full screen; record actual SurfaceFlinger timestamps. Never silently select this backend unless all limits/format requirements pass. Existing EGL remains available on failure.
2. Port opaque terrain/architecture meshes and the material pipeline to device-local buffers/texture arrays. Preserve GLES shader math, asset bytes, index order and conventions (projection, depth, sRGB, reflection and sampling). Establish screenshot control scenes and confirm real hardware results against stable.
3. Add hierarchical conservative Hi-Z culling and bounded resident geometry/meshlet hierarchy; use real depth history safely across camera jumps, weather, reflections and teleports. No changes in visible object quality or existing authored LOD policy without explicit scope.
4. Port all shadow, sea, reflections, transparent/glass/particles, vehicles, post, HUD and weather passes before considering switching the active renderer. Extend existing render graph to image layouts and frame-in-flight resource lifetime validation. Add persistent pipeline cache scoped to device/driver and carefully measure tile bandwidth before any async queue work.
5. Run the existing 30 FPS physical release gate on the owner's Galaxy A15 (exact model/SoC and installed APK provenance), full-quality 1.0 scale, repeated worst-case routes and thermal soak. No preview or stable release merely because a software driver is fast. Unlimited arbitrary work cannot be guaranteed on finite hardware; the gate is observable sustained actual 30 Hz presentation, not an FPS label.

## Reproduction

Use the repository's Rust 1.85.1 toolchain, Linux Vulkan driver (e.g. Mesa lavapipe for correctness, not mobile performance), EGL/GLES and optionally Khronos validation. Install the Android target through rustup. Then:
```sh
# Optional: use Vulkan validation and synchronization validation if installed.
export VK_INSTANCE_LAYERS=VK_LAYER_KHRONOS_validation
export VK_LAYER_ENABLES=VK_VALIDATION_FEATURE_ENABLE_SYNCHRONIZATION_VALIDATION_EXT
tools/verify_vulkan_lab.sh
```
Rebuild shader binaries from source without altering existing game shaders:
```sh
glslangValidator -V --target-env vulkan1.0 shaders/vulkan_cull.comp -o src/engine2/cull.spv
glslangValidator -V --target-env vulkan1.0 shaders/vulkan_lab.vert -o src/engine2/vulkan_lab.vert.spv
glslangValidator -V --target-env vulkan1.0 shaders/vulkan_lab.frag -o src/engine2/vulkan_lab.frag.spv
for f in src/engine2/*.spv; do spirv-val --target-env vulkan1.0 "$f"; done
```

## Measured laboratory results (31 December 2026)

- On Mesa lavapipe software Vulkan with the Khronos validation layer loaded: 20 views of 12,045 real static world ranges, 20 views of 75,232 real full-detail city ranges, plus three diagnostic boundary/invalid candidates per view. **1,745,660** GPU command comparisons against the conservative CPU reference and existing GLES visibility classifier; no false rejection, no changed retained draw range or ordering. No reported Vulkan validation errors in these runs.
- Direct raster versus GPU-driven multi-draw, repeated raster, and forced single-indirect fallback: all 131,072 RGBA bytes equal on a 256×128 diagnostic fixture. 223 of 377 draw commands rejected; 24,864 colored pixels (non-empty image).
- Existing **GLES** default path, reference 0.9.7 / candidate: five full 1440×720 native RGB frames (start, wetpad, Meridian night, winter forest, X6 garage) matched byte-for-byte, with equal draw/triangle counts. These are end-to-end software GLES captures, not Vulkan gameplay visuals.
- All **189 Rust tests** passed in release mode (179 existing and 10 new). Rust 1.85.1 Android ARM64 check passed both with and without experimental feature; no physical Android Vulkan or presentation test.
- Machine-readable measured command counts and default GLES image hashes: [engine2-vulkan-evidence.json](engine2-vulkan-evidence.json).
