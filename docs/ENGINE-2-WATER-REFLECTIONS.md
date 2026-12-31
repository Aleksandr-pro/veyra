# VEYRA Engine 2.0 — stage 5: water, road and window reflections

Parent: `1f756bd7136d908ecb09f616575ed58599f0d58e`. Stable reference: `veyra-v0.9.7`.
Separate development branch only; no APK/release or Android FPS claim.

## Real rendering, unchanged assets

- Ported the original summer/winter ocean vertex and fragment shaders (actual authored waves, world coordinates, shore depth, Fresnel, normal perturbation, foam and sun glint) through the deterministic GLSL-to-SPIR-V ABI converter. Original source files unchanged. Animated clock snapshots deform the actual mesh, not a static sky image. Source sea geometry is the original 116,881 vertices / 686,655 indices, 2,441 original padded chunks (1,835 legacy/summer); original 128×128 periodic wave field and both terrain bed maps, original image dimensions, mipmaps and wrap rules. Uses the existing exact 16-bit index-page optimization and independently GPU-culls the animated sea with its original wave-displacement padding.
- A coherent frame plan builds three independent planar reflected cameras: road tangent from the four real wheel ground samples (same suspension plane formula), sea at y=0, garage pane plane. All retain the original light and shadow snapshot, exact matrix/clip conventions and original Ultra resolution ratios, road 480×270, sea and window 320×180 at a 960×540 lab view. Color images are sampled directly on the GPU with correct barriers, depth testing and linear filtering; no intermediate CPU readback or image substitution. Offscreen shaders bind a neutral fallback rather than sample their own live color attachment. Final road and water shaders consume the actual reflected scene texture. The original physical glass panes use the original Fresnel/tint/streak/transparency shader, alpha blending, depth test without depth write, far facade first. The city includes its actual opaque buildings/materials, not synthetic skyline images.
- Existing original visibility rules gate reflection jobs (nearby wet road material, coastal water within the original 410m/weather range, external garage glass within 55m; city road/sea sector cutoffs 395/720m). Preserve original terrain LODs, conservative bounds and clip rules; each reflection has its own GPU visibility list and independent indirect buffer. No reflections are computed for disabled diagnostic surfaces without a consumer. Runtime lab prepasses and main scene record together in the same Vulkan submission, shared original geometry and bank. Reflection allocations and textures are retained across captures. Production memory residency and depth occlusion will still be needed on Android.
- Source panorama, geometry, physics, materials and default gameplay remain unchanged. The GLES reference now explicitly resets the real active texture unit before invalidating the diagnostic cache; this fixes a stale foliage sampler exposed when alternating city and garage scenes without touching the stable gameplay renderer. The independent GLES diagnostic also explicitly uploads tightly packed rows: the original R8 winter bed is 421 pixels wide, so default four-byte unpack alignment is invalid. The Vulkan upload already used the exact authored bytes. This is reference-side correction of a driver-state issue, not a change of the stable game or authored terrain. Synchronization validation exposed an early-depth write scope in a sampled reflection attachment; the corrected dependency synchronizes both color and depth.

## Verification

23 independent original-GLES/Vulkan paired 960×540 views across the coast, wet coast, bridge, village, garage, forest, quarry, winter, port and six city weather/time conditions; additional bays, northern coast, port basin in day/sunset, exterior garage dry/wet and two wave-clock snapshots. Same strict pixel-level gate as preceding stages (mean RGB error ≤1.5/255, ≥95% pixels within 8 on all channels, ≥99.5% within 32). Rendered ablations disable reflections, water/panes, and each individual reflection consumer when multiple are present. The test fails unless a real road, sea and window reflection each change over 1,000 output pixels. Both clock snapshots must differ. Real source geometry and Vulkan-only native raster are tested; all images are isolated composited passes, **not complete gameplay frames**. Actual gameplay legacy GLES reference is tested separately against stable 0.9.7.

Machine-readable results: [engine2-water-evidence.json](engine2-water-evidence.json).
Reproduce on Linux with Rust 1.85.1, glslang 15.1.0, Mesa lavapipe or actual supported Vulkan GPU:
```sh
export VK_INSTANCE_LAYERS=VK_LAYER_KHRONOS_validation
export VK_LAYER_ENABLES=VK_VALIDATION_FEATURE_ENABLE_SYNCHRONIZATION_VALIDATION_EXT
tools/verify_vulkan_surfaces.sh
```
ARM64 diagnostic export `veyra_surface_lab_probe(scene_index)` is opt-in only with `android-vulkan-material-lab`, never invoked by the default Android entry point. Existing explicit Vulkan-only offscreen samples remain available. The physical Galaxy A15 FPS gate is not met by software-rendered desktop comparisons; no release.

## Next work

Dynamic vehicles/traffic, their real shadow casters and moving geometry, city glass/transparent overlays, animated meadow instances and particles, local lights/post/HUD, complete runtime WSI and world-sector/texture residency, sustained performance and full-frame quality checks on a physical Android GPU. Preserve all authored quality settings.
