# VEYRA Engine: 30 Hz fixed-detail development gate
**Not a release.** Stable 0.9.6 (6eff6bce874939dde5673db4ca4f2321ff19df8b) remains the comparison and rollback reference. This change continues engine/streaming-30 at 49e985277b18e26eab7dd5acf3e25e7fb3471ae7. No new APK or release is published.

## Fixed-quality architecture
- Keep the selected quality/resolution/LOD policy on Android; never quietly lower detail to hit the number.
- Source-identified immutable sector archive: 209 sectors × 3 exact LODs, lossless float-bit XOR/byte-shuffled coordinates, exact normal/color streams, zig-zag index deltas, independent bounded zlib chunks. Build fails if stale. No vertex quantization or source texture changes. Missing archives use procedural generation. Optional build flag: VEYRA_COMPILED_CITY=1.
- GPU residency is distinct from visible LOD. Prewarm along the actual approach, then stage upcoming active-sector transitions in a second bounded slot; promote existing correct VAOs rather than upload during the critical transition. A 12 MiB cap, one optional upload per frame, 28 ms prior frame headroom, nearest-first scheduling and deferred retirement limit additional pressure. Original LOD/visibility decisions and physics remain unchanged. Teleports may still be more expensive than steady driving.
- Conservative sub-range occlusion uses actual opaque facade convex volumes, preserving ordered draw ranges. Never apply camera occlusion to shadow, mirror or transparent passes.
- Restore the AO target attachment from 0.9.6. A previously attempted color-only framebuffer changed actual output even though depth testing was disabled; strict RGB regression caught it.
- Optional opaque early-depth program variants (opaque-early-z Cargo feature) remove only unreachable discard paths. The variants passed static RGB checks, but increase driver calls on some views and are **disabled by default** pending target GPU evidence.
- Android frame rate hint and ADPF session are optional and resolved at runtime. OS thermal policy governs frequency. CPU work reports exclude presentation wait. No API level upgrade required.

## Measurements and interpretation
Native software EGL is not a physical Android GPU. On a fixed 3 km sampling route (1200 steps at 2.5 m/step, 8 ms between submissions, equivalent to 270 km/h @30Hz):
| Metro stream / upload only | 0.9.6 | new candidate |
|---|---:|---:|
| First city activation | 7.319 ms | 0.126 ms |
| p95 on LOD-change frames | 2.742 ms | 2.159 ms |
| maximum | 49.936 ms | 14.651 ms |
| total stream time | 387.371 ms | 278.615 ms |

The 353 visible tier transitions, exact ordered route digest abd869ed49cad936 and 21,108,702 bytes of visible city GPU meshes matched. 42 approach preuploads, 396 active preuploads, and 384 promotions. Staging adds bounded temporary GPU residency; software timing depends on host load.
Compiled archive 27,057,435 bytes, exact all 627 entries verified against generator; previous codec test on same geometry live preparation 894 ms vs decoding 441 ms (CPU preparation only). No addition to the released APK yet. The first 14 fixed-resolution AO-corrected variant controls matched RGB bitwise; the experimental opaque shader is kept disabled until measured on-device.

## Build and physical release gate
1. Build the candidate internally with compiled sectors and exact version/signature provenance. No preview release publication.
2. Native comparison: `tools/engine_regression.py` at identical resolution, exact hashes only; test fallback without multi-draw, moving weather/camera sweeps, all Rust tests, ARM64 compile, then real APK build/signature.
3. Actual hardware, Ultra quality (2) and scale 1.0: two runs each of city rain/night/clear, forest, winter, quarry, bridge, garage; at least two minutes each, plus a 20-minute heat soak and final five minute check. Example: `python tools/android_frame_gate.py --scenario city-rain --seconds 180 --quality 2 --out rain-1.json`. SurfaceFlinger actual present timestamps, not engine FPS display, are the measurement. 29.7–30.6 FPS with no more than 1% inter-present intervals exceeding 40 ms; p99 at most 40 ms; exact visual quality logs and APK SHA required. If data are unavailable or any requirement fails, the release stays blocked.
4. Aggregate: `python tools/verify_release_gate.py --reports *.json --visual results/visual.json --apk-sha256 SHA --model "EXACT DEVICE MODEL"`. Must pass; a physical device is mandatory. No emulator or software EGL substitute.
5. Only after real device acceptance and exact candidate provenance update the official stable selector. Current release signing and update channel remain untouched.

**Current status:** physical target model and device trace not yet available. Unlimited arbitrary workloads cannot be guaranteed on finite phone hardware. This gate tests sustained real presentation under representative worst-case routes without reducing graphics.

## Additional verification
- 179 Rust tests passed with compiled archive; 6 release-gate script tests passed.
- Exact 1440×720 RGB comparison against 0.9.6: all 14 control scenes; 78 moving checks (48 rotating forest/wet frames plus 30 city clear/rain/profile-change frames) matched RGBA digests. Core GLES fallback (multi-draw disabled) matched its fast-path RGB for four tested scenes.
- A separate repeated residency probe with teleports and profile changes recorded 0.063 ms activation, 0.505 ms transition p95, 7.204 ms maximum and 154.895 ms total. All 353 visible-tier changes and the route digest matched. Host timing varies; these are not the total frame time or Android FPS.
- Native completed-frame timings varied across scenes; city moving p95 was worse during a run with unconditional prewarming, so optional staging now obeys previous completed-frame budget in both the Android presenter and native moving probe. No claim of universal speed improvement; physical target gating remains mandatory.

Final candidate (35cc0d0) rechecked after the headroom policy: 179/179 Rust tests; all 14 static RGB controls and all 78 moving RGBA digests exact. The real NDK r27d ARM64 native **release profile** linked successfully; all ELF load segments are 16 KiB aligned. Internal QA packaging passed ZIP, v2/v3 signature and 16 KiB alignment checks, but no APK was published or delivered and no production signing key was used. The actual phone was not available; the release gate remains closed. See `engine-30fps-measurements.json` for machine-readable local evidence.

### Release exception (31 December 2026)
After being explicitly informed that real-device 30 FPS was not yet measured, the project owner requested the finished stable release. Version 0.9.7 therefore includes the tested engine candidate, with the compiled-sector archive enabled and verified at package build time. The physical 30 FPS target is still unverified; this release is **not** evidence that the target has been achieved. Future performance qualification still requires the physical gate above.
