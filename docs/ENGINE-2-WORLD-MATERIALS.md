# VEYRA Engine 2.0 — real opaque world geometry/material port

**Internal development milestone, not a new release.** Parent `9bf46d278f3a53e0b752cf35013b42f13e1cd3a0` (Android WSI foundation). The default gameplay renderer remains the original stable 0.9.7 GLES. This milestone runs a genuine Vulkan material raster, not a synthetic triangle or a game screenshot produced by another renderer.

## Implemented

- Original summer/winter world and Meridian GLSL shaders have an ABI-only Vulkan conversion: explicit attribute/varying locations, sampler bindings, shared std140 uniform blocks, GL-to-Vulkan raster depth mapping, instance index convention. Original shader source files are unmodified; no lighting, shading, texture sampling, procedural material math or material quality branch was replaced. Offline GLSL→SPIR-V compilation, validation, reflected uniform offsets and sampler binding verification. The losslessly compressed SPIR-V reproduces byte-for-byte with the recorded compiler.
- Original 20-byte vertices retained exactly (float positions, SNORM8 normals, UNORM8 material/color). **4,315,631 real world vertices and 12,585,603 original indices** spanning existing authored LOD alternatives; these are stored-data counts, not per-frame triangle counts. Old parent distance and quality LOD rules retained (Ultra for isolated comparison). Existing city initial Ultra-distance rings and opaque sector geometry used for Meridian/port. Other city transparent/traffic and dynamic meshes are not drawn in this pass.
- Device-local vertex/index allocations via bounded staging; GPU indirect visibility continues to use conservative chunk bounds. Core Vulkan's first provoking vertex differs from GLES's last, so triangles cyclically rotate indices without changing winding, vertex identity, flat material IDs, or input triangle ordering. Index pages use original lossless 16-bit intervals and base-vertex offsets (32-bit fallback if necessary); split indirect commands only at triangle-aligned page boundaries while retaining original conservative bounds. The Vulkan world's initial 136,655,032-byte vertex/index arena reduced to **111,483,828 bytes** (25,171,204 bytes saved, about 24.0 MiB) with exact pixel-for-pixel output relative to the 32-bit Vulkan pass. This is a reduction versus the initial Vulkan representation, not a new claimed gain versus the old GLES renderer.
- Real texture decoder reads the existing bundled JPEGs in original dimensions/layer order and the actual procedural foliage/noise. Original RGB channels preserved, never recompressed or spatially downscaled. RGB8 used where full format/filter features permit; otherwise exact alpha=255 expansion to RGBA8. Actual image arrays, normal/roughness/relief, street signs, canopy, warehouse relief and traffic atlas, same wrap/filter conventions, full mip chains generated on GPU. Source aliasing avoids duplicate allocations. Diagnostic all-resident texture bank = 19 unique images (including the explicit neutral shadow depth binding); 147,324,928 original decoded bytes and 256,516,864 software-driver device-local allocation bytes including mipmaps. Production on Android must stream and budget real resident images/sectors; do not mistake the lab's complete all-resident allocation for A15 memory qualification.
- Actual opaque geometry renders to depth-tested RGBA8 Vulkan framebuffer, consuming compute-generated indirect draws in the same submission, no CPU readback between culling and raster. Pipelines, original geometry allocations, texture bank and candidate/indirect buffers retained across diagnostic captures. Readback is only at the end of diagnostic captures for quality comparison, not a proposed gameplay presentation path. Independent Vulkan-only native sample renders actual selected scene without initializing EGL or reading any GLES-rendered pixels.
- Explicit Android laboratory feature exports `veyra_material_lab_probe(scene_index: u32)` for a private future native harness. Default Android library has no such symbol; no launch path calls it. Both native ARM64 release-profile libraries link with 16 KiB LOAD alignment and no direct Vulkan-loader dependency. This does not demonstrate execution or FPS on a physical phone.

## Measured quality and regression

12 paired images, **960×540**, comparing the *same isolated original GLES shader/material pass* with Vulkan, using the original real geometry. Coast, wet coast, bridge, village, garage, forest, quarry, winter, Meridian daylight/night/rain and port. All passed the strict gate: mean absolute RGB error ≤1.5 out of 255, at least 95% pixels within 8 levels on all channels, at least 99.5% within 32 levels. Observed worst mean error ≤0.685/255, lowest within-8 coverage 96.93%; remaining differences are small raster/filter/derivative precision differences, not a substitute for full-game visual parity. All 12 corresponding 32-bit versus compact 16-bit Vulkan frames were byte-identical (RGB PPM, not merely similar). Khronos validation and synchronization validation were enabled with zero reported errors in the passing final run. A diagnostic GLES resource-reuse bug exposed by repeated city views was fixed by invalidating the GLES test cache when deleted GL object names can be recycled; the default game path did not change.

Existing default GLES path: five 1440×720 full gameplay reference frames matched 0.9.7 exactly, with identical draw and triangle counts. All 200 Rust tests passed with Vulkan lab feature (196 previous plus four new). Default ARM64 library binary hash was identical to the preceding milestone when built with the same profile/configuration. No physical Android execution or presentation-rate result claimed.

**Deliberate limits:** The paired view is an isolated opaque-material pass. A neutral depth comparison texel is bound instead of a real shadow pass; mirror uses the same neutral fallback convention as the non-reflected path; no dynamic shadow map, water/sea pass, sky, real mirror, transparent glass, meadow instances, vehicles, HUD, postprocessing or complete motion/weather composition is asserted complete. Day/night/wet material equations are exercised, not the full final lighting image. Full gameplay Vulkan swapchain integration still needs the remaining passes and compatible GPU memory residency. Do not publish the diagnostic images as a gameplay reveal.

Machine-readable evidence: [engine2-material-evidence.json](engine2-material-evidence.json).

## Reproduce

Linux with Rust 1.85.1, original EGL/GLES, Mesa lavapipe or real Vulkan driver, glslang 15.1.0 and SPIR-V tools. Khronos validation optional but recommended.
```sh
export VK_INSTANCE_LAYERS=VK_LAYER_KHRONOS_validation
export VK_LAYER_ENABLES=VK_VALIDATION_FEATURE_ENABLE_SYNCHRONIZATION_VALIDATION_EXT
tools/verify_vulkan_materials.sh
```

Native ARM64 compile/link, official Android NDK r27d, Rust aarch64-linux-android target:
```sh
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=/path/to/ndk/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android26-clang
export RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384 -C link-arg=-Wl,-z,common-page-size=16384"
cargo build --locked --release --lib --target aarch64-linux-android --features android-vulkan-material-lab
```

## Next work

Port real depth/shadow and sky passes on the same shader ABI, then wet and glass reflection, animated foliage/meadow, water, cars and traffic, post and HUD. Integrate the WSI recorder with device-local resident mesh and texture streaming; no per-frame GPU-to-CPU readback in gameplay. Validate exact material settings and original texture bytes on an actual Android GPU, compare the complete rendered world at full quality, and run the existing sustained 30 FPS physical device gate on the owner's Galaxy A15. No release until the verified gate and explicit owner direction.
