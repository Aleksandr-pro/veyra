# Meridian — Traffic Detail · 0.8.3 Preview
Three original vehicle silhouettes (sedan, estate and crossover), nine color/model combinations. No ripped models, manufacturers' logos or third-party vehicle textures.

- Smooth lofted body shell with actual cut wheel openings, rounded wheel shoulders, separate mirrors, door latches, grille, sloped windscreens, painted roof and passenger side windows; original simulated license markings.
- Full-volume black tires with modeled rims, brake disks, hub and spoke relief. Moving wheels roll using distance actually travelled; rear lamp intensity follows deceleration and stationary braking. Running lights depend on time and whether the car is moving; parked vehicles have their lights off.
- New paint clearcoat, tinted glass, rubber, chrome and lens materials in Meridian's existing native GLES shader. No extra texture maps. A small soft contact footprint grounds vehicles in the scene; static parked vehicles cast cached sun shadows.
- The traffic circuit timing, stopping logic and existing collision placements are preserved. Parked vehicle placement is derived from the same deterministic Street layout as the original world barriers.
- Three geometric detail tiers and frustum/distance tests. Shared VBOs, bounded 24-instance batches per model/LOD; no copy of detailed parked car geometry in each city sector. Existing foliage alpha test is moved before expensive lighting (same visual cutout).
- Preview installs separately from 0.8.2. Actual Android FPS still needs testing.
