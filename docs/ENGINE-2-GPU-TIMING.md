# Engine 2.0 — stage 10B: live GPU instrumentation

The opt-in NativeActivity Vulkan renderer now records real device timestamps
on its existing live command submission. No new GPU submission, queue idle,
fence wait, CPU image readback, or synchronous query-result wait is introduced
by the profiler. The existing shared-resource fence is already retired before
collecting the preceding frame. Readback uses 64-bit values plus individual
availability flags, without WAIT; unsupported devices or unready results
silently skip profiling rather than aborting the renderer. Query reset and
seven timestamps are in the same submitted command buffer. The first is
TOP_OF_PIPE, the six completion markers are BOTTOM_OF_PIPE.

Logged completion intervals: camera culling + static shadow, dynamic shadow,
reflection prepasses, full shaded main scene (including sky, vehicles,
vegetation, surfaces and particles), final postprocessing/HUD, display. These
are GPU timeline boundaries, not exclusive shader times; overlapping GPU
work, presentation scheduling and driver shader compilation can affect the
intervals. Static shadow cache hits are tagged per completed frame. Counter
width and physical device timestamp period are honored, with wraparound and
invalid-sequence tests.

Android log tag `VeyraVulkanGpu` includes 30-sample windows with average
per-pass intervals, total mean/max, p50/p95, first sample and cache hit count.
Existing CPU submission and presentation diagnostics are separate. Diagnostic
offscreen rendering is unchanged and does not instantiate or record queries.
All renderer assets, shading, resolution policy and Game state are preserved.

The Linux headless WSI test collects one available query set for every
presented frame, including the last frame after swapchain retirement. It
exercises both existing native extents, live physics, city rain, vehicle
changes and suspend/rebuild. Measurements on Mesa llvmpipe are evidence that
the timestamp pipeline works, not measurements of the Galaxy A15 GPU, and
must never be advertised as Android FPS. The actual mobile capture and
remaining render parity, sector streaming and performance work remain release
gates. No APK, main branch or release tag changes.
