# VEYRA 0.9.19 — material fidelity

Based on the owner-approved visual test source
`18d00a182bce7476c1c9de577b974fb688a47ff9`.
This release includes only the completed, approved material batches.

- Meridian cast concrete, facade cladding, dark stone tile, park grass and
  paving: replacement source colors and normal maps. Removed arbitrary
  color multipliers on the changed materials, retaining normal lighting.
- Gravel roads, weathered wood, painted wood, grass with soil and farm
  furrows updated. The prior painted-wood palette is retained with the new
  scan; brick materials are unchanged.
- Two separately sampled rock scans: weathered/lichen and exposed rock.
  Derived height/AO is integrated from the supplied normal gradients,
  bounded parallax is limited to near views, and the terrain meshes remain
  unchanged. Actual material transitions are world-space.
- Grass with soil has stronger contribution of the actual photo scan in
  designated grassy ground. No blanket tint or global lighting change.
- 96 authored material layers (up from 92); the full quality-gated ASTC
  bank is rebuilt for this exact source. 94 accepted layers must not
  duplicate source JPEGs inside the APK; two existing rejected materials
  retain their original JPEG fallback.

Geometry, physics, existing vehicle models, sound, update package and
permanent signing are unchanged. Software-rendered native Vulkan and GLES
checks are not physical Galaxy A15 performance measurements.
