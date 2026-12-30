# Meridian port — ship-to-shore gantry cranes (0.8.9)

Six existing waterfront cranes rebuilt as original native STS-style models.
Their existing berth anchors, 31 m main beam height, approximately 51 m
apex, boom outreach and road separation are preserved. The models are
decorative operating poses, not a new driveable interior or industrial
simulation. Existing containers, warehouses, roads, collision, physics,
vehicles and other islands remain unchanged.

- Bevelled tapered steel portal legs, structural knee braces, top cross
  beams and an open mono-lattice boom, with lower and upper chords,
  diagonal webs, trolley rails, hinge pads and boom suspension ties.
- Steel quay rail lines; flanged wheel bogies, bearing housings, motor
  cylinders and safety-marked buffers. Walkways, open ladder approach,
  service platforms, guard rails and recessed machinery-house louvers.
- Trolley and cabin with actual separate window frames and reflective
  tinted opaque glazing, maintenance equipment and four suspended ropes
  joined to a 40-foot-class telescopic spreader with twist-lock shoes.
- New crane-only painted steel, galvanised hardware, grated platform,
  industrial hazard stripes and cabin glazing shading. Reuse existing CC0
  rusty metal and brushed steel scans; no new texture layers.
- Four mounted downward floodlights per crane; up to four nearest visible
  sources illuminate the crane surfaces and adjacent quay at dusk, apart
  from the warehouse illumination budget. Red obstruction markers and
  warm fixture lenses.
- Existing native indexed streaming and frustum culling. Three mesh
  tiers retain the structural silhouette, with near-only fittings, cage
  detail and mechanical hardware. All four quay orientations and footprint bounds
  are checked in tests. Source vertex counts per crane: 27,024 near, 11,208 middle, 3,360 far. Actual mobile FPS remains unmeasured.

Visual/structural reference: [Liebherr STS crane family](https://www.liebherr.com/en-int/maritime-cranes/products/port-equipment/ship-to-shore-container-cranes-5391550)
and [technical description](https://www.liebherr.com/shared/media/maritime-cranes/downloads-and-brochures/brochures/lcc/liebherr-sts-cranes-technical-description.pdf).
This is a fictional original model, not copied CAD or branded equipment.

Native EGL capture modes: meridian-crane, meridian-crane-detail,
meridian-crane-base, meridian-crane-night, meridian-crane-rain, meridian-crane-sunset, meridian-port.
