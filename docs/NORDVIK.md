# VEYRA 0.7.0 Preview — Nordvik / Eternal Winter

## World expansion
The existing Costa Luce, Berezovka and Taiga coordinates remain intact. Nordvik is a separate southeastern sector, approximately 1.0 × 0.9 km of playable land. Its road graph has a 1,569 m engineered four-lane curved crossing with variable width / grade, steel guardrails, twin cable-stayed structures, piers, lamps and real contact barriers. The winter road network adds approximately 6,087 m of connected routes; a fast-travel pin, snowy forest roads, ridge loop, lake access and frozen lake drift area are available. Existing islands were not relocated. The bridge entrance modifies only its junction / abutment in the existing eastern Taiga.

## Winter tire model
Snow is NOT an overall reduction in car speed. Each wheel independently samples actual terrain, loose powder, packed snow, polished ice and partially exposed pavement. The same surface coefficients drive tire force, combined longitudinal/lateral slip, rolling resistance, ABS and TCS targets, progressive breakaway after peak grip, suspension sinkage, wheel marks, actual loaded-wheel powder/clump ejection and accumulated snow on lower body / tires. Sport respects the measured surface grip in its yaw target. Drift still allows intentional slides. Geometry and density vary in world coordinates. The snow tracks are temporary surface marks; no claim that the terrain is permanently deformable.

Calibration uses representative winter friction ranges in [FHWA winter-surface friction background](https://rosap.ntl.bts.gov/view/dot/32841/dot_32841_DS1.pdf#page=20), [Vehicle Traction Experiments on Snow and Ice, SAE 960652](https://saemobilus.sae.org/papers/vehicle-traction-experiments-snow-ice-960652), and [Measurement of Lateral Tire Performance on Winter Surfaces](https://trid.trb.org/View/825943). Actual tires, temperatures and friction vary significantly; these are game coefficients, not measurements of this modified Huracán.

Headless 40 km/h braking fixture (same mass, speed and brakes): dry asphalt 5.34 m, packed snow 14.68 m, loose snow 15.33 m, polished ice 69.27 m. Sport / intentional handbrake drift produce different responses on the same winter surface. An open-loop steering/reversal set and physical actual-map traversal prevent calibration by fake position or speed corrections.

## Graphics and mobile cost
Original game assets and quality presets are retained. Two CC0 photographed diffuse/normal snow sets use the existing GPU texture arrays; [attribution](../assets/winter/ATTRIBUTION.md). Ice gets a distinct fractured reflective crust, roads/shoulders share one continuous geometry and material field, conifer foliage has an irregular snow mask on overlapping branch silhouettes, and snow-covered object details are real meshes. A snowfall/whiteout climate fades in toward the new island; the existing weather switch becomes snowfall / blizzard while in Nordvik. Local ejected snow and ambient flakes are bounded (120 contact puffs and 112/280 ambient flakes before quality cap). No worldwide per-frame weather simulation and no frame-by-frame texture creation. Audio uses the original procedural sound system with road-contact crunch / scrape and gust noise.

Winter terrain has a separate heightfield instead of increasing the original dense height grid through the sea. New geometry is partitioned into BVH tiles; near terrain uses the exact 3 m contact mesh, far terrain retains shared boundary vertices and uses coarse interior triangles. The same snow texture sampling and lighting are used for both. Dedicated constant-material world shader and a BVH for the sea surface. Legacy summer shaders are preserved byte-for-byte and precompiled alongside winter shaders; region switching needs no compilation while driving. Ocean geometry adjacent to existing islands is retained, and only the new sea patch is subdivided; fully hidden interior water under Nordvik is omitted. No drop in existing texture resolution, asset triangles, or effects; original indexed geometry/culling is retained. The mobile Eco/Balance/Ultra and adaptive resolution profiles remain as before. Additional static assets take memory; hardware FPS depends on the device.

## Matched software EGL measurements, release source

Same 1040×720 scene, same camera/preset, synchronized steady 12-frame mean, software rendering. Not physical Android FPS.

| Existing scene | 0.6.5 ms/frame | 0.7.0 ms/frame |
|---|---:|---:|
| Start | 115.6 | 118.0 |
| Taiga forest | 125.0 | 139.0 |
| Quarry Ultra | 196.7 | 188.1 |

The original town frame was pixel-for-pixel identical (same 225,941 steady triangle submissions). Taiga forest spends about 11% more frame time in this measured condition; the quarry was about 4% faster. Some view-dependent distant sea/bridge draws are new. New island examples: forest 100.7 ms, storm 88.9 ms, bridge 92.0 ms, lake 62.2 ms, snow spray 68.8 ms under this software workload. No guarantee of handset frame rate.

Static geometry: 9,279,378 original vertex references, 3,508,693 distinct indexed vertices, 107,291,372 bytes of map buffers (previous 88,582,296 bytes). New forest 2,148 collision-backed trees. Route following drove the complete new bridge and winter outer circuit without impacts, max tracking deviation 1.93 m and 0.89 m respectively.

## Release
[Signed Android Preview APK](https://github.com/Aleksandr-pro/veyra/releases/download/veyra-v0.7.0-preview/VEYRA-0.7.0-preview-arm64.apk), Android 8+, ARM64, OpenGL ES 3.0. Version-specific package `kz.veyra.drive.preview.v070`; install alongside the earlier preview. [Previous version](https://github.com/Aleksandr-pro/veyra/releases/download/veyra-v0.6.5-preview/VEYRA-0.6.5-preview-arm64.apk). Physical handset performance and player handling feedback remain unverified.
