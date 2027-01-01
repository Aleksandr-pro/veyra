# VEYRA pedestrian experiment (0.9.9, separate Android package)
The owner approved this test for stable 0.9.10. The identical crowd implementation is now enabled by default via the **npc-test** Cargo feature. It retains every pre-existing world model, texture, material, resolution, effect and physics setting. The test build uses the established Android Vulkan path, with package suffix a15_npc_20270101 and a separate test certificate.

## Population and movement
- Meridian: procedural, address-based population on raised actual sidewalks, including two- and three-person conversational groups, waiting near corners, companions and solitary walkers. No routes cross vehicle lanes, parking lots or interchanges. Deterministic routes are validated against the real physical barriers.
- Costa Luce: lower density on the authored coastal sidewalk; no pedestrians in water or the roadway.
- Berezovka: 17 actual residential houses, 43 residents, two or three per house. Pairs face each other; some residents walk along the road shoulder, where no paved sidewalks exist.
- Taiga and Nordvik: no NPCs, no population update or rendering. No pedestrian collision physics in this first experiment; nearby vehicles cause a bounded cosmetic avoidance/pause only.
- Each agent has a stable identity, independent avatar, height, speed, animation phase, route and role; no duplicates within a group. No speech audio, facial lip-sync or generative AI.

## Mobile rendering
Seven CC0 MakeHuman avatars, originally optimized LOD2, 2,464–3,097 triangles each, three retargeted Quaternius clips: walk, idle, talk. 182 immutable indexed poses (millimetre quantization, packed normals), around 10.3 MB incremental mesh bytes, about 2.5 MB packed assets. Actual source albedo sampled into vertex colors. No CPU skeletal skinning every frame. Only proximity cells are enumerated; camera frustum and distance cap active renders. Cap 16 city, 12 village, 10 coast, 45k visible triangles; six nearby dynamic shadow casters, only nearby reflections. Android GPU-time governor reduces the farthest NPC budget (min eight) when GPU is consistently >50ms, restores gradually below 30ms, only on populated islands. The existing visual quality is never reduced.

## Validation
The native Vulkan ABBA (without/with/with/without) comparison uses the same scene and camera; not a phone benchmark. 168 native presentations per test resolution (960x540 and 1755x810). 960x540 populated-location median of the paired medians was approximately +1–4.4% GPU time. At 1755x810 it was roughly +0.6–2.0% in the three city views, with noisier village samples (~+8.4%) and no systematic coast regression. Excluded islands have zero actor draws and exact offscreen RGB matches; timing is noisy even with identical geometry (Taiga varied substantially despite zero NPCs), so these comparisons are not a claim of zero overhead or 30 FPS on Galaxy A15. The final avatar diversity and Android governor additions are checked separately by unit tests. Validate on the user's device against installed 0.9.9 in the same location and settings.

## Local reproducibility
```sh
cargo test --release --locked --features npc-test
cargo run --release --locked --features npc-test --example vulkan_pedestrian_probe -- target/npc-frames
VEYRA_NPC_PROFILE_ONLY=1 cargo run --release --locked --features npc-test --example vulkan_pedestrian_probe -- target/npc-profile
VEYRA_SIDE_BY_SIDE=1 VEYRA_COMPRESSED_NATIVE=1 VEYRA_DEVICE_TEST_ID=a15_npc_20270101 VEYRA_DEVICE_TEST_LABEL="VEYRA NPC Test" VEYRA_EXTRA_FEATURES=npc-test bash tools/android.sh
```
For upstream asset regeneration see tools/pedestrians/README.md. The historical side-by-side test remains isolated from stable signing. Stable 0.9.10 uses the original application ID and permanent release certificate; the production updater increments versionCode from 47 to 48.
