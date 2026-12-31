# Engine 2.0 — stage 10D: original transparent city layer

Reintroduced the original Meridian shelter and storefront glass in the
continuous Vulkan gameplay renderer. It uses the actual source glass sector
meshes, original Meridian shader/materials, source-alpha blending, depth test
and no depth writes. No new invented glass artwork or shader sources.
Opaque and transparent ranges share the same incremental geometry arena,
so movement does not regenerate the complete city. The existing source
glazing rule (tier >= 1, sector distance <= 430m, far-to-near sector order)
is preserved. Independent indirect frustum culling keeps draw order stable.
Glazing is drawn after the sky and before water/surfaces, as in the original
GLES path. It is omitted from shadow and planar reflection prepasses, also as
in the source renderer. Other diagnostic and non-city rendering paths remain
unchanged.

Six actual Vulkan views compare resident opaque + glass ranges against
independently assembled original combined opaque + transparent sector data;
all pixels match. Comparing glass enabled against disabled changes 80,740
visible pixels across those frames, proving these panes actually render.
The approach's zero ranges are expected; glass only appears at the original
distance. Incremental uploads and buffer growth remain valid and the
unchanged pose uploads zero bytes. Khronos validation produced no errors.
This is a migration branch, not a physical Android FPS result or a public APK.
Remaining: dynamic garage doors, simultaneous base-world and Meridian layers,
other parity/device/streaming performance gates.
