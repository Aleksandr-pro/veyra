# VEYRA Hi-Z Test (experimental, on top of 0.9.16 Software Meshlets)

This is **not an official release**. The existing material, geometry, camera,
shadow, reflection, physics, sound and ASTC asset pipelines are unchanged.
The new optional `software-hiz` feature adds conservative current-frame
software occlusion and Vulkan compute-to-indirect submission.

* Project exact source opaque triangles/quads from the currently submitted
  world/city ranges into a 64×64 depth grid. Select only verified static
  material classes, retain source index ranges, exclude cutout/animated and
  uncertain surfaces. Each tile is covered only when its entire expanded
  square lies strictly inside a projected face. Store the farthest camera
  depth plus a safety bias; uncovered tiles remain infinity.
* Seven max-depth levels preserve every gap. A candidate or meshlet can be
  rejected only if its padded exact bounds project wholly behind the
  conservative occluder depth. Near clipping, bad bounds, missing metadata
  and unsupported inputs fail open. Trim hidden clusters at existing draw
  boundaries without adding meshlet splits. Use a spatial index and bounded
  occluder/cell work, rather than scanning or rendering the complete world.
* Current camera only: no stale prev-frame depth during fast motion or
  teleports. Independent shadow/reflection/glass/actor/particle paths remain
  untouched; the feature is restricted to the main static opaque stream.
* Where Vulkan reports multiDrawIndirect and adequate storage limits, the
  compute shader reads the same packed conservative pyramid, checks projected
  bounds and emits exact VkDrawIndexedIndirectCommand records. Incompatible
  material/pipeline switches retain original order. Only group consecutive
  compatible commands, within maxDrawIndirectCount. The host-write → compute
  read and compute-write → draw-indirect-read barriers are in the same
  command buffer; no extra queue submission or per-frame readback. Insufficient
  batching opportunity, unsupported capability or allocation failure falls
  back to ordinary direct drawing with CPU visibility. CPU prepares the
  pyramid; this revision does not claim a GPU rasterized depth pyramid.
* Diagnostics: run `hiz_probe` on Vulkan to compare seven command records
  (coverage, gaps, equal depth and invalid queries), `vulkan_loading_capture`,
  `vulkan_mixed_layers_probe`, `vulkan_material_probe` and live runtime probes.
  Host environment `VEYRA_HIZ_OFF=1` disables both new paths, while
  `VEYRA_HIZ_CPU=1` disables indirect dispatch only. ASTC bank and sound bank
  must be rebuilt/linked under their existing verified source identity rules.
  Linux Vulkan evidence does not establish physical A15 FPS.
