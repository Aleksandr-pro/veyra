# VEYRA: Galaxy A15 regression investigation (not a release)

**Release gate: CLOSED.** Target: sustained 30 real presented frames/s on
Galaxy A15 hardware, without reducing the original texture resolution,
materials, geometry, lights, reflections, LOD ranges or internal resolution.
No APK published by this branch. Observed regression report: approximately 7–9 FPS in both
Balance and Ultra; actual device traces not yet collected.
A computer running software GLES is not a proxy for this phone's Mali GPU.

## Reproduced code issues
- 0.9.6's load governor could repeatedly shrink scene resolution to 0.68
  and change the city LOD distance calculation. 0.9.7 deliberately stopped
  that hidden quality reduction on Android. At the extremes, the same preset
  may shade 1/(0.68²) = 2.16 times as many internal pixels. Do not restore the
  quality reduction to conceal the problem.
- 0.9.7's 30 Hz clock required a Choreographer pulse (or a 4 ms watchdog)
  even after the rendering deadline was due. EGL already synchronizes swap.
  Remove the additional wait on overdue frames and test missed pulses/stalls.
- Old native capture recipes attempted to activate the quality switch using
  coordinates that predated the current pause menu. Named “Ultra” captures
  could still use Balance. The capture harness now selects quality via the
  actual settings API and logs/asserts the preset and real target dimensions.
- The previous physical release checker omitted a mandatory spawn scenario
  and checked resolution consistency rather than full expected dimensions.
  Both now fail closed, and slow >350ms frame intervals count in HUD telemetry.

## Engine changes under investigation
1. **Default fixes:** deadline-driven cadence; accurate frame interval count;
   optional nonblocking disjoint GPU timer queries with bounded ring,
   availability polling, unsupported-driver fallback, and sparse sampling.
   When the user enables statistics, the overlay distinguishes GPU work, CPU submit, swap wait
   and render dimensions when running on Android. No synchronous GPU waits.
2. **Experimental material-major world stream** (`material-streams`):
   retain all 12,585,603 original indexed triangle vertices and the original
   per-tile ranges, LOD selection, texture and shader asset files. Repack exact
   index buffers into material-major pages and compile only the relevant
   material branches for large terrain, asphalt, paint, rock, plain surfaces,
   vegetation and opaque architecture. Static material vertex programs skip
   impossible animation paths. Original triangle multiset checksums verify
   the exact positions, normals, material IDs and winding.
3. **Experimental front-to-back bands** (`front-to-back`):
   draw foreground asphalt/paint before expensive underlying terrain, group
   by program and coarse depth band to limit driver switches. Hidden pixels
   can fail depth before material shading. **Color order is not bit-identical**
   at some equal-depth/overlapping edges; no publication until full visual
   gate passes. Balance dry variants (`dry-material-fast`) only fold known
   uniform branches; no lower material precision or shader texture filtering.
4. **Experimental exact road prepass** (`road-depth-prepass`):
   depth-only draw of actual visible opaque road triangles, then original
   color draws in original order. No arbitrary proxy, no discarded geometry.
   In the isolated 0.9.7 reference experiment this kept both spawn captures
   pixel-identical (Balance 258.6→221.5ms; Ultra 451.6→300.6ms).
   Runs independently of material sorting.
5. **Rejected old-world convex occlusion:** tested real opaque planar quads
   as conservative five-plane volumes. Removed approximately 4,900 submitted triangles per frame at
   spawn, with exact relative pixels, but software frame time worsened from
   174.5ms to 205.2ms; not retained in production candidate.


All experimental paths are **off by default**. Run combinations in a
dedicated test branch; do not use a public stable release as the experiment.
No texture files, meshes, physics, map placement, game audio or lighting
assets are edited.

## Methodology
- Native Linux EGL with llvmpipe, same 2340x1080 display surface, verified
  Balance 1755x810 / Ultra 2340x1080 scene resolution, alternating reference
  and candidate. Actual present timestamps on A15 are still required.
- Compare all RGB bytes and record exact parity and difference counts; visual
  differences are blockers for the existing exact release gate.
- Separately profile simulation: host 4 physics steps at spawn p95 0.0243ms,
  quarry 0.0879ms, city 0.0262ms (not target GPU/CPU measurements).
- Test with GL_EXT_multi_draw_arrays disabled, since driver availability and
  cost differ across mobile devices.
- Rejected trials: full opaque depth prepass (no spawn speedup); dry region
  variant alone (no stable speedup); exact GPU-generated soil hash lattice
  (slower software shader despite near-identical pixels); coarse terrain
  depth grid (no rejected triangles on spawn or quarry). Do not ship them.

## Device verification
Use actual target Galaxy A15 over ADB when possible; Samsung GPUWatch can
provide immediate CPU/GPU/actual FPS if supported on the target device.
No reduction of existing graphics quality is authorized. Record actual
device model/SoC, quality and resolution, GPU/CPU/swap and thermal behavior.
The Android gate needs two sustained tests each at spawn, city clear/rain/night,
forest, quarry, winter, bridge, garage, plus 20-min heat soak. It requires
>=29.7 actual present FPS, <=1% >40ms intervals, p99 <=40ms, and exact Ultra
resolution. Do not infer 30 FPS from an EGL software benchmark.

## Recorded software results (12/31, fixed resolution)

| Scene | Baseline ms | Material candidate ms | Reduction | Different pixels |
|---|---:|---:|---:|---:|
| Spawn Balance | 269.6 | 122.5 | 54.6% | 514 |
| Spawn Ultra | 388.1 | 167.9 | 56.7% | 663 |
| Wet pad Ultra | 459.2 | 310.8 | 32.3% | 255 |
| Quarry Ultra | 539.4 | 423.1 | 21.6% | 98 |
| Winter forest Ultra | 384.4 | 324.1 | 15.7% | 40 |
| City rain Ultra (first) | 260.5 | 283.6 | -8.9% | 0 |
| City rain Ultra (repeat) | 297.5 | 288.6 | 3.0% | 0 |

The city result is variable, not a demonstrated gain. With multidraw disabled,
spawn Ultra was 422.1→170.2ms on software, despite more individual draws.
That is not a mobile driver benchmark. 181 Rust tests passed on the
material candidate before final diagnostic/gate additions; rerun the current
source prior to any publication. Seven physical gate unit tests passed.
All A/B evidence remains software-only and publication is blocked.

Final local validation: 181 Rust tests passed with material-major, dry and
front-to-back features; five cadence tests and the complete 4,195,201-triangle
world/road prepass checksum test passed in the separate road-prepass build.
Seven Python release gate tests passed, ARM64 Android type check passed.
All original `assets/` and `shaders/` files matched the 0.9.7 source.
Physical target device traces are missing; the gate still rejects publication.
