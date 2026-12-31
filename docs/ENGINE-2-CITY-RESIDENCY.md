# Engine 2.0 — stage 10C: incremental Vulkan city residency

The continuous Android Vulkan backend now retains the original individual
Meridian sectors in a device-local vertex/index arena. Current exact Ultra
sector selection, botanical source mesh, triangle order, materials and
near-to-far ordering are the same as the prior combined diagnostic mesh.
Per-sector reflection distance is now calculated from the actual current
view, not the old approximate cache-origin lower bound.

When a sector changes tier or leaves the selection, its old aligned ranges
are returned to coalescing allocators. Only changed/added sectors are
generated and uploaded. A single batched transfer contains their compact
lossless u16 index pages and original 20-byte vertices. Unchanged sectors
keep offsets and contents. If capacity must grow, the device copies retained
ranges to a modestly larger buffer; it does not rebuild or upload them from
the CPU. All mutations occur after the existing live-renderer fence. The
new buffer generation invalidates shadow cache keys only on actual changes.
No tier reductions, material substitutions or texture changes. Unchanged
frames perform zero geometry uploads and reuse existing resident ranges.

Android GPU log windows include cumulative city transfer bytes, batches,
added/evicted sectors, memory capacity and residency. The initial load still
prepares required sectors synchronously. Changes are batched, but CPU
background prefetch and upload budget work are still needed to avoid stalls
on a real low-end phone. These numbers measure geometry transfer only, not
frame-rate gains. City glass and coast/city mixed layers remain separate
migration gates.

## Actual Vulkan test

The test uses the same actual Game camera, world, actor and weather data,
then compares old combined geometry versus the new arena through the real
Vulkan post/HUD pipeline. Six views (bridge approach, city, moving through
tier boundaries, unchanged, returning) matched all 960x540 RGBA pixels.
Arena grew once after approach, preserving 73 sectors; subsequent transitions
kept 194–202 of 209 sectors. On three ordinary tier transitions the measured
CPU-to-GPU upload was 4,097,368; 309,508; and 4,187,552 bytes versus roughly
16.4 MB for a complete city mesh (74–98% fewer bytes). Repeat pose uploaded
zero bytes. Khronos synchronization validation reported no errors. No
physical Android FPS claim or public release. Original stable main/tag/APK
remain untouched.
