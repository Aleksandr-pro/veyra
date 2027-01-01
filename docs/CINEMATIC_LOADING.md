# Cinematic loading (0.9.15)
Base: 60a03871902275d782954f645f4dc4dacb1c37d4 (stable Recorded V10).
Official release: version 0.9.15, code 53, kz.veyra.drive; unchanged signing
and licensed recorded V10 asset preparation from 0.9.14.
Only startup presentation, UI and Linux diagnostic code changed. The recorded V10
bank is not part of this source patch and must be prepared separately according
to docs/RECORDED_V10.md. None of the game world, texture, physics or audio
subsystems was changed.

Three authentic game captures (coast sunset, Meridian rain, Berezovka bridge)
were rendered using the real native Vulkan engine at 1440x810 with HUD disabled.
The images are original game renders converted to JPEG, not generated art.
The combined compressed resources are about 688 KiB. The loading view uses a
center crop, native gradient/vector title overlays, and safe landscape margins.
It decodes the first image and at most one additional image, asynchronously as
needed; no new graphics resources are allocated in the game renderer.
Crossfade lasts 420 ms only while loading is still underway; the two decoded
images are released when the view closes. There is no minimum splash duration.

Startup progress comes from native worker events (world setup, graphics setup
or fallback, first frame). READY requires an actual Vulkan presentation or
successful GLES swap; deferred/rebuild and failed frames cannot remove the
overlay. The UI posts stage changes asynchronously and does not replace or own
the NativeActivity surface. Input dispatch remains active but gameplay input is
gated until readiness. The update checker is unchanged.

Validation: 251 Rust tests passed; 5 LoadingLayout and 21 UpdatePolicy Java
assertions passed. Linux software Vulkan actual WSI first-present and production
GLES first-swap probes passed. Android ARM64 native cross-compile and Java/d8/
aapt2 packaging passed. APK v2/v3 verified, package
kz.veyra.drive.preview.v0914_cinematic_loading_20270102, version 0.9.14 code 52.
The design preview JPEGs outside the repository reproduce the native layout
over the authentic game captures with desktop font substitutes; they are not
screenshots of an Android display. Physical A15 startup, Android layer
composition and cutouts require phone verification.
