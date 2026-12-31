# Berezovka/bridge: eliminate per-frame full-world construction

Physical A15 feedback on the previous private GPU test:
- User reported around 15 FPS on the original island and Meridian.
- On the bridge and in Berezovka submit rate fell to 1.6 FPS; displayed
  GPU sample was 107.4 ms (static/dynamic shadow 17.7/16.2, reflection 3.9,
  scene 61.0, post 6.7, out 1.9). The corresponding display-FPS metric
  was unavailable in that screenshot. Do not mistake submit FPS for a
  confirmed physical display rate.

Root cause: the parked garage actor was initialized with a fresh full
`World::flat_test_track(false)` every rendered frame inside 185 m of
(537.5,205), which includes the bridge and village. That constructor
generates every original island heightfield, quarry and winter beds.
The parked actor uses fixed authored chassis and hub transforms,
not simulation suspension, so replace the test-world-backed constructor
with the original zero-motion `Car::new_model` at its fixed garage slot.
No active vehicle physics, art, LOD, lighting, textures or shadow policy
changed.

Direct desktop proof: legacy flat-world construction took 182.544 ms once;
the new full actor preparation at six route positions measured
0.037–0.071 ms per sampled frame (software renderer, not A15).
A regression compares both parked vehicles, every rendered part/transform,
grime, position, yaw, steering, brake and wheel angle/coating against
the legacy constructor. 24 native WSI presentations at 1755×810 across
the bridge in both directions and in Berezovka. All 64 previous Engine 2
diagnostic frame hashes unchanged, including covered garage. New
debug-only CPU pass rows separate fence wait, simulation, city streaming,
plan, actors, resource preparation and submission.

GPU work remains a separate problem: the previous A15 sample still cost
107.4 ms on GPU. Eliminating redundant CPU construction does not prove
30 FPS. Keep the physical-device acceptance gate and public release blocked.

## 0.9.8 stable promotion

The owner explicitly requested this exact village test as the main in-place
update on 2027-01-01. The permanent package and original signing certificate
are retained, versionCode advances from 45 to 46, and the Android build
selects `android-vulkan-live` with the same no-baked-city-archive configuration
as the device-test APK. No game code, physics, content, lighting, textures or
model changes are introduced for promotion. This approval does not establish
30 FPS on the A15; the physical performance goal remains unverified.
