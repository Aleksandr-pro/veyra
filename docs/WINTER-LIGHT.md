# Nordvik 0.7.2 — winter material and lighting preview

This is an iterative visual improvement over 0.7.1, not a claim of photographic or AAA parity. The winter road and wheel/snow contact feedback have not been recalibrated.

## Renderer
- Winter-only depth-based ambient occlusion: reconstruct view-space positions from the existing scene depth, estimate a depth-continuous local normal, and use eight bounded horizon samples at half resolution (third resolution on Eco). The depth-aware resolve suppresses silhouette halos. The summer present shader is unchanged.
- A directional diffuse light with a winter sky-fill balance, contrast-preserving diffuse response, altered snow coverage for rendering only, separate color grade, sky photo from the CC0 Snow Field 2 (Pure Sky) HDRI, and stronger environment reflection on the vehicle. The vegetation understory retains green tones.
- A fourth snow scan (Poly Haven Snow 03) provides a granular clump normal/height/ambient-occlusion material. Height/roughness/AO are packed together at 512². The photo color is adapted for the roadside snow, rather than painting ordinary dirt across the whole road. New close-detail boughs and snow clumps use the existing range culling. Coarse perimeter tiles share the same subdivision vertices as adjacent fine tiles.
- The existing minimum ES 3.0 fragment texture-unit limit is preserved: the sky texture is bound to a 2D target only for the sky program, while terrain relief remains a 2D array. No new shader compilation during a drive; the summer shaders remain unchanged.

## Evidence
Actual EGL reference frame at 1200×832: source world vertices 12,350,775; 4,248,882 unique; indexed geometry GPU bytes 134,380,740; map chunks 11,862. These are software-rendered tests, not measurements on an Android handset. The existing 0.7.1 preview is independently installable. Physical-device FPS and scene realism must be evaluated on the handset. Further work includes realistic spruce assets and continuous natural plowed bank silhouettes.
