# VEYRA 0.9.17 — Software Meshlets & Hi-Z

Promotes the approved 0.9.16-based Meshlet and Hi-Z test to a permanently
signed stable Android update (versionCode 55). No graphics preset switching
or user-visible feature toggles were added. Runtime capability checks select
the existing direct CPU path when multi-draw indirect is not supported.

* Software Meshlets: exact source clusters, no hardware mesh shaders.
* Current-camera conservative Hi-Z: exact static opaque surfaces, seven
  depth levels, fail-open visibility, no previous-frame depth artifacts.
* Vulkan compute-to-indirect for compatible material runs, with CPU fallback.
* Existing independent shadows/reflections, ASTC/dedup, geometry, vehicle
  physics, UI and professional recorded V10 audio stay unchanged.
* The test's Linux software-Vulkan comparison produced 16 byte-identical
  frame pairs (including CPU fallback and mixed bridge/reflection views),
  and 260 Rust tests passed. One Meridian main-pass sample submitted 9,490
  fewer triangles and 252 instead of 478 draw API calls on a compatible GPU.
* These workload measurements are not a promise of higher FPS on Android.
  The owner accepted the experimental APK after observing a small FPS drop;
  no stable 30 FPS claim is made. Physical per-device performance remains
  an active optimization target.

See SOFTWARE_MESHLETS_TEST.md, SOFTWARE_HIZ_TEST.md and ASTC_RELEASE.md
for technical implementation and reproducible test commands.
