# VEYRA 0.8.7 Preview — Meridian Industrial Architecture

The port's existing warehouse parcels were rebuilt, not moved. The road,
car, physics, collision footprints, cranes, containers, docks, other
buildings, city weather and 0.8.6 geometry engine are preserved. These are
closed freight buildings, not newly driveable interiors.

- Actual recessed loading bays with seals, sectional metal shutters,
  bumpers, handles, hood supports, fixture housings and numbered stencil
  plates. Separate personnel doors, real clerestory reveals/mullions and
  sills, precast plinths, insulated metal panel joints, real roof seams,
  gutters, downpipes, skylights, roof extractors and vent cowls.
- Varied paint, façade fascia and layout using deterministic parcel seeds.
  The fine corrugations are photo-normal and parallax mapped; larger
  structural features are true geometry. Three new CC0 scanned surfaces
  (painted corrugated steel, shutter steel and cast concrete). Physical
  1.80/1.90/2.71 m repeat scale, normal + roughness and three height maps.
  The parallax is faded between 22 and 58 m. Original UV orientation is
  continuous across real panel seams and preserved at all detail tiers.
- A single loading apron slab with photo-derived concrete, pours, surface
  weathering, rain response and analytically filtered yellow bay guides
  without overlapping paint polygons. No new invisible ground barriers.
- Actual luminaire positions drive bounded nearest-view fixture light
  selection, downward warm pools on doors and their forecourts, plus
  reflective industrial clerestory glazing. Existing global street and
  car light systems are unchanged. No claims of a ray-traced lighting
  system or transparent interiors.
- All meshes still use 0.8.6 lossless indexing, conservative spatial
  culling and native streaming. Mid/far tiers preserve material appearance
  while omitting subpixel panel divisions, little fasteners and other
  close-only detail. Added three 640² color/normal layers and one 640²
  RGB relief texture; no downsampling of previous textures.

Sources and authors: [assets/meridian/ATTRIBUTION.md](../assets/meridian/ATTRIBUTION.md).
Repacking: `tools/pack_warehouse_materials.py`. Native capture examples:
`meridian-warehouse`, `meridian-warehouse-close`, `meridian-warehouse-night`,
`meridian-warehouse-rain`, `meridian-warehouse-2`, `meridian-warehouse-3`.
Real Android GPU FPS and thermal performance must be measured on a phone.

Validation: 54 existing warehouse parcels, 728 dock/elevation luminaire
positions. Per warehouse maximum source vertices at far / medium / near
tiers: 1,764 / 15,504 / 47,022. This is always below the existing maximum
detailed city sector budgets when combined as a two-warehouse parcel.
Real EGL day, close-up, night, rain and additional port locations rendered
successfully. Exact source geometry and textures outside the warehouse
materials are preserved; the new geometry adds real work to port frames.
