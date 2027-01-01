# Software Meshlet Test (based on 0.9.16)

The optional `software-meshlets` feature builds contiguous exact clusters:
up to 64 distinct source vertex IDs, up to 126 source triangles, original
index offsets and original winding. The resident vertex/index buffers are
unchanged; the cluster metadata is 32 bytes per record. World metadata is
built once; streamed city metadata is prepared by the existing background
worker, shared through Arc and capped at 8 MiB per index (overflow falls
back to the existing renderer). A static-only mask prevents fine rejection
of animated/cutout materials. Glass, dynamic actors, particles and grass
retain their prior rendering paths. No LOD or material change.

Mobile default trims proven-offscreen leading/trailing meshlet ranges
from the existing coalesced indexed draws, preserving shader/material,
base vertex, instance and draw order. It can never add draw commands,
and interior holes are intentionally retained where splitting would
increase CPU work. Light and reflection passes use their own frusta.
No hardware mesh shaders or mesh extensions are required.

The separate diagnostic compares unrestricted cluster selection, bounded
trim selection, CPU visibility and Vulkan compute culling command identity.
Compute readback is only a correctness/dispatch benchmark, not a gameplay
path. The Android test uses the CPU path without per-frame readback, not an
assumption that GPU computation is faster on Mali/Adreno. Compare enabled
and disabled on Linux via VEYRA_MESHLETS_OFF=1. Physical A15 timing still
requires a device; software Vulkan measurements establish correctness,
not Android FPS. Stable branch and updater are untouched.
