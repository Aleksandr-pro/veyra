# Vehicle asset attribution

- **Huracan Black-Panther™**, by **SDC PERFORMANCE** (original Blender model).
- Source: https://sketchfab.com/3d-models/huracan-black-panthertm-f61f211f21c442e68fb4a1fc0cc0d6ea
- Original download archive: https://huggingface.co/datasets/allenai/objaverse/resolve/main/glbs/000-103/f61f211f21c442e68fb4a1fc0cc0d6ea.glb
- License: [Creative Commons Attribution 4.0 International](https://creativecommons.org/licenses/by/4.0/).
- Modifications: simplified geometry, adjusted scale and axes to match VEYRA suspension, separated rolling wheels from brake calipers, converted original material/texture information into VEYRA's color and shading model, quantized and compressed the mesh; the game fits the forward overhang to its existing collision envelope. All assets here are adapted from the credited model.
- VEYRA is an unofficial fan game; Lamborghini and Huracán are marks of their respective owners. No endorsement or affiliation is implied.

To rebuild mesh data, verify the original GLB SHA-256 in manifest.json and run the Blender conversion:

    blender -b --factory-startup -t 4 --python tools/convert_huracan.py -- huracan-sdc.glb model-output

Compress each generated .vymx file with Python zlib level 9. The format and hashes are recorded in manifest.json.

## First-person cabin adaptation (0.2.8)
The first-person cabin and steering wheel use the same original SDC PERFORMANCE source model, not fabricated or substituted geometry. Original cabin components are kept at source detail; exterior is simplified, original opaque windshield/side/rear glazing is omitted only in the driver view, original steering ring/spokes/hub are isolated for animation, and the source graphite/black colors are adapted for the native shader. See cockpit-manifest.json and tools/extract_cockpit.py.

## 0.6.1 mesh sanitation
At runtime, decoded quantized geometry drops exactly coincident and zero-area triangles; emissive trim takes precedence at two coincident cabin faces. Original compressed assets, model provenance, body envelope and vehicle physics remain unchanged.
