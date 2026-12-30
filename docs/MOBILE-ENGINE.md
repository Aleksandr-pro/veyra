# VEYRA 0.6.4 Preview · Mobile Visibility Engine

## Scope

This is an optimization of the native Rust / OpenGL ES 3 renderer, not an art downgrade or another engine migration. All game assets (including the original texture JPEG bytes and dimensions), GLSL source, geometry generation, map, physics, camera, controls, lighting profiles and visual effects remain the same as 0.6.3. Existing Eco/Balance/Ultra resolution, adaptive scaling and LOD thresholds are unchanged. Based on the [Android CPU/GPU guidance](https://developer.android.com/games/optimize/optimization-tips) and [Arm guidance for application-side geometry rejection](https://developer.arm.com/community/arm-community-blogs/b/mobile-graphics-and-gaming-blog/posts/accelerating-mali-gpu-analysis-using-arm-mobile-studio).

## Engine changes

- **Hierarchical frustum culling:** `visibility.rs` extracts all six clip planes from the actual matrix and classifies conservative bounding boxes; a balanced BVH rejects whole groups before visiting tiles. Large 64 m tiles are divided into smaller spatial batches with complete padded bounds, tested independently. Visible contiguous batches merge into one draw. Parent distance/LOD decisions are preserved. Each reflection camera uses its own projection and each shadow pass uses the light's frustum, not the player's view. Wet-reflection batches consisting entirely of shader-discarded ground, or wholly outside the reflection clip plane, are skipped. Water and animated vegetation are padded for displacement; vehicle parts use their actual transformed bounds. No simplistic “behind the player” check that would hide needed shadows, mirrors or off-screen occluders.
- **Lossless indexed geometry:** `indexed.rs` deduplicates vertices by all 20 original bytes (including positions, normals, color and material). Triangle index count stays exactly the same. Native GLES3 core `glDrawElements` enables vertex reuse and reduces GPU memory traffic. Static car, cockpit, wheels and water are indexed too; the sea mesh is partitioned, frustum culled and batched. No model simplification or texture compression was introduced.
- **Texture staging and CPU work:** original photo maps are decoded/uploaded one layer at a time with `glTexSubImage3D`, retaining the same RGB8 texels, mip chain and filtering. For the 11-layer 768² array, peak decoded staging payload shrinks from 19.46 MB to 1.77 MB. Cached shader uniform locations avoid repeated driver queries. Grass patches use a local spatial grid, exact view tests and stable submission order. Unused offscreen depth attachments are invalidated after their last consumer, so tile-based mobile GPUs can avoid storing them. GLES programs for homogeneous opaque terrain and solid shadow depth compile the same material logic without unrelated surface branches; mixed tiles retain the original shader so program changes are bounded.
- **Reflection work:** only render locally reflected road if a potentially visible road material can sample the mirror within the original 49 m fade distance; do not update the sea reflection if no visible water chunk can sample it within 410 m. These bounds are conservative. Reflection quality and parameters are unchanged.
- The BVH scales visibility with the spatially relevant portion of the world. Geometry remains resident in compact GPU buffers to avoid disk/asset-load hitching during rapid camera rotation. This is not yet an out-of-core infinite-world loader.

## Measured desktop software EGL rendering (not phone FPS)

Same camera, same 1040×720 output, same scene and preset, fixed frame delta of zero, 12 synchronized steady frames per scene. Original 0.6.3 executable compared with 0.6.4. Initial-frame triangle counts include the existing reflection/shadow passes, while the timings are steady frame averages. No concurrent compilation during the six final timed scenes.

| Scene | 0.6.3 ms | 0.6.4 ms | 0.6.3 triangles | 0.6.4 triangles |
|---|---:|---:|---:|---:|
| Quarry Eco | 172.4 | 95.1 | 377454 | 217584 |
| Quarry Ultra | 238.9 | 159.5 | 682290 | 402696 |
| Forest | 266.8 | 169.3 | 536749 | 332124 |
| Wet quarry | 328.1 | 182.0 | 813358 | 464297 |
| Initial town | 212.4 | 141.0 | 413222 | 255087 |
| Bridge | 150.9 | 97.0 | 500330 | 387858 |

These indicate 33–45% shorter measured frame times under this software workload and 22–43% fewer submitted triangles depending on the view. Actual GPU driver behavior, thermal state, frame pacing and device FPS vary; not a promise of 60 FPS on a particular Android device.

The world has 7,707,879 original non-indexed vertex references. Exactly 2,887,539 distinct vertices and 7,707,879 indices reproduce those triangles. Static map GPU payload falls from 154,157,580 bytes to 88,582,296 bytes (42.5% smaller), excluding texture and other buffers. 7,653 conservative chunks; the BVH rejects hundreds to thousands of whole tile candidates across render passes.

## Visual regression and validation

104 automated Rust tests passed, including full-world index preservation, exact reconstruction of source vertex bytes and triangles, mirrored/light frustum and vehicle bound tests and a large synthetic BVH query. All original physics, wet/dry quarry traversals and garage scenarios still pass. A 48-frame real moving 360° camera sweep exercised dry and wet rendering with no GL errors and 89,500 BVH-rejected tile candidates across passes.

Nine paired screenshots with exactly the same prior-version positioning: quarry Eco, quarry Ultra, wet quarry and garage glazing were pixel-for-pixel identical. Town, forest, cockpit, lateral orbit and bridge were at least 99.9846% pixel-identical; the largest discrepancy was 27 pixels (out of 748,800) having any channel differ by more than 6/255 on the bridge. Minor raster-order differences on intersecting edges remain possible with indexed spatial batches; no texture, asset, terrain, effect or quality profile was reduced. Sky/water, wet and garage reflections remained in the scene. See the captured benchmarks and tests in `examples/capture.rs`.

## Release

[Download VEYRA 0.6.4 Preview APK](https://github.com/Aleksandr-pro/veyra/releases/download/veyra-v0.6.4-preview/VEYRA-0.6.4-preview-arm64.apk). Separately installable Android ARM64 package `kz.veyra.drive.preview.v064`; APK signature, archive integrity and 16 KiB ELF alignment verified. The exact signed file is preserved as two repository blobs and a SHA-256 manifest; the GitHub release reassembles/verifies it before publication. Physical Android play-testing and measured handset FPS remain pending.
