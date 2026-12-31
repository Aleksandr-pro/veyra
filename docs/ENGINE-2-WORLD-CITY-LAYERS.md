# Engine 2.0 — stage 10F: continuous base world + Meridian

The actual Android Vulkan gameplay path no longer switches out the entire
base world when the car enters Meridian, or drops the city and its bridge
when returning. Both source geometry layers now share one main scene depth
attachment and the original weather, camera and shadow projection. Each
layer has independent source-family uniform storage, graphics pipeline,
GPU frustum list and indirect draw buffer. Original opaque base geometry
is drawn before city geometry. Meridian glazing remains far-to-near and
depth-write-disabled, whether the city is the primary or secondary layer.
Source traffic is eligible in the camera based on the real city layer
rather than the player's region toggle.

The same independent base/city candidate sets are used in the static
shadow map and all enabled planar reflection jobs. The shadow key includes
secondary mesh generation and candidate list, so a changed source layer
cannot leave a stale static map. At a fixed camera the complete composed
result and static shadow cache remain stable. The primary frame still owns
sky, sea, HUD, camera, effects and quality. No authored textures, meshes,
materials, physics or graphical detail were replaced. City residency remains
incremental, and uses the established region-independent source tier list;
the GPU culls invisible geometry. The extra layer intentionally restores
previously missing original objects rather than representing an FPS gain.

## Verification

Real source camera and source physics at the bridge in both directions.
27.7e4 and 22.5e4 visible pixels differ between primary-only and the full
mixed world (the restored bridge, city skyline and coastal homes); identical
repeated mixed frames prove stable rendering. Both directions exercise four
reflection jobs in total, with both source layers eligible. A continuous
20-frame real WSI driving test crosses the region boundary from z=-315m to
z=-328.344m, without repositioning during the drive. Khronos synchronization
validation reports no errors. This is actual rendered output, not a concept.

## Remaining release gates

This is a migration checkpoint, not a published or device-verified APK.
Source quality resolution policy (including native HUD versus internal
scene size), asynchronous sector prefetch, mobile GPU frame pacing, memory
and pass budget work still need verification on the Galaxy A15. No claim
of 30 FPS from software GPU timing; no main/tag/APK release changes.
