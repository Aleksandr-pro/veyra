# Engine 2.0 — stage 10G: original quality resolution and native HUD

The live Vulkan backend now uses the same shared resolution policy as the
original GLES renderer: internal scene height is capped at 540/810/1080 for
the existing low/balance/ultra presets, multiplied by the existing scale,
then clipped to the native surface height and rounded with the actual
screen aspect. No change in preset, texture quality, draw distance, source
models, Android scale or scene resolution relative to original GLES.

The scene color and sampled depth images use the *internal* extent. AO
targets retain the source half/third size rule; the live AO shader's depth
texel spacing is corrected to the original GLES 1/internal-size uniform
(the older isolated diagnostic fixture still retains its previous
parameters for exact regression tests). Final grading, AA, bloom, motion
and original HUD are resolved directly at the actual native screen
resolution. HUD geometry uses the original internal resolution label and
native layout/touch coordinates. The swapchain receives a native-sized
final image, not an enlarged rasterized HUD. A settings resolution change
or native window resize rebuilds the feature-gated Vulkan renderer; further
resource-retaining resize optimization is possible, but no automatic
resolution reduction is introduced.

Actual Linux Vulkan split test: selected low preset at native 1440x720
renders scene 1080x540 and final HUD at 1440x720. It reads the real source
scene RGBA and depth for an independent GLES post/HUD comparison at the
same native screen. Mean pixel-channel difference 0.021834/255,
99.999904% pixels within 8, 100% within 32, 24,111 source HUD vertices.
Three actual WSI presentations complete at the split size. The readback
path is Linux diagnostics only; Android has no extra source color transfer
usage and no CPU copy. Khronos validation reports zero errors in the
verified run.

No mobile FPS validation is implied by these results. Main and stable
release remain unchanged until physical device evidence and remaining
performance work are complete.
