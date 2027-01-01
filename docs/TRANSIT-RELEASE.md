# VEYRA 0.9.13 — Meridian Transit

- Six low-floor buses serve routes 07 PORT, 12 CENTRE and 24 EAST, with 16 stops, timed dwell, animated doors, signals and smooth curvature-aware steering.
- Refined body paint, glazing, metal, rubber and exterior lighting; existing city and other islands preserved.
- Bus mesh: [Transit Bus | Two Service Doors (variant)](https://sketchfab.com/3d-models/transit-bus-two-service-doors-variant-80ccd0ba61af4c0cbc862db81b85a3e1) by KurtisMedia, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Optimized geometry, materials, LODs and articulated doors adapted for VEYRA.
- Fix for graphics-preset transition: retain Vulkan renderer, resident world assets, actors, pipelines and swapchain; transactionally recreate only affected attachments and descriptors, use dynamic viewport/scissor and bounded fence polling. No forced graphics quality reduction.
- QA before release: 247 regression tests passed; 35 software Vulkan presentations including repeated menu preset changes and driving. Balance return was pixel-identical. Actual Android A15 frame-rate and ANR-free operation are not independently verified. Owner approved official release.
- Stable package unchanged; version code 51. No uninstall needed for updates from correctly signed previous stable releases.
