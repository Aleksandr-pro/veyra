# VEYRA 0.9.8 — Taiga / quarry frame-cost regression

Rationale: after the 0.9.8 publication the owner reported severe FPS loss on
Taiga, particularly the quarry. Do not modify the already shipped package,
models, textures, terrain, lighting, particles, suspension, shadow or LOD
quality. The next artifact is an independently installable device test.

## Reproduction
Native Vulkan WSI, software Mesa llvmpipe, 1755×810, Balance selected.
Ten surveyed stops cover both bridges, Taiga entry, the western/southern
forest, quarry ramp/floor/east, original coast and Berezovka controls.
Before the change the scene pass dominated in Taiga (roughly 184–220 ms
in the warmed repeat compared to ~125 ms coast); preparation/actors/city
CPU work remained sub-millisecond. This is not a Samsung GPU benchmark.

## Exact rendering optimizations
- Material IDs 2/90/91 have identical color paths in both existing world
  shaders. Classify only those world IDs as the pre-existing specialized
  natural-ground pipeline; city arena classification stays separate.
- Specialized world terrain/haul-road shader skips analytic support masks
  only where they are mathematically zero: quarry talus outside all
  expanded bands, stockpiles outside the conservative enclosing box,
  crawler marks outside their bounded footprint. Every contributing
  texture lookup, PBR equation, parallax, rock scan, normal and lighting
  computation is unchanged. Existing artist GLSL and assets are unchanged.
- Taiga main render pass prefills depth from the identical original vertex
  shader and proven non-discarding world intervals. No color writes.
  Original ordered draws and all triangles are still used; alpha cutouts
  are excluded, depth compare remains LEQUAL, and other regions do not
  use this depth prefill. The extra depth work avoids redundant expensive
  terrain fragment evaluation.
- Rejected experiments: splitting mixed material intervals caused 2–4×
  draw commands; prefill of alpha ranges and a foliage-only shader increased
  overhead without reliable improvement. They are not part of this branch.

## Measured warm repeat
Five forest/quarry stops, GPU total p50 per stop (software Vulkan, not mobile):
forest-west 240.3→205.2 ms; ramp 205.8→186.0 ms;
floor 254.8→215.7 ms; east 273.3→220.8 ms;
south 203.6→205.9 ms. Median 240.3→205.9 ms (14.3%).
Median scene pass among those stops 203.5→167.2 ms (17.8%).
Some control locations vary negatively within measurement noise; no
claim of universal speed increase. Main-view triangle count is
unchanged at every sampled stop. See engine2-taiga-profile.json.

## Verification
231 Rust tests passed. Final 64 offline composition frame hashes match
the 0.9.8 source reference exactly, including dry/wet forest, quarry dust,
city, winter, garage, UI and the original coast.
136 native WSI presentations: 40 stop samples plus 48 dry and 48 wet
moving quarry frames; traveled 25.96 m dry and 24.28 m wet. Each moving
case refreshed five static shadow windows and exercised actual car physics.
Android ARM64 test package `kz.veyra.drive.preview.v098_a15_taiga_20270101`,
46 / 0.9.8, debug-signed and verified APK, 16 KiB alignment.
SHA-256: ffac785f68dea6c807726fcd46cd37d1d6a6b2df69d09fe92583dff886502c64.

This is a private side-by-side test, not a published release. The actual
Samsung Galaxy A15 performance is not yet measured. The 30 FPS goal remains
open. Exact pixels do not prove GPU performance on the handset.
