# VEYRA 0.9.2 — Meridian Fleet

Upgrade only the watercraft: preserve terrain, roads, boundaries, player
vehicle physics, camera, weather, HUD, graphics profiles and stable Android
updater. Existing quay/harbor geometry is unchanged except the intended rope
endpoints, which now attach to the actual yacht cleats.

## Models
- Existing offshore sailboats retain positions and the original common
  wave phase / 0.13 m heave. The old oval hull and single triangle sail are
  replaced by continuous hull lofts and curved cloth geometry.
- Marina yachts keep their 14 m hull footprint and the original berth
  placement. A sailing yacht with stowed canvas and a separate sport motor
  yacht sit on either side of the pontoon. A sailing yacht offshore carries
  a genuinely billowing main and jib.
- Smooth hull/topsides normals are computed from longitudinal and transverse
  tangents. Shape-preserving cubic interpolation avoids polygonal bow and
  stern silhouettes and avoids overshooting each station envelope.
- Real recesses and panels: cockpit deck, rounded portholes, smoked curved
  windows, benches, swim steps, rails, cleats, canvas cover, foredeck,
  rigging and winch details. Hulls and sails have independent material
  response (gelcoat, opaque reflective marine glazing, matte canvas,
  anti-fouling waterline/painted steel, timber). The shader uses existing
  packed maps, no new texture allocations.
- Three 58 m coastal freighters and three 23 m harbor tugs occupy selected
  straight port berths. Cargo ships have a real curved bow, accommodation
  block, wheelhouse, spare/rescue boats, deck coamings, container stacks,
  capstans, service equipment, railings and mooring lines; tugs have curved
  working hulls, fender collars, working-deck fittings and rounded wheelhouses.
- Existing three-tier city streaming, indexed meshes and frustum culling
  apply to all Meridian vessels. Old sea patches and wave animation remain.

## Validation
Geometry fixtures verify finite positions and nonzero normals, strict
LOD complexity progression, and the common legacy wave phase. The native
EGL capture tool has vessel inspection poses for the motor/sail yachts,
marina, freighter, tug, side views, rain and night. Those poses are for model
inspection, not new playable travel destinations. See the attribution file
for visual references and CC0 material sources.
