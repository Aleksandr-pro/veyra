# VEYRA 0.6.5 Preview · Sport Grip

Goal: address the reported excessive cornering sideslip in SPORT without changing the engine's 1001 hp tune, geometry, surface coefficients, ABS, deliberate DRIFT/handbrake behavior or the 0.6.4 rendering optimization.

## Root causes and changes

- The former longitudinal slip target could use a large fraction of the tire force budget during acceleration even while the same contact patch needed lateral force. In Sport, each tire now reserves lateral capacity using measured lateral tire demand and anticipated steering demand. Its longitudinal slip target is calculated by inverting the existing increasing tire-force curve within that remaining friction budget. Additional rear-axle slip reduces the power request. Forces still come from the same combined-slip solver, not a correction that teleports the vehicle, adds lateral grip, or clamps speed.
- AWD and differential slip detection accounts for the expected local rolling speed at each wheel, including chassis rotation, Ackermann steering and the radial speed difference in a corner. The center clutch can move more torque toward the front when the driver accelerates into a bend. A straight launch and parking keep their existing behavior.
- Assisted Sport steering reserves extra grip during full-throttle/full-lock cornering, ramps assistance in earlier at road speed, distinguishes the ordinary low-speed rolling geometry from rear tire breakaway, and dissipates excess yaw. Simulation still offers direct steering; power management operates on the tire model, not a hidden racing line.
- Sport camera follows the chassis more closely and considers the actual rear-axle lateral angle instead of advertising the normal lateral movement of the center of mass as a drift. Drift retains the original camera behavior. The drift-combo HUD is limited to Drift.
- All asset files, rendering shaders, visibility, draw passes, models, resolution and detail presets are unchanged. Map, collision and suspension geometry are unchanged. The flat-surface fixture is for automated testing only; production world surfaces remain the same.

## Reproduction and comparison (game simulation, not telemetry from the real Huracán)

Run `cargo run --locked --release --example sport_grip`. Start at the indicated speed on a flat track, hold gas for 0.5 s, then full gas + steering for 3 s and release. The values below are maximum absolute center-of-mass sideslip in degrees during that powered turn; the vehicle can accelerate during the test.

| Initial speed | Dry 0.6.4 | Dry 0.6.5 | Wet 0.6.4 | Wet 0.6.5 |
|---:|---:|---:|---:|---:|
| 25 km/h | 11.92 | 3.54 | 8.73 | 3.54 |
| 40 km/h | 13.21 | 3.77 | 8.22 | 3.79 |
| 60 km/h | 12.08 | 3.85 | 8.40 | 4.10 |
| 90 km/h | 5.48 | 3.83 | 10.38 | 4.37 |
| 120 km/h | 3.71 | 3.66 | 11.25 | 4.61 |
| 160 km/h | 3.05 | 3.52 | 9.00 | 4.57 |

All twelve powered cases remain under five degrees in this fixture, versus up to 13.21° before. At 160 km/h dry, the new direct measurement is slightly larger, but remains well within the target. The most severe former powered case improves by about 71%. Controlled acceleration is reduced when cornering near the friction limit; engine output and straight-line acceleration calibration are unchanged. This is not a promise that an overdriven car can never slide.

The additional `tests/sport_grip.rs` suite exercises full input in both directions from 25–160 km/h, simultaneous Android-style touch controls, coasting turns, low-speed geometry and full-throttle steering reversals on dry/wet asphalt and loose soil. Existing tests still cover torque, its transient boost, stock reference, ABS, drift initiation/recovery, parking, garage, bridges, forest loop and actual quarry paths.

## Installation

[Download VEYRA 0.6.5 Preview APK](https://github.com/Aleksandr-pro/veyra/releases/download/veyra-v0.6.5-preview/VEYRA-0.6.5-preview-arm64.apk). Version-specific Android package `kz.veyra.drive.preview.v065`, Android 8+, ARM64, OpenGL ES 3.0. The original 0.6.4 remains available and separately installable. The APK is built, checked, and signed using the preview build procedure; GitHub release contains its SHA-256. Physical handset handling remains to be assessed by the player.
