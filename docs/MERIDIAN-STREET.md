# VEYRA 0.8.1 — Meridian Street Detail

This release concentrates on objects visible from the street, rather than expanding the city again.

- Traffic lights use tapered steel masts, attachment flanges, junction panels, bezels and rain hoods. Convex lenses use the existing synchronized red/amber/green phase, including the medium-distance tier.
- Street lights have curved necks, flange anchors, service covers, chamfered aluminium housings and LED strips. Existing lamp positions used by illumination are unchanged.
- Bus shelters have narrow metal framing, roof fascia, route flag, two-sided printed transit schedule, benches with individual wooden slats and supports, and **actual alpha-blended glazing**. Transparent triangles are held in a separate buffer, sorted by sector, rendered after the opaque scene and sky without writing opaque depth or casting opaque shadow planes.
- Ground-floor shops have window frames, thresholds, door handles, fascia, individual storefront bays and original printed sign graphics instead of the previous seven-segment-style labels. Shops use view-dependent window reflections and an approximate recessed interior, not full walk-in interior models.
- Concrete sidewalk uses a 1K CC0 photographic scan in the existing mobile material array, with diffuse/AO and normal XY/roughness. Kerbs use individually shaded joints and crossings have tactile paving. Existing roadway heights and collision boundaries are unchanged.
- The initial detailed model cost was reduced by replacing invisible faces of numerous thin shop mullions with outward panels and reducing the geometry of medium-distance signals. No changes to the base world's textures or road geometry.

See [asset attribution](../assets/meridian/ATTRIBUTION.md). Test capture modes: `meridian-street-detail`, `meridian-shelter-close`, `meridian-street-night`, `meridian-street-rain`. These use the actual GLES renderer and native game camera. Two new geometry/atlas tests test the sign UVs, transparent-pane separation, lens material presence and tier size. The preview is not a claim of AAA photorealism or verified handset FPS.

## Rendering comparison

At the fixed 1440×720 Meridian day camera before the timetable's two-sided finishing change, the original 0.8.0 submitted 198,206 triangles and stored 4,865,520 bytes of streamed city mesh data; an initial high-detail pass used 321,988 triangles / 11,172,960 bytes. The optimized detail version used 277,388 triangles / 8,627,280 bytes. This is a real software EGL capture and not an Android frame-rate benchmark.

## Independent install

0.8.1 Preview installs as `kz.veyra.drive.preview.v081` on Android 8+ ARM64. Version 0.8.0 remains installed and available.
