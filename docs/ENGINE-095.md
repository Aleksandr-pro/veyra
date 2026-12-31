# VEYRA 0.9.5 · Exact Frame Engine

Base: 0.9.4 / `6aea762d19b955facbc3b8753b97536639cfbf4a`.

## Contract

This is an engine-only update. No assets, shaders, material values, lighting, texture resolutions, mipmaps, LOD distances, terrain, road graphs, vehicle physics, interface, audio, or weather parameters changed. The old 0.9.4 release remains available. Capture experiments that changed even a small number of pixels were discarded; the final shader sources are byte-identical to 0.9.4.

## Rust render architecture

- **Ordered draw batching**: collect existing visible index ranges, group only consecutive commands with the same shader and index page, and submit up to 64 ranges per native draw call when the active GLES driver advertises `GL_EXT_multi_draw_arrays` and provides its entry point. There is no primitive sorting or geometry loss. The core GLES route executes the same individual indexed ranges if this extension is missing. WebGL retains its core route. [Khronos specification](https://registry.khronos.org/OpenGL/extensions/EXT/EXT_multi_draw_arrays.txt).
- **Two-level lossless world visibility**: large original spatial chunks have bounded, ordered index subranges of at most 256 triangles. Use the fine ranges only on drivers with multi-draw support; core GLES keeps the old coarse batches and avoids allocating extra metadata. Refine only when the coarse box intersects a frustum or reflection plane; reject only wholly outside subranges. All vertices, indices, provoking vertices, material flags, LOD rules and original submission order stay intact. Shadow/light and reflected cameras have independent visibility.
- **Plane masks and nearby reflection queries**: inherit satisfied frustum planes down the BVH. Road and sea reflection eligibility traverses only potentially intersecting nearby branches, rather than scanning the full map. Leaf-level tests are unchanged.
- **Driver state coalescing**: per EGL context and render thread, skip bit-identical redundant uniform writes, program/VAO/texture bindings and blend/depth state changes. Uniform arrays preserve count and bits. Reinitialize the cache on each renderer/context creation. No external WebGL state is assumed.
- **Lossless compact index buffers** for static car parts and sea mesh pages. Exact original floating-point positions and packed normals/colors stay unchanged.
- **City streaming**: construct opaque/glass index streams and ordered bounds directly from source triangles instead of copying an entire expanded mesh twice. A bounded 6 MiB, 24-entry exact CPU mesh LRU reuses recent near/mid-detail tiles across transitions. The existing background preparation and synchronous correctness fallback remain. Far tiers are not kept in the LRU.
- **City draw preparation**: reusable traffic/parking/contact/shadow scratch arrays, deterministic spatial lookup for static parked cars and stack-backed occlusion masks. When the multi-draw extension is available, no need to submit small, fully rejected gaps between visible city ranges just to save draw calls.
- **No frame-quality shortcuts**: no new resolution scaling, draw-distance reduction, dynamic LOD change, texture compression, shadow cadence change or disabled effects.

## Validation

The native regression script `tools/engine_regression.py` runs the same EGL capture modes at 1440×720 on each version. It compares the full RGB framebuffer byte-for-byte, records submitted triangles, frame durations, draw calls and driver requests. `--fallback` also runs the candidate with its multi-draw path explicitly disabled on Linux. The existing moving-camera and city-streaming stress scenarios remain available in `examples/capture.rs` (`perf-sweep`, `meridian-sweep`).

CPU software EGL timings include Mesa software rasterization, not a mobile GPU. Fewer API calls and invisible triangles are direct observations, not a guarantee of a particular physical Android FPS. Real-device thermal behavior and frame pacing still require an Android measurement.

[Machine-readable checksums and timings](engine-095-measurements.json).

## Verified native control frames

All 12 RGB images (1,036,800 pixels each) match the original 0.9.4 frame exactly. Forced extension-off fallback also matches on winter-road and meridian-street-rain. First-frame counts include the initial shadow/reflection passes and HUD.

| Scene | Draw calls 0.9.4 → 0.9.5 | Submitted triangles 0.9.4 → 0.9.5 | Image |
|---|---:|---:|---|
| start | 140 → 44 | 322,667 → 316,530 | exact |
| wetpad | 236 → 106 | 360,378 → 350,618 | exact |
| taiga-quarry-ultra | 167 → 60 | 445,353 → 425,611 | exact |
| winter-road | 759 → 50 | 534,564 → 498,110 | exact |
| winter-forest-ultra | 265 → 34 | 253,571 → 242,098 | exact |
| mygarage-glass-north | 163 → 72 | 724,045 → 681,241 | exact |
| drivecabin | 152 → 41 | 332,056 → 329,206 | exact |
| meridian-street-detail | 226 → 121 | 256,248 → 254,586 | exact |
| meridian-street-night | 226 → 123 | 286,468 → 284,472 | exact |
| meridian-street-rain | 261 → 153 | 428,498 → 425,938 | exact |
| meridian-restaurant-lumen-parking | 130 → 65 | 332,788 → 331,181 | exact |
| harbor-marina | 91 → 37 | 235,645 → 234,246 | exact |

- 159 Rust tests passed. The global base world still contains 12,585,603 source vertices and 4,315,631 unique vertices. The 35,302 micro-ranges cover their original spans exactly and use about 2.26 MB of CPU metadata. Static car/sea indices save 1,435,518 GPU buffer bytes.
- Direct city mesh preparation: 27 representative tiers, expanded-copy/index route 44.88 ms, streamed route 39.44 ms (about 12% less CPU preparation time on this run), avoids up to 5,929,980 temporary expanded-mesh bytes per tested sector. Exact indices, positions, normals, colors and bounds verified against the former route. LRU is separately capped.

## Paired steady EGL measurements (24 finished frames per scene)

| Scene | Mean ms old → new | p95 ms old → new | Triangles/frame old → new | Draw calls/frame old → new |
|---|---:|---:|---:|---:|
| winter-road | 197.4 → 200.1 | 243.1 → 241.4 | 461,801 → 437,122 | 718 → 43 |
| taiga-quarry-ultra | 197.2 → 201.8 | 214.6 → 228.4 | 445,353 → 425,611 | 167 → 60 |
| meridian-street-rain | 111.6 → 111.2 | 133.6 → 118.9 | 351,052 → 349,000 | 210 → 143 |
| start | 187.9 → 163.2 | 223.4 → 187.0 | 293,348 → 288,110 | 122 → 33 |

The start view improves about 13% in mean software frame time; the other mean measurements are approximately flat (within about 2.4%). Rain p95 improves about 11%. These are not phone FPS; the largest direct win is CPU/driver call count and reduced invisible geometry. On the winter road the candidate submits 43 draw calls instead of 718, while processing 437,122 rather than 461,801 triangles per steady frame. Steady uniform writes drop from 116 requested to 18 actually submitted in this view; the software benchmark does not model Android vendor driver overhead.

## Driving stress checks

- 48-frame 360° camera sweep during dry/wet movement near the quarry: p95 296.5 → 278.8 ms; submitted triangle range 417,404–721,342 → 396,600–693,242; identical final physical position (1480.6354, 201.34103); no GLES errors.
- 30-frame drive through Meridian detail changes, weather and all three quality profiles: p95 193.88 → 153.12 ms (21% lower in this software test); peak triangles 562,127 → 558,338; identical final physical position (106.03787, −2058.2163), same 16,696,402 resident city GPU bytes; no GLES errors. Median time was 126.83 → 130.01 ms, so the benefit in this run is reduced long-frame spikes rather than a universal FPS gain.
