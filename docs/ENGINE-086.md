# VEYRA 0.8.6 — lossless geometry and streaming

This preview builds on 0.8.5. The visual target is deliberately unchanged:
all original textures, texture sizes and filters, shaders, lighting, shadows,
reflection resolution, source models, world layouts, particles, physics and
graphics settings remain the same. No dynamic reduction of the original
quality policy, additional distance cutoffs or mesh decimation was introduced.

## World geometry

The legacy indexed terrain exceeded 65,536 vertices, so it previously used
32-bit indices throughout. The renderer now uses 67 compact index pages
sharing one original vertex buffer and one element buffer. Each page binds
attributes at its original vertex offset (core OpenGL ES 3.0, no extensions).
Each ordered draw interval is split only where needed at an index page
boundary. Local index pages are uploaded with a reusable staging buffer, avoiding a full-world conversion copy. A 32-bit fallback is retained for a triangle whose index span
cannot fit. Original position, normal, color, material and triangle winding
are identical. Static world geometry buffer allocation: 134,232,892 →
109,563,046 bytes (-18.4%, 24,669,846 bytes saved). This is geometry
storage, not total application RAM or texture memory.

## Meridian

* City sectors and all shared traffic vehicle models now use exact
  indexed geometry; 16-bit indices whenever possible, 32-bit fallback.
  Position bits, packed normals, facade UV/seed, material IDs and original
  index/triangle order are kept. Transparent glass remains a separate
  ordered late pass with its original blending.
* Ordered spatial ranges within a sector have conservative bounds over
  every triangle vertex, not a point or center. Adjacent visible ranges
  merge into a single indexed draw, including small intervening clipped gaps to limit driver overhead; camera, reflected views and shadow
  map each have their own frustum. The wet reflection pass additionally
  rejects ranges completely below its unchanged clipping plane.
* Bounded native CPU preparation thread speculatively prepares the next
  likely detail tiers near a moving camera. Only exact ready geometry is
  uploaded on the GL thread. The original synchronous fallback remains
  available on a teleport or cache miss; the original LOD thresholds,
  three-update budget, and shadow refresh rule are preserved. At most
  three requests outstanding and six prepared cache entries in normal
  operation. Browser fallback retains synchronous preparation.
* All city and old-world shader and asset files are byte-for-byte
  unchanged. The optional WebGL host also supports indexed instancing.

## Verification

Run `cargo test --locked --release -- --test-threads=2 --nocapture`. The
new tests verify lossless index page reconstruction, city geometry and
transparent order, conservative visible-range selection and the native
prefetch worker. The existing game and physics tests remain.

The reproducible `tools/compare_engine.py` runs the original and candidate
capture executable at the same settings, checks exact PPM equality and
reports submitted triangles, draw calls, geometry allocation and software
frame times. Run it on an otherwise idle machine. Software EGL is useful
for regression checks but is not a measurement of physical Android GPU FPS.

The preview installs separately from 0.8.5; the previous release stays
available. Teleports / cold shader compilation may still stall; actual
phone performance and thermal behavior require a real device run.

Representative 1040×520 steady camera measurements (submitted triangles
per frame, not original geometry count):

| Scene | 0.8.5 | 0.8.6 |
|---|---:|---:|
| Meridian day | 301,482 | 203,343 |
| Street detail | 255,770 | 190,715 |
| Architecture rain | 418,879 | 320,103 |
| Facade close | 344,810 | 250,179 |

Resident city geometry in day/street: 19,281,180 → 13,471,070 bytes.
At architecture rain/night: 13,730,820 → 8,842,470 bytes. These figures
exclude texture allocation and say nothing about the frame rate of a phone.
