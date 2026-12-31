# Engine 2.0 — stage 8: Dynamic effects

Opt-in Rust/Vulkan particle system over the verified stage 7 botanical
renderer. It deliberately does not alter the shipped GLES renderer, tire
forces, terrain, models, shadow system, textures, weather presets or version.
No APK or stable release.

## Contact and weather behavior
- Four independent contact emitters consume the actual game's 120 Hz wheel
  load, wheel angular velocity / rolling radius, per-wheel surface, local
  chassis velocity including yaw rate, steering, tire rubber intensity,
  wheel height and weather film. Fractional birth rates avoid synchronized
  bursts. Low-load/airborne wheels and normal dry asphalt generate no
  gratuitous dust or smoke. Dry loose soil creates mineral dust and a few
  gravel fragments; alternate quarry/forest colors reflect the surface.
  Wet soil suppresses dry dust and produces water/mud spray. A thin film
  fallback on the older paved roads is conservative; measured puddle/mud
  surface data dominate. Smoke requires real combined slip/friction work,
  not selection of Drift mode. Ice alone creates no powder cloud.
- Wake inheritance, drag, gravity, rising turbulent clouds, directional
  tire spray, particle lifetimes and fade drive a restrained continuous
  plume. No script edits car motion. The volume impression is an analytic
  multilobe translucent optical-thickness model, not a true CFD solver or
  full raymarched density volume.
- Local world-space rain volume follows the player, falls at 5–8.4 m/s
  with lateral wind, recycles on actual terrain and road collisions, and
  fades in/out. Snow uses its distinct low terminal velocity. Garage and
  tunnel shelter suppress precipitation. Rain and launched spray collide
  with a moving conservative two-piece body envelope based on original
  vehicle dimensions and suspension pose; this is not mesh-exact collision.
  Some impacts leave small scattering droplets. No screen-space decorative
  rain or continuous spray from parked tires.
- Traffic mist/spray: use actual simulated driver speed, lane pose and
  source rear-axle position; at most six nearby rolling cars within 48 m.
  No fictitious traffic tire smoke, as those agents do not simulate
  independent tire slip.

## Renderer
One depth-tested, back-to-front sorted instanced draw after opaque scenery,
actors, vegetation and original sea/glazing. Premultiplied alpha (ONE /
ONE_MINUS_SRC_ALPHA); depth writes disabled. Real shared shadow texture
and atmospheric lighting. Shader-generated ellipsoid/cloud and elongated
velocity-aligned streak silhouettes; per-particle soft ground-plane fade
reduces conspicuous intersections without copying the full scene depth.
No full-screen render target, external texture, asset or extra geometric
mesh allocation; existing grain and shade sampled. 64 byte instance ABI,
fixed total storage cap of 1,188 records (76,032 bytes), local weather cap
420, view frustum and distance test before upload. Empty frame records
no particle draw. Fenced diagnostic buffer reused; complete runtime will
require frame-slot ownership and GPU profiling.

## Evidence and limits
See engine2-dynamic-effects-evidence.json and tools/verify_vulkan_effects.sh.
Nine real driving and weather scenarios, four distinct ticks each, exact
repeat frames and same-frame disabled effects. Precipitation and body
hits are measured simulation events; all effect samples were collision-free.
Thirty-six prior botanical PPMs byte-identical. 106 additional consecutive
physics-driven frames at 24 output frames/sec for a private visual
inspection clip, not a live FPS benchmark. Build the opt-in ARM64
library; default ARM64 SHA remains identical. Physical Galaxy A15 speed
is not verified, and the standalone diagnostics do not yet represent full
Vulkan WSI gameplay. Remaining work includes legacy ground-track decal
migration and final postprocessing/HUD, then whole-world runtime integration
and physical profiling. Nothing has been released.
