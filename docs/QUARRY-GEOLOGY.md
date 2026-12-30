# VEYRA 0.6.3 Preview · Quarry Geology

A localized redesign of the quarry, not a general map style change. Reference photos: [Sagrex Lemay limestone quarry](https://www.danfoss.com/en-in/service-and-support/case-stories/dds/back-channel-cooling-is-a-simple-and-efficient-solution-for-the-sagrex-lemay-quarry/), [Agrepor mining operation](https://www.cimpor.com/-/agrepor-1), [Carrière du Revoi](https://sites.ac-nancy-metz.fr/base-geol/fiche.php?dossier=012&p=3descrip). Distinct weathered and fractured cuts, steep faces, chalk-colored finely crushed aggregate, worked lanes and scree are the design references. No imagery from those sites is shipped.

## Local geometry and material work

- Three CC0 photographic scans (limestone gravel floor, rocks ground 01, quarry wall 02), each with color, OpenGL normal, roughness, true displacement and AO. Actual source URLs and hashes are documented in `assets/quarry/SOURCES.json`. These are separate textures rather than re-tinting the forest ground. The earlier fracture scan is sampled at a larger scale to preserve macro relief/color from a distance; normal-mapped strata, minor fracture planes, mineral dust, talus, irregular compacted wheel lanes and localized excavator crawler imprints use shared ground material shading with no coplanar decal geometry.
- The quarry uses a 1 m physical terrain grid, compared to 1.5 m previously, with three sharper, irregular terraced cuts and four original loose aggregate stockpiles built into the heightfield. Graded haul and floor route centers remain unchanged; terrain shoulders blend into the exposed rock. New deterministic mineral, scree and drainage fields govern loose material and moisture off-road, so traction, resistance and dust change locally. Heightfield is continuous, not permanent deformable-soil simulation.
- 82,540 triangles in angular quarry stones, partially embedded by sampling physical ground. Large stones have solid collision, small fragments are decorative and excluded from driving lanes. Excavator's footprint is lowered onto the ground and its approach scar is placed at its actual runtime coordinates. Existing buildings, car, controls, bridge and island route topology are retained.
- Separate tile LODs for the new quarry geometry: 190,692 triangles in near meshes and 33,376 in distant meshes, compared to rendering the fine quarry mesh at every range. The low variant retains the exact shared 1 m edge vertices where matching road or higher-detail tiles, and is not used for nearby physical contact. This is a mobile optimization, not a claim of measured phone FPS.

## Checks

97 automated tests passed, including new geometry, stockpile clearance, fragment placement, LOD pairing and existing driving regressions. After final refining of geology, normals and cliff shading, all 16 relevant terrain and Taiga tests passed again. The actual powered dry/wet quarry route tests finished with zero impacts; old road network 10.89 km is unchanged. Three matched 1440×720 scenes outside the quarry (old island spawn, village dirt road, forest road) are pixel-for-pixel identical to 0.6.2. Final captures were rendered by the actual OpenGL ES 3 software renderer: 11 scenes without a GL error, including 1040×720 Eco and Ultra. Eco submitted 377,454 scene triangles (148.2 ms/frame, three stationary synchronized software frames); Ultra 682,290 (198.2 ms/frame). These are desktop software-renderer observations, not device benchmarks. Android physical installation and FPS are not independently verified.

[Floor](quarry-geology-floor.jpg) · [Terraces](quarry-geology-rim.jpg) · [Stockpiles](quarry-geology-piles.jpg) · [Wet floor](quarry-geology-wet.jpg).

## Preview artifact

The Android ARM64 preview `kz.veyra.drive.preview.v063` installs separately from 0.6.2. Signature v2/v3, archive integrity and 16 KiB ELF alignment verified. The intact signed APK is [available directly from the GitHub prerelease](https://github.com/Aleksandr-pro/veyra/releases/download/veyra-v0.6.3-preview/VEYRA-0.6.3-preview-arm64.apk) and in chat. The repository preserves byte-identical split parts because its upload interface limits a single blob request; no texture fidelity was sacrificed to fit. To reconstruct from this repository on a computer:

```sh
cd releases/0.6.3
cat VEYRA-0.6.3-preview-arm64.apk.part-00 VEYRA-0.6.3-preview-arm64.apk.part-01 > VEYRA-0.6.3-preview-arm64.apk
sha256sum -c SHA256SUMS
```

To build from source instead, use the existing `VEYRA_SIDE_BY_SIDE=1 VEYRA_COMPRESSED_NATIVE=1 ./tools/android.sh` with the configured Android SDK/NDK and Rust toolchain; a different preview certificate is possible on other computers. Prior versions remain downloadable from their own branches.
