# Traffic Art · 0.8.4 Preview
Replaces the previous procedurally generated traffic shells with three original authored vehicle models: EXO90 by mipa111, Generic USA/EU Station wagon by Anserkon, and Lowpoly Generic SUV by mk2design. See [credits and license](../assets/meridian/ATTRIBUTION.md).

- Actual source panel shapes, glass seals, headlights, grilles, rims, mirrors, handles and bumper details. Original UV maps for EXO90 and SUV retain the artist's detailed diffuse textures. Station wagon source has individually modeled colour materials, without a texture atlas.
- Accurate source front/rear wheel centers, separate distance-driven rotations, existing brake/DRL response for vehicle lights. All car bodies fitted to existing collision envelope; road and traffic behavior unaltered.
- Three shared source meshes/LODs rather than nine duplicate geometries; each model has a paint variation uniform. Two 1024² color/paint-mask layers, 12-bit UVs, compressed mm-scale mesh with indexed data decoded at initialization. Render frustum culling, instanced draws, near/mid/far selection and cached parked sun shadows retained.
- Rebuild offline from the credited original GLBs using `python tools/pack_traffic_textures.py PATH` followed by `blender -b --factory-startup -t 4 --python tools/convert_traffic_models.py -- PATH`. The manifest records original SHA-256 and mesh counts. APK includes credits; authors also visible in the pause menu.
- Previous preview stays installable. No claims of measured physical Android FPS.
