# Engine 2 Android orientation correction

The physical Galaxy A15 first private candidate exposed a sideways,
stretched frame and mismatched visual controls. The old WSI accepted
`currentTransform` as `preTransform` but did not pre-rotate the image.
Identity-only desktop WSI did not exercise this path.

Android's logical screen extent is distinct from the natural buffer extent.
On 90/270-degree transforms the swapchain dimensions are exchanged. The
existing final fullscreen composition shader samples the completed scene and
HUD in the inverse coordinate mapping; the scene camera, shadow and
texture quality, UI and Android touch remain in logical screen coordinates.
No additional image, full-screen pass, texture asset or GPU copy is introduced.
The native window producer dimensions are not allowed to replace the logical
render/input layout when a swapchain changes them.

Reference: https://developer.android.com/games/optimize/vulkan-prerotation

## Verification

- 224 full-suite tests passed, plus revised logical-layout/touch test and
  additional real SPIR-V rotation test (225 distinct tests).
- The latter uses a non-square, asymmetric 12x6 texture. All 72 pixels of
  each of four rotations matched the expected output exactly. The other
  regression test invokes the real Game pause-menu Continue touch at its
  logical center for all four display transforms.
- ARM64 build with android-vulkan-live, 16 KiB ELF alignment, private package
  kz.veyra.drive.preview.v097_a15_engine2_rotation2_20261231; signed APK ZIP
  integrity and v2/v3 verified. No asset or visual preset change.
- Private APK SHA256 e24c4f7eb1fc7c22a4c88247fd598b0530ea2e9ed8b729cf79be780cb4b5bf62
  (26,924,363 bytes). Extracted native packaging reduces download size.
- Physical confirmation of orientation and 120-second frame timing still
  required; no stable release or tag published.
