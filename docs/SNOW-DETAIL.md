# VEYRA 0.7.1 Preview — Nordvik Snow Detail

The supplied snowy-road reference was used as a visual target, not a composited backdrop. All output is real-time native GLES3 rendering of original game geometry. The original Huracán Black Panther model, Sport Grip physics and earlier world remain.

## Contact-aligned snow detail
- A separate sparse road-detail lattice stores 13,281 selected 3 m cells around winter routes. Each cell contains a shared 5×5 physical height patch at 0.75 m spacing. The same triangle interpolation is used by contact/suspension and near render mesh. Outside the selected cells the original 3 m terrain is retained. Fine-to-coarse edges interpolate the original edge, and adjacent fine cells have identical boundary samples.
- On the actual route distance field: accumulated parallel wheel grooves, road crown, discontinuous windrows and uneven plowed banks reach genuine contact height instead of flat stripes. Wheel-contact surface coefficients, ABS/TCS/AWD and drift modes retain the preceding winter calibration. Existing bridge and frozen lake contact are not reshaped. Actual tire tracks are temporary dynamic decals with passenger-tire tread detail, and displaced powder remains contact/load-driven.
- Close-range snow lumps and debris are embedded in the bank. Snow material blends the fresh and compacted scans with photographed trampled snow, displacement/roughness/AO, procedural direction-aligned passenger tire imprints with a neutral scan-derived microrelief and fine crystal normal detail. All prior scans and maps are retained.
- Snowy Forest HDRI by Adrian Kubasa, tonemapped from the 1K Radiance file to the mobile texture, drives broad diffuse car reflections, overcast sky and sea. The original summer panorama and precompiled summer shaders remain byte-identical. Fir silhouettes and branch snow distribution are refined. [CC0 attribution](../assets/winter/ATTRIBUTION.md).

## Rendering cost
Only near-road cells add high-detail triangles; close tiles use 0.75 m detail, middle tiles use the original 3 m geometry, distant tiles use the original coarse variant. Every tile boundary stitches shared vertices. Tiles without fine detail do not store a redundant middle mesh. The original warm water mesh is separated from the winter extension so a warm camera does not submit distant winter ocean. Scene reflections fade at the actual snow-weather visibility limit; distant water in a whiteout does not require a second scene render. Existing quality settings, frustum/BVH culling, original materials and physics remain in place. More detailed geometry takes additional static memory; physical handset FPS cannot be guaranteed from software EGL.

## Checks
Actual road and shoulder samples demonstrate physical, rather than merely painted, grooves (67 sample depressions >11 mm) and banks (84 samples >90 mm). The full crossing and wet winter circuit remain drivable with no impacts in the regression driver. The fixed 40 km/h braking fixture remains 5.34 m asphalt, 14.68 m packed snow, 15.33 m loose snow, 69.27 m ice. Test and preview build target ARM64, Android 8+, GLES3.

## Measured software EGL comparison
Matched 1040×720 scenes, 10 synchronized steady frames each, software renderer. Not a claim about phone FPS.

| Scene | 0.7.0 mean frame | 0.7.1 mean frame | 0.7.0 triangles | 0.7.1 triangles |
|---|---:|---:|---:|---:|
| Taiga forest (summer) | 125.4 ms | 133.9 ms | 270,238 | 250,474 |
| Nordvik forest | 70.6 ms | 87.1 ms | 166,557 | 208,440 |
| Nordvik blizzard | 87.0 ms | 90.2 ms | 225,893 | 237,557 |

The blizzard's steady draw count fell from 470 to 262 despite added physical snow relief. Original warm scene water triangles are back to 20,830 vs the earlier 40,594. Frame time varies; fine winter geometry is heavier in the forest. Whole-map indexed geometry ~125.2 MB (previous ~107.3 MB); original textures, summer geometry and quality profiles preserved. Android performance still needs real handset testing.

[Download separate VEYRA 0.7.1 Preview APK](https://github.com/Aleksandr-pro/veyra/releases/download/veyra-v0.7.1-preview/VEYRA-0.7.1-preview-arm64.apk). Previous version remains installable alongside it. Physical-device performance and appearance are not independently verified.
