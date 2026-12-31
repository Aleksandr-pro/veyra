# VEYRA 0.9.6 · Garage / X6 M

A second owned, drivable car in the existing four-bay workshop. The original user-favorite traffic crossover is the starting point, not a substitute model. The source is mk2design's **Lowpoly Generic SUV**, CC BY 4.0; its shape is X6-inspired. This is not a manufacturer-provided scan and no BMW endorsement is implied.

## How to drive it

Open the map → **Мой гараж**, stop and tap **Мой гараж / Выбрать авто** at the top of the display. The X6 is in bay 03; Panther is in bay 02. Select a car to sit in it facing the gate. The unselected car is physically parked, with collision, and the other car remains available. The selection persists privately across Android launches; map travel and reset preserve the active car. X6 has close/far third-person and hood views. The original Panther's cockpit remains available; a detailed manufacturer interior is not claimed for the X6.

## Model and rendering

- The same verified author GLB previously integrated into traffic (SHA-256 `e5c40b808ef9b172b6e6c425a1421b223e395ec16ff08bcaf768f2020debfbb2`). Full exterior: 5,770 triangles, original UVs and corner normals, instead of the decimated traffic geometry. Axles and body scaled to the full-size reference. Wider fender shoulders fit the correct track and tire sizes.
- Original artist's source diffuse/paint masks, previously unused normal and metallic/roughness maps, new dedicated PBR clearcoat/reflection shader, realistic glass and local garage strip reflections. Material maps are adapted to the existing 1024-pixel atlas with padding; no unrelated texture changes.
- New smooth, physically sized 21/22-inch wheels, separate rotating wheels/steering transforms, modeled tire shoulders, tread, wheel barrel, spokes, discs and fixed calipers. Actual load-dependent suspension controls displayed wheel placement.
- Dedicated car shader handles the existing day/night/rain/snow, shadow and local reflection passes; the old world shaders and city traffic renderer are unmodified. New GPU resources load only as the garage is approached or X6 is selected; existing visibility/indexing engine retained.

## Driving reference

[BMW Group, X6 M Competition *Specifications*, October 2019](https://www.press.bmwgroup.com/belux/article/attachment/T0301351FR/439039#page=3): F96 reference dimensions 4,941 × 2,019 × 1,693 mm, wheelbase 2,972 mm, track 1,699/1,688 mm. EU running mass 2,370 kg; 4.4 L V8 twin-turbo rated 460 kW/625 hp and 750 Nm. Eight-speed transmission (5.000, 3.200, 2.143, 1.720, 1.313, 1.000, 0.823, 0.640; final drive 3.154). Tire sizes 295/35 ZR21 and 315/30 ZR22. Manufacturer 0–100: 3.8 s, 0–200: 13.2 s; optional M Driver's Package limit 290 km/h.

Simulation implements per-vehicle weight, yaw inertia, wheel geometry, independent per-wheel grip/combined-slip, AWD center clutch and rear differential, gear ratios, torque curve with turbo response, braking, ABS/TCS, steering lock, load transfer, separate adaptive suspension approximation, tire marks, and original even-fire cross-plane V8 sound synthesis. Centre-of-gravity height, inertial parameters, spring/damper rates, effective rolling radius, friction coefficients and shift timing are estimated game calibration parameters, not confidential factory telemetry or measured road-car data. Sport and drift assistance act on the selected model; the previous Panther's default calibration stays unchanged.

## Credits

- [Lowpoly Generic SUV — mk2design](https://sketchfab.com/3d-models/lowpoly-generic-suv-edc994ad28ed438cb365c0e0389ac177), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Original exterior mesh and artwork from the credited source; modified by VEYRA (axis/scale, full-resolution export, fenders, paint/materials, wheels, shader). Original author also remains credited in the in-game menu.
- [Original Objaverse GLB](https://huggingface.co/datasets/allenai/objaverse/resolve/main/glbs/000-012/edc994ad28ed438cb365c0e0389ac177.glb). Reproducible export: `blender -b --factory-startup -t 2 --python tools/convert_x6.py -- SUV.glb`; `python tools/pack_x6_maps.py SUV.glb`.
- The custom mechanical simulation, wheel geometry, shader and engine sound are original VEYRA code. No third-party car recordings.

## Measured regression and driving validation

Native headless physics, 120 Hz on controlled flat surfaces:

| Scenario | Result |
|---|---:|
| 0–100 km/h | 3.833 s |
| 0–200 km/h | 13.475 s |
| Speed after 85 s of full throttle | 285.15 km/h |
| Dry 100–0 | 35.23 m |
| 40–0 dry / wet / gravel / packed snow / ice | 5.84 / 7.00 / 8.09 / 15.88 / 43.42 m |
| 60 km/h steering exercise, rear slip / body roll | −2.75° / 3.23° |

- Real touch flow: map → garage → picker → X6 → drive out through its existing gate. Departure without collision (impact 0); inactive parked SUV blocks collision correctly. Map/reset and selection preserve the active car. Garage ownership is isolated to the controlled car; the road/world source file is byte-identical to 0.9.5.
- All 167 Rust tests passed, including entire original regression suite and model, garage, wet/snow, V8 spectral and selection persistence checks.
- Android ARM64 Rust target type-check passed. Native EGL captures exercise front, side, driving, real garage, selection menu, night and rainy city. Physical Android FPS, installation and real-car handling are not measured by these tests.
- Original Panther outside the garage: 1440×720 native control captures (start, moving cockpit, city street, winter road) are pixel-for-pixel identical to stable 0.9.5; no changes to city/terrain/road meshes, old shaders, existing traffic or original car model.
