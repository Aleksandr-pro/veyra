# VEYRA Engine 2.0 — stage 6: vehicles, traffic and dynamic shadows

Parent: e800dd35734f699822f12ffe70872bacde8435ce (water and reflections).
Stable reference: veyra-v0.9.7. Development branch only, no APK or release.

## Original models and physical pose

- Real source Panther body, cockpit, steering wheel, tire assemblies and fixed brake calipers; original X6 body, front/rear wheel and brake meshes and the original packed normal/roughness/metallic texture (1024×1024); all nine existing traffic model/LOD meshes and the original contact patch. 20 immutable device-local vertex/index arenas, original vertex input ABI, 16-bit index pages where possible, no asset reduction or authored-asset changes. Materials use the original Summer/Winter and X6 PBR shaders, original city instancing shader, original source texture atlases. New depth-only shader transforms the original actor geometry; traffic depth uses the same vertex equations as its color pass including rotating wheels.
- Actual game simulation, production chase/cockpit camera and suspension/hub matrices, steering-wheel mesh transform, per-wheel angles, calipers that steer without rolling, brake and material/coating states. The additional garage car uses the production parked pose. Traffic uses actual simulation poses, stop/brake state, visible parked placements, original 9 color/3 LOD grouping, <=24 instances per draw. Independent conservative frustum selection for every reflection and light view, no camera culling of light-space actors. Road/window reflections include the player with the original clipping rule; sea omits the player as in the original pass, city traffic can appear in sea and road reflections. Original material inputs, LOD ranges, mesh and physics are untouched.
- One device-aligned dynamic uniform arena, immutable geometry reused across frames and all planar views, no per-frame geometry uploads or per-actor descriptor allocation. Dynamic offsets are distinct per draw/pass, checked against device alignment and bounded arena capacity. City contacts retain alpha blending and depth test without depth writes.

## Real dynamic shadow overlay

The original static world depth map stays cached. When rendering moving actors the engine makes a **GPU depth-only copy** of the cached 1536×1536 static map to a second depth image of exactly the same format. It then depth-tests original body/wheel/caster geometry into the loaded copy. The merged depth is sampled by the original main and reflection material shaders (original PCF/tap and bias formulas); the static cache remains unmodified. Dynamic traffic wheels rotate in the depth pass too. Caster submission has independent light-space visibility, including off-screen vehicles. Explicit transfer and depth read/write synchronization and a graph contract for static depth → transfer → dynamic depth load/store → shade sampling. This avoids stale moving shadows and avoids recomputing static depth **while its cache key stays valid**; movement of the camera/light that changes the static matrix still invalidates the original exact key. No performance claim for a physical phone; production streaming/async framing and mobile bandwidth qualification remain.

## Evidence

11 paired independent 960×540 GLES/Vulkan frames with actual assets, physics, camera and water/road/glass passes: coast/wet/cockpit Panther, bridge/village/quarry/winter X6, garage both cars, city day/rain/night and actual moving/parked traffic. Per-view actor-removal and dynamic-depth ablations demonstrate real changing pixels outside the vehicle itself. The same strict gate as prior stages applies (mean absolute RGB error ≤1.5/255, ≥95% within 8 channels, ≥99.5% within 32). Static-cache reuse is checked by restoring the actor/depth pass and requiring an exact repeated frame. Two independent four-sample simulation sequences hold camera/light fixed while the actual car and city traffic move; verify changing wheel poses, actual traffic motion, moving shadow-mask pixels disappearing (no stale caster) and no static-map regeneration. Every sequence frame is compared with an independent GLES reference. Missing traffic, absent cast shadows or parity failure blocks the probe. Night/overcast shading can legitimately suppress direct-sun shadow contribution even when the real caster was rasterized.
- The GLES reference renders static/actor depth into the same attachment, independently from Vulkan's copy/load pass. No GLES pixels are used by the Vulkan-only native diagnostic.
- The stable actual gameplay GLES path is checked against 0.9.7 separately. Source assets, regular gameplay shaders/logic and default app entry are unchanged; the new depth shaders only feed the opt-in lab.
- Diagnostic veyra_vehicle_lab_probe(scene_index) compiles with Rust 1.85.1 + NDK r27d ARM64, not called in NativeActivity. No physical Galaxy A15 device result yet. No release until full gameplay renderer and sustained device validation.

Machine-readable verification: [engine2-vehicle-evidence.json](engine2-vehicle-evidence.json).

## Reproduction

Run tools/verify_vulkan_vehicles.sh on Linux with Rust 1.85.1, glslang 15.1.0 and Mesa Vulkan/GLES drivers. Set VK_INSTANCE_LAYERS=VK_LAYER_KHRONOS_validation and VK_LAYER_ENABLES=VK_VALIDATION_FEATURE_ENABLE_SYNCHRONIZATION_VALIDATION_EXT for synchronized validation.

Next: moving grass/vegetation and particles, transparent city glazing and local fixture lights, final postprocess/HUD, production WSI frame recording, streaming and memory residency, depth occlusion, physical sustained 30 FPS gate. This is a genuine multi-pass Vulkan scene including actual cars, not yet the whole playable renderer.
