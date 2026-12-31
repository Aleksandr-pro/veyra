# Engine 2.0 — stage 7: Botanical

Opt-in native Rust/Vulkan vegetation rendering and art upgrade on top of
stage 6. The stable application is still the existing GLES build, with no
release, version bump, or changes to the physical world or collision layout.

## Vegetation
- Recognize only original foliage mesh cards (materials 32–35, 106). Preserve
  all original non-vegetation triangles. Bow broadleaf panels; replace pairs
  of intersecting conifer panels by three radial inclining branch fans with
  actual depth and varied silhouettes. Recompute all changed spatial bounds
  and indexed commands. Across the source map: 172,400 cards, including
  76,795 paired conifer fans; 191,210 additional triangles, not an unbounded
  per-frame mesh generator. Near-tier city leaf panels are bowed while
  medium and distant city tier assets stay original.
- Replace the woody half of the original 1024×512 mask atlas with
  premultiplied branching needles, fine twigs, leaf veins and the already
  licensed, bundled CC0 **Tree Small 02** scanned leaf imagery (Rico Cilliers /
  Poly Haven; attribution in assets/meridian/ATTRIBUTION.md). The original
  lower meadow atlas bytes and all existing texture dimensions/mips are
  unchanged. The upgraded fragment shaders use the existing bark scan and
  its normal/roughness channels (layer 12), local surface normals,
  occlusion and controlled transmitted sunlight. No new texture allocations.
- Opt-in generated shaders use exactly the existing world UBO and bindings.
  Vegetation sway remains anchored at the lower edge and responds to a
  shared wind clock; winter trees receive smaller motion. Existing moving
  tree-color sway and cached static canopy depth are approximate; unlike
  near grass, canopy depth is not animated every frame.

## Instanced meadow
Original world-rooted seed positions, slopes, species and heights are used.
16 m patch grid restricts candidate lookup; camera and light frusta are
evaluated independently. Two color draw calls maximum: fine alpha-tested
understory within the original 52 m Ultra range and twelve narrow curved
three-segment blades per nearby seed. Stable seed-specific 13–20 m range
staggering avoids simultaneous detail transitions. Roots remain fixed,
with wind gusts and vehicle footprint deformation in a shared vertex
shader. Terrain and vegetation receive the same merged static/dynamic
shadow map. Near blades actually cast depth in the existing dynamic shadow
overlay, including eligible off-camera blades. One additional depth draw;
the static cached texture is not invalidated by grass wind. A separate
light-visible instance buffer avoids camera-dependent disappearance of
grass cast shadows. Near grass shadows are limited to geometric blades,
not distant cards. Grass is currently main-view only (no ground grass
reflection pass, matching the original GLES meadow behavior).

No per-frame geometry construction or CPU render: 20-byte seed uploads
into fenced reusable instance buffers, shader-generated vertices, bounded
LOD and actual native Vulkan render passes. Two resident 4,096-seed initial
buffers use 163,840 bytes; grow only as needed, fail closed above 65,536
seeds per buffer. Distinct shadow and color uniform blocks share reflected
ABI; the shadow projection is the only matrix difference.

## Validation and scope
See engine2-botanical-evidence.json. Actual 960×540 Vulkan graphics with
real cars and source world, not generated concept art. The "previous"
artistic comparisons are **stage 6 Vulkan** (which did not yet draw
meadow instances), not the stable GLES release. City park and low meadow
views are close inspection cameras; other views use the real game
camera. A/B plant art, no-meadow, no-grass-shadow, fixed-view animation,
and exact repeat frames were measured. Vulkan validation and synchronization
checks were run using Mesa software Vulkan; timings there are not a
Samsung Galaxy A15 benchmark. The Android ARM64 lab library builds, but
a physical device and complete WSI gameplay integration are still
required before claiming FPS or publishing a stable release. Particles,
final HUD/postprocessing and full runtime integration remain next stages.
