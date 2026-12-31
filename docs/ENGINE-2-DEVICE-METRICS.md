# Engine 2.0 — stage 10H: physical display diagnostics

The existing pause-menu Показатели (statistics) toggle now opens an optional
live Vulkan HUD diagnostic panel, without changing the normal HUD. It
separates actual-display FPS (only if the Android driver supports
VK_GOOGLE_display_timing), accepted Vulkan presentation submissions/sec
measured against wall-clock time, and real GPU timestamp elapsed time.
Internal and native screen dimensions are included. Unsupported timing
is explicitly DISPLAY N/A, never substituted with submission or software
renderer FPS.

The optional Android-only extension is enabled only after checking the
chosen physical device's extension list. Individual present IDs are
submitted with no desired delay. The renderer reads only past completed
display timestamps, without waiting for display completion. Deduplication,
monotonic timestamp/ID checks, a two-second rolling display FPS/p95 window
and a separate 120-second route capture are implemented. Toggle statistics
off/on to begin another measurement; pause/resume and swapchain rebuilds
reset the window rather than mixing unrelated frames. The route display
reports PASS/FAIL only after 120 seconds of actual timestamps, applying
the existing paced-30 gate thresholds (29.7–30.6 FPS, <=1% frame intervals
over 40 ms, P99 <=40 ms). This is a route-specific result; it is not a
guarantee for all maps/loads. Synthetic unit-test timestamps check the
calculation, not the hardware. If the phone does not expose the optional
extension, obtain real SurfaceFlinger evidence using the existing
tools/android_frame_gate.py. No headless display claims.

Actual Vulkan split-size test verifies the source HUD still matches original
resolve, then renders six live WSI frames with the panel enabled. GPU query
samples are available, display timing is N/A as expected on headless Linux,
and enabling the panel adds 606 UI vertices. Full ARM64 release-mode native
build with the opt-in Vulkan backend links and has 16 KiB ELF alignment and
NativeActivity export. A private local packaging check signs a distinct
side-by-side device-test APK with a disposable development key, verifies
its v2/v3 signature and zip alignment; the stable updater/package/signing
path is unchanged. It is not published or delivered, and has not run on
physical Android. Only after user approval and remaining performance
preparation may a private device candidate be delivered; stable release
continues to require real phone evidence.
