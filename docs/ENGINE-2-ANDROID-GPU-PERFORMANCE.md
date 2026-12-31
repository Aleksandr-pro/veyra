# Android GPU performance: conservative elimination of unnecessary work

The previous signed private rotation-fix candidate ran correctly on the real
Samsung A15, but its 120-second Meridian route was 5.9 display FPS, all
intervals janky, p99 299.6 ms. Instantaneous GPU timing was 131.6 ms in city
and 209.7 ms on coast. Real 30 FPS requires a 33.3 ms frame budget; this
result blocks production publication.

Changes (no texture/mesh/lighting/preset downgrade):
* CPU-resident bounds are classified against the existing conservative
  six-plane test. Emit only visible commands, merge adjacent intervals
  with the same base vertex/instance and raster order. Removes per-pass
  zero-count GPU commands and compute-to-indirect barriers from map,
  shadow, mixed, water, glass and reflected draws.
* Use original spatial microchunks on frustum/clip boundaries. Shadow
  geometry gets independent light-space visibility, never camera occlusion.
* Reuse existing city opaque-facade volumes for near-to-far main-view
  occlusion only. Shadow, glass and reflection ranges remain separate.
* Main-view fragment shaders for proven non-cutout material ranges remove
  impossible discard statements; source color, texture and lighting math
  unchanged. Exact homogeneous road/terrain runs may use a constant-ID
  specialization. Mixed/cutout ranges use the original shader.
* Original grass cards and twelve 3-segment blades use an indexed stream:
  228 triangle vertex references, 104 unique vertex IDs (8 card, 96 blade),
  identical geometry and primitive order. The cutout cards keep alpha
  testing; opaque blades use the same lighting without an impossible clip.
* Diagnostic HUD exposes measured per-pass GPU milliseconds (static/dynamic
  shadow, reflections, scene, post/HUD, output); real display FPS remains
  independent of submission rate. No new visual asset or preset changes.

Verification: 228 automated tests, 64 exact previous Engine 2 diagnostic
PPMs, six city opaque and six city glazing exact comparisons, 37 actual
headless Vulkan presentations; no Vulkan validation errors. Main command
counts at two representative route poses: 1020 source ranges to 304 draws,
5948 source ranges to 424 draws. Desktop software GPU timing is not an
Android FPS measurement. Physical candidate verification remains pending.
The new private test APK has its own package, label and temporary signing
key; main and public release tag remain untouched.
