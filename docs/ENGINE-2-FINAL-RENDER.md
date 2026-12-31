# Engine 2.0 — stage 9: native Vulkan final composition

This stage ports the established final composition, not a visual mockup. It
preserves the existing GLSL postprocess algorithms, original Inter atlas,
Game/Hud layout, speed/gear indications, controls, pause, map and garage menu.
The native path renders world materials, shadows, water, vehicles, botanical
geometry, tire marks and wheel-contact effects, then optionally depth-aware AO
(half or third resolution), resolves the original grading/bloom/AA/speed effects,
alpha-composes the original HUD, and samples the final image into an acquired
swapchain image. Stage 8's world-space rain replaces the redundant screen-space
rain overlay in the new renderer. Original marks use alpha blending and depth
testing without writes.

The full presentation path records these stages in one command buffer, with no
intermediate CPU readback; the explicit final diagnostic readback is separate.
The display shader handles GL-compatible image orientation and preserves
display-space colors when the swapchain attachment is sRGB. Main scene depth
is sampled with nearest filtering. Swapchain display resources follow the
swapchain generation. Existing frame fences protect the shared renderer arena;
this is not a multiple-in-flight scene renderer yet.

## Verification scope

Nine actual world scenarios render full composition at 960x540. Independent
GLES execution of the original post/HUD source consumes the same actual Vulkan
raw scene color/depth (not a separately rendered source world); this isolates
the new postprocessing/UI implementation. The reference depth sampler uses
explicit highp to avoid lowp depth quantization on Mesa GLES; the shipped
legacy GLSL is unchanged. Comparisons include all three quality modes,
coastal gameplay, drift, dust, rain and winter, pause, controls, map, arrows
and garage. All 23 comparisons satisfy the thresholds (mean <= 1.25/255,
within 8 >= 97%, within 32 >= 99.5%). Maximum channel mean 0.631483/255
(winter post), minimum pixels within 8 = 98.426505%; minimum within 32 =
99.995756%. Actual HUD uses source Game state, not hardcoded artwork.

The headless Vulkan WSI probe acquires, records and presents 16 frames
across four regions and rebuilds four swapchains, including live Game stepping
and pause menu. Khronos synchronization validation produced no errors in
these runs. Additional final color images allocate 2,826,240 bytes at the
diagnostic resolution, excluding the existing source resources and font.

## Release boundary

This remains an isolated engine migration branch. No new public APK or release.
The diagnostic resolution is fixed; the Android NativeActivity still uses its
legacy game loop by default. Next: continuously drive the new renderer from
the native activity with correct resize/input/audio/settings lifecycle,
stream the city and world geometry, ensure remaining live scene features
have parity, profile moving scenes and frame pacing on mobile, and validate
on the target Samsung Galaxy A15. The software Vulkan checks measure correctness
and presentation, not physical phone FPS or thermal behavior. A release must
not claim stable 30 FPS before device verification.
