# Engine 2.0 — stage 10E: source garage gates

The continuous Vulkan gameplay renderer now includes the original four-bay
garage's animated rolling doors. Geometry comes directly from the existing
`garage::doors(open)` implementation, with triangle rotation preserving the
GLES flat provoking vertex. The original Game gate state drives the mesh;
source geometry is refreshed at the same 0.006 opening fraction threshold
and exact open/closed endpoints. A small persistent host-visible vertex
buffer is reused after the existing frame fence; it does not require a GPU
staging submission or shader/material replacement. Doors are skipped outside
the original 530m camera distance and when fully retracted.

The actual source world material renders the doors in the main view and
existing planar reflection jobs. Their depth is written into the dynamic
merged shadow overlay, not into the static shadow cache. Updating the gate
therefore preserves the already computed static shadow at a fixed camera.
Physics, gate collision, audio, inventory, control and scene data are unchanged.

The diagnostic captures six real Vulkan composed frames at two actual
garage camera positions: closed, half-open and fully open. Closed vs open
changes 84,498 and 22,080 pixels; half-open changes 45,415 and 11,830 pixels.
Three planar reflection jobs are exercised. Four consecutive door changes
reuse static shadow; Khronos validation reports zero errors. A source
geometry unit test verifies triangle rotation and retraction. The prior
offscreen renderer remains unchanged; no stable Android release or device
FPS claim. Remaining migration gate: draw original base-world and city
geometry simultaneously, including independent culling, shadow and planar
reflection layers across the bridge transition, plus actual mobile testing.
