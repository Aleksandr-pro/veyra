# VEYRA 0.9.0 — Cockpit UI

The mobile interface is rebuilt around four owner-provided visual references.
Only HUD, its render bindings, pause/settings layout, matching touch targets
and capture/test entrypoints change. Car physics, camera behavior, scene
lighting, world models, textures, sounds and the existing update system are
unchanged. The permanent Android package and signing certificate remain the
same; versionCode increases to 38.

- The driving HUD features a translucent circular RPM scale, lighted
  tachometer ticks and actual needle, real speed/gear/engine RPM and
  boost level, blue SPORT and orange DRIFT buttons, and a textured
  vector steering-wheel rim with gradient lighting and rotating spokes.
  Arrow steering retains the existing gestures. Throttle and brake
  indicators fill according to actual input; the handbrake remains usable.
  The compact cockpit view uses a smaller overlay.
- The minimap retains real roads and pins, adds compass bearings and a
  shortcut for the nine actual map locations. The stats toggle enables
  measured FPS and its derived average frame time. No fake badges, race
  lap counts, battery state or invented ABS/ESP status.
- The tiled pause screen includes Continue, Drift Pad, world map,
  weather, graphics quality, sound, statistics, vibration, controls,
  camera and the existing in-app update button. The weather preview
  samples the existing rendered scene in the UI shader, without a
  second world pass or new textures. All controls are functional.
- The settings screen contains the actual steering-style and assistance
  selectors, sensitivity segments, a graph of the real response function,
  help text and explicit reset/back actions. The original persisted
  control preferences remain valid.
- Touch hit targets and painted rectangles share the same responsive
  layout. Layouts are checked for 1040×720, 1280×800, 1440×720 and
  1728×720 logical coordinates; the original pedal/wheel math is untouched.
  HUD meshes remain within the 32K-vertex test budget.

Native EGL captures: hud-wheel (presentation pose at 124 km/h with gas input),
hud-arrows, ui-pause, ui-controls, and winter-reference. The vehicle state in
the first two presentation captures is explicitly chosen for HUD evaluation;
they are not a timed driving benchmark or a claim of measured acceleration.

Validation of the interface preview:
- Actual software EGL captures at full and narrow landscape sizes, including
  both steering modes and the live weather tile.
- The 520×275 unobstructed region of the previous winter reference frame
  matches byte-for-byte (143,000 world pixels); HUD pixels intentionally
  differ.
- Software EGL port benchmark (1440×720, 24 frames, same machine): 0.8.9
  115.8 ms/frame versus 0.9.0 120.3 ms/frame. Submitted world triangles
  (324,170), draw count (123), city GPU geometry (14,076,430 bytes) and
  static world GPU geometry (109,563,046 bytes) are unchanged.
  Physical Android FPS and on-device UI interaction remain unmeasured.
