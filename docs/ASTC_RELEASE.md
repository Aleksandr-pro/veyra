# VEYRA 0.9.16: single-copy ASTC material storage
The Android stable build enables the offline, quality-gated ASTC 4x4 LDR
bank and `astc-dedup`. The authored JPEGs remain in the source repository
for future edits and re-baking, but accepted entries do not embed the JPEG
copies in the native executable. Rejected entries retain their exact JPEG.
The Vulkan feature/format capability checks select native ASTC; if native
ASTC cannot be uploaded, the *same* stored blocks are decoded to RGBA8
and uploaded at their independently baked mip levels. GLES fallback decodes
the same base layers. There is no download dependency during gameplay.
No changes to meshes, lighting, resolution, physics or sound were made.
ASTC is lossy compression; visual and PSNR gates prevent unqualified maps
from being selected. Savings refer to GPU storage relative to RGBA8, not APK
size or guaranteed phone FPS. Native format support must be checked at runtime.

ASTC software decoding: astc-decode 0.3.1 by Weiyi Wang, Apache 2.0.
https://github.com/wwylele/astc-decode (license included).
Offline encoder: Arm astcenc 5.7.1, Apache 2.0.
