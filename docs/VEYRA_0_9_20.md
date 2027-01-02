# VEYRA 0.9.20 — metal and industrial materials

Owner-approved test source `35828cf5a4aac661aa069d4b9922307fc30436fc`.

- Corrugated iron, rusty metal, garage flooring and Meridian warehouse siding replaced with owner-supplied color/normal scans. Existing roughness retained; corrugated UVs follow walls/roofs physically. Direct source colors, localized physically relevant wear and wetness; explicitly painted/marked surfaces retain their finish.
- Warehouse siding is vertical and uses its new normal scan; mismatched previous height relief is disabled on siding only. Geometry, vehicles, lighting, physics, sound and other material scans unchanged.
- 262 test-branch runtime/regression tests passed, plus five native Vulkan scene probes and five actual paired GLES gameplay captures. Unrelated Taiga frame, brick and warehouse shutters were bit-exact. Eight changed texture layers passed the ASTC quality gate. The full bank is rebuilt and verified in the release process; the VNR selected source layers remain unchanged from 0.9.19.

Software-rendered QA is not a physical Galaxy A15 FPS measurement. Permanent signing and package identity remain unchanged; 0.9.19 is retained for rollback.
