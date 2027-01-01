# VEYRA — Meridian Transit experimental APK
This feature is independent of the stable game. Enable `meridian-transit`
(which includes `meridian-greenway`) for the separate test package. Stable
default features, version selectors and publishing workflows are unchanged.

## Transit operation
The three original city routes are numbered 07 (port/west), 12 (centre),
24 (east). Their route lengths are 3.360 km, 2.845 km and 3.393 km, and they
serve 4, 5 and 7 existing shelters respectively. Six buses run, two per
circuit. These are cyclic demonstration service patterns, not fixed real-life
city schedules. Each stop is obtained directly from the authored street
layout; the number plate on a served shelter is derived from the very same
stop list. Curves are sampled by cumulative metric distance. On approach to
a shelter the bus gradually pulls toward the curb, decelerates, stops at the
station position, waits 10 simulated seconds, opens and closes four real source door leaves, then continues; traffic signals share the same phase logic as cars.
Nearby vehicles and the player constrain speed, and a capsule matching the
body dimensions participates in player collision. Boarding/passenger AI and
a selectable transit map are not part of this test.

## Geometry and mobile budgets
The original third-party author model **Transit Bus | Two Service Doors
(variant)**, KurtisMedia, CC BY 4.0, is retrieved from the official
AllenAI Objaverse archive and converted offline. See
[asset attribution](../assets/meridian/ATTRIBUTION.md) and
[asset manifest](../assets/meridian/transit/source.json).
The original source has 1,919,469 triangles, authored interior, lamps,
wipers, tires, four separate passenger door assemblies, and 62 PBR
materials. This is artist-authored geometry, not a photoscan. The source
has no image maps. Its physical palette is adapted to transit liveries,
neutral glazing, original lamp optics, upholstery, and emissive signs.
Actual source wheel/door pivots are extracted from the GLB. Real windows
are rendered as a separate depth-tested alpha-blended skin over the
source interior, not baked window artwork. The close model retains real
geometry; medium/distant variants are reduced against source bounds.
Only one nearby bus may select the highest-detail model; far objects use
low geometry, and reflected buses use the low tier. One low hull shadow
per nearby bus, no transparent glass casting shadows. The old traffic,
Greenway, other models/textures/environment and other islands are retained.
Bus simulation and drawing are suppressed outside Meridian. Native fixed
physics is shared by both GPU backends.

## Validation
Route registration tests check all station points against the actual
shelter layout. The complete body corners, straight and curved sections are
sampled against the road envelope and actual static collision barriers.
Tests check scheduled dwell, four authored door leaf groups, restart, finite
wheel pose, multiple station visits, LOD geometry bounds and exclusion from
other islands.

Linux native Vulkan instrument: 
`cargo run --locked --release --features meridian-transit --example vulkan_transit_probe -- target/transit-frames`
Four actual world cameras, 80 Vulkan presentations, matched renders with
and without bus actors. The software Vulkan results are a diagnostic of
relative work only; physical Galaxy A15 frame rate is not verified. Native
Android ARM64 side-by-side test package is signed independently of the
official installer.
