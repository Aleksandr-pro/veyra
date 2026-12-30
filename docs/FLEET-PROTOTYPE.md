# Experimental fleet platform (not a stable release)

This branch adds three **original approximate exterior prototypes**, not downloaded factory meshes, scans or exact reproductions. The existing SDC PERFORMANCE CC BY 4.0 Huracán remains unchanged in visual quality and available camera views. The three new cars have two third-person views only. No cabin model or ripped assets are included. See [attribution](../assets/vehicles/FLEET-ATTRIBUTION.md).

The four-bay garage has a persistent vehicle selector when parked nearby; inactive vehicles occupy their own assigned bays and are physical obstacles. Every car has an individual AWD drivetrain, gearing, axle loading, springs, damping, braking, tire interaction, sound profile and chase-camera offset. The BMW and Toyota masses are reference running weights including driver; the Mercedes mass and most suspension/tire/aero parameters are engineering estimates, not factory measurements. The V10, petrol V8, inline-six and diesel V8 sounds are original synthesis.

## Repeatable simulation (not road-test measurements)
```
cargo test --locked --release -- --nocapture
```
90 tests passed, including acceleration and garage-clearance tests. Simulated full-throttle flat dry tarmac:

| Vehicle | 0–100 km/h | 0–200 km/h | Terminal km/h |
| --- | ---: | ---: | ---: |
| Black Panther | 2.700 s | 6.625 s | 366.77 |
| BMW M5 F90 Competition | 3.425 s | 10.817 s | 247.28 |
| Mercedes S 500 4MATIC | 4.950 s | 17.825 s | 246.88 |
| Land Cruiser 200 4.5 diesel | 9.408 s | 85.400 s | 200.82 |

All four vehicles drove into their garage bays in the simulation with zero impacts. Nine real game-rendered stills at 1440×720 successfully completed with no GL error under the host software renderer. Actual Android performance, audio and touch interactions remain unverified on a physical phone. Prototype visuals are illustrative; user review is required before treating these models as release-quality.
