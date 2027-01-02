# VEYRA 0.9.21 — quarry and wet clay materials

Owner-approved visual test source `352428703006ff5a58412a5c2f518bf39036d5b6`.

- Four replacement color/normal pairs: quarry walls, coarse rock ground, limestone gravel floor and red clay mud. Existing material dimensions and original packed roughness retained.
- Derived three matching relief/AO maps from normal gradients, preserving the original geometry. Direct source RGB without mineral tint or random brightness multipliers. Fine limestone gravel concentrates on haul lanes, coarse fragments at the margins and piles; red clay appears in wet soil, not dry roads.
- 262/262 Rust runtime and regression tests, four actual native Vulkan scene probes, and eight paired real GLES frames. Unrelated dry road was bit-identical. Test-only contribution diagnostic confirmed dominant fine gravel, coarse rock, quarry wall and wet clay in intended regions; diagnostic shader is not included in this source.
- Full ASTC bank accepted 94 of 96 layers; the existing two fallback JPEG layers retained. All eleven changed maps passed all mip quality gates; VNR prior source identities unchanged.

No next material pack or additional gravel relief correction, geometry, physics, lighting, vehicles or sound changes. Permanent signing and update package continue unchanged. Software-rendered QA is not physical Galaxy A15 FPS verification.
