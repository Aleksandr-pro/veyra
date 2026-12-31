# VEYRA 0.9.1 — Meridian Waterfront

Only the appearance of the existing Meridian coast is changed. No map
expansion, vehicle data, handling, traffic models, input, HUD, signing or
updater changes; no collision changes or new drivable access to scenery behind
the coast guard.

## Native assets
- Retaining walls with corrected sea-facing normals, separate coping and
  expansion joints; the industrial quay uses the existing scanned concrete
  with filtered slab joints, rain streaks, wet tidal staining and salt wear.
- Concrete vehicle barrier still follows the exact original collision line.
  Galvanised support plates, metal stanchions, two handrails and reflective
  markers have three geometry tiers.
- The straight deep berths carry flared cast-metal T-head bollards with
  separate anchors, rubber energy-absorbing fender bodies and chamfered replaceable
  face panels, yellow edge paint and open-rung water-access ladders.
- The existing marina site footprints and yacht positions are preserved.
  Floating docks have timber board shading, protected perimeter edge, pile
  collars, inclined steel gangway with handrail, junction plates, cleats,
  service pedestals, ladders, and drooping mooring lines between dock and yacht.
- New material IDs 190–194 sample the existing CC0 arrays. No extra GPU texture
  allocation, asset download, or changes to other shader material conditions
  except allowing existing crane lights to affect the new quay surfaces.

## Performance / QA
Geometry remains in the native indexed sector streamer, with independent LOD
geometry, frustum filtering, shadow/mirror clipping and existing streaming
budgets. The unit fixture comprising one 64 m berth, guard and marina emits
1,404 / 8,964 / 21,654 source vertices for far / medium / near respectively.
Unit tests check finite, non-degenerate normals and bounded height, tier
complexity, and correct seaward wall normals. The actual continuous route
barriers are unchanged.
Capture poses starting with `harbor-` are native EGL inspection views placed
on the visual deck or water; they are not gameplay travel pins and do not
change the physics/collision model. `harbor-road` is a normal road view.

See [asset attribution](../assets/meridian/ATTRIBUTION.md).
