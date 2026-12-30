# VEYRA 0.4.1 · Terrain Experience

Ground-contact and visual development for the native Android game. Original, simulation-based implementation; Forza Horizon is a quality reference only, not a source of code, assets or measured physics.

## References

- FHWA, [Gravel Roads Construction & Maintenance Guide](https://www.fhwa.dot.gov/construction/pubs/ots15002.pdf), guidance on road crown, drainage, loose gravel, rutting, potholes and corrugation.
- Project Chrono, [terrain models](https://api.projectchrono.org/vehicle_terrain.html) and [tire models](https://api.projectchrono.org/wheeled_tire.html), distinction between rigid terrain, handling tires and deformable-soil simulation. VEYRA uses a computationally bounded handling tire approximation inspired by the concepts, **not** a full SCM/FEA/granular solver.
- [Official Forza Horizon 6 wheel tuning](https://support.forza.net/hc/en-us/articles/51642814113427-Forza-Horizon-6-on-Wheel-Advanced-Wheel-Tuning), conceptual reference for the feedback and surface response. No copied Forza materials or telemetry.
- Three [official CC0 Poly Haven photo materials](../assets/terrain/ATTRIBUTION.md), resampled 768×768, normal XY and roughness packed in RGB. The APK bundles the licence credit. Scan scale is approximately 2.0, 2.5 and 1.5 m.

## Physical model

A spatial lookup assigns each tire contact a smoothly varying mixture of asphalt, compacted dirt, loose aggregate, grass and wet mud. The local road-relative station and signed lateral distance are shared with the geometry. The road crown changes drainage; the two ruts vary in depth/lateral centre. Deterministically placed elliptical depressions, ~0.78–1.08 m corrugations and macrovariation are bounded to −0.118 to +0.060 m relative to the previous road level. Outer shoulders descend into the existing terrain. Fine microrelief is independently evaluated on all four tires at the 120 Hz physics step.

Soil mixture changes peak friction, slip stiffness, rolling resistance and shallow effective contact deflection. Wet pockets have up to ~27 mm modeled water depth. Effective sinkage is filtered per wheel, and off-road ABS releases pressure on unloaded wheels rather than braking them to a lock while airborne. Combined slip still uses the original bounded implicit solver. ABS/TCS adjust slip target from the surface-specific longitudinal force curve. The steering assist continues using the weighted under-car estimate; the driver still controls steering and speed. Values are gameplay engineering approximations, not measured soil or vehicle data.

- Base asphalt: unmodified rolling coefficient 0.013; unchanged longitudinal/lateral stiffness and 10.5%/11% targets.
- Packed dirt: lower stiffness than asphalt, reduced grip; loose gravel further increases rolling resistance and targeting slip.
- Wet mud: further reduces available grip; more resistance, puddle spray and filtered shallow deflection.
- Grass on both islands uses a soft-ground response outside the paved way.

The 1001 CV engine, gearbox, body mass and calibrated tarmac handling remain unchanged. At 14 m/s on selected in-world stretches, measured simulation stopping paths: **8.35 m asphalt, 10.57 m dry earth, 15.85 m wet earth**. Peak loaded-wheel slip above 5 m/s: 0.111, 0.159, 0.177 respectively. An earlier wet prototype suffered transient wheel lock and >22 m stopping; filtered sinkage and off-road unloaded-wheel release corrected it. This is a scenario comparison, not a universal measured stopping distance.

## Rendering and feedback

- Actual near road ribbon at about 0.32 m along the route with extra cross sections at ruts. Central-difference normals and shared vertices. Macro geometry and tire query agree at rendered high/low vertices to the validated tolerance, before the small rendering offset, micro displacement and effective sinkage.
- Packed/aggregate/mud PBR-derived texture blending, edge vegetation and 3D stones. Wet highlights are masked by the same spatial collection field used to estimate tire water contact.
- Each tire generates contact-dependent dust/stone emissions or wet spray, capped transient particles. Visible tire marks fade; each wheel's accumulated grime drives local materials on body and wheels. No permanent terrain deformation or fluid simulation is claimed.
- Existing original V10 synthesis preserved; surface mixture adds loose-grain impacts, damped mud noise and water spray. No recorded or copyrighted music.
- Paired LODs across the same 64 m tile keys: 155,952 vs 17,580 dirt triangles for the entire network. Selection based on quality and horizontal distance; high near camera, coarse farther away, exactly one per tile. This reduces distant geometry load, but cannot establish real-phone FPS.

## Repeat

```sh
cargo test --locked --release --no-fail-fast
cargo test --locked --release --test terrain -- --nocapture
cargo build --locked --release --example capture
target/release/examples/capture 1440 720 dirtforest
target/release/examples/capture 1440 720 wetpuddle
target/release/examples/capture 960 480 dirttour
target/release/examples/capture 960 480 wetdirttour
```

The last two commands output raw RGBA video on stdout and synth.f32 in the current folder. They drive the actual game through touch wheel/pedal commands. Physical installation, graphical performance and tactile feedback on the user's Android device are a separate remaining verification.
