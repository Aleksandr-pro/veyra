# Engine 2.0 — stage 10A: continuous NativeActivity backend

The isolated `android-vulkan-live` feature selects the new Vulkan backend
directly in the actual Android NativeActivity event loop. It is not a startup
calibration followed by GLES, and it is not enabled by the default release.
On initialization or draw errors it releases every Vulkan resource and the
surface before opening the existing GLES backend, with the same Game instance.
Window destruction remains acknowledged only after the owned backend has
been dropped; resize recreates resources at the new surface dimensions. A
dedicated heap allocation owns the Vulkan context; its private borrowed
resources are destroyed before reclaiming the allocation. No context references
escape the owner. The existing input dispatch, preferences, vehicle persistence,
updater, timing cadence, vibration and audio loop are reused.

## Work performed

* Shared Game frame preparation and fixed-step callback drive contact effects
  from actual physics, not display-frame rate. Pause freezes simulation, resize
  uses existing touch invalidation and native aspect; the legacy Game renderer
  calls the same logic with a no-op callback.
* Native target and readback extent are explicit, AO uses the original half/third
  quality rule, frustum uses actual camera aspect. Live weather uses actual
  evolving Climate instead of recreating a preset each frame.
* WSI takes the complete world/actors/effects/post/HUD submission. The native
  loop handles Deferred/Rebuild without presenting a synthetic image. It
  maintains pending simulation time bounded by the original 0.1s clamp.
* World mesh CPU vertices are freed once uploaded, as are actor/surface source
  meshes; culling metadata and source grass seeds stay resident. Rebuild uses
  a fresh scenery World when needed so collision obstacles do not duplicate.
* City mesh is retained while the original Ultra tier key remains unchanged;
  a conservative reflection distance bound avoids removing casters too early.
* Android logging records actual submitted frame rate, deferrals, mean/max
  CPU wall time and dimensions. This is not display FPS or GPU timing.

## Tested

The native Linux Vulkan `vulkan_live_probe` uses the real shared live frame
loop, source input and physics, two non-16:9 extents (1040x520, 1229x567),
pause/resume, actual WSI swapchain recreation, weather, and vehicle/location
changes. 37 presented frames across two extents, 4 rebuilds, one city upload
during the short city drive; no Khronos synchronization validation error.
The Android target is built with the new opt-in feature; no emulator or
physical Android invocation is claimed.

## Remaining release gates

This checkpoint is not a candidate public release. Full city sector streaming
must replace the combined city buffer regeneration at tier boundaries, with
actual cross-island world and city layers visible simultaneously. The live
renderer must port city glazing and dynamic garage doors and check other
legacy scene passes, including cameras and all region/quality transitions.
Current mobile path uses full surface resolution and serialized shared buffers;
it needs exact legacy quality/resolution policy, GPU timestamp profiling,
memory and streaming budget work, plus long moving-camera tests. It does not
yet demonstrate the target 30 FPS on Samsung Galaxy A15; the user requires
actual device evidence with the established visual quality preserved before a
real release. No changes to main, stable APK, release tag, or update manifest.
