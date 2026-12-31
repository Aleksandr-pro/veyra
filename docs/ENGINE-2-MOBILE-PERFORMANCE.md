# Engine 2.0 — stage 10I: source-quality mobile throughput

* The continuous city arena prefetches exact existing sector geometry on one
  bounded CPU worker. Predicts only ordinary camera motion, up to ~24 frames
  and 90 m ahead; a teleport is not used as velocity. Max six pending requests,
  max twelve ready sectors / 24 MiB ready memory. Work is keyed by exact sector
  and tier; duplicate requests are suppressed. The render thread never waits
  for the worker and always synchronously generates a required sector if it
  is not ready. GPU uploads still contain only changed sectors. No placeholder
  or lower-quality geometry, and no Vulkan work on that worker thread.
* The source GLES static-shadow refresh rule is restored for the live Vulkan
  backend: preserve the projection and original static casters until the
  camera moves >8 m, the source sun moves >0.018 in the urban region, or a
  region/city residency changes. All dynamic moving cars, gates and grass
  still render each frame into the merged depth overlay with the same
  cached projection. Source shadow preset sizes 512/1024/1536 are restored
  for low/balance/ultra (Ultra remains 1536). All static/dynamic attachments,
  depth pipelines and copies use the selected size. Balance's 1024-square
  merged depth allocation is 4 MiB instead of 9 MiB; low is 1 MiB. This
  matches the original preset rather than reducing quality below source.
* Shared optional driver pipeline cache for creation of original Vulkan
  pipelines, reused on resize. Android stores a bounded local pipeline
  cache in the private application data directory only after validating
  device/vendor/UUID/version. Invalid/unavailable cache data falls back to
  fresh pipelines; no cache or file operation in the gameplay frame loop.
* Device diagnostics display chosen shadow extent together with internal
  and native resolution. If Vulkan fails and falls back to GLES, the stats
  panel explicitly shows GLES FALLBACK rather than a Vulkan FPS claim.

The ordinary moving source-camera WSI test demonstrated static cache reuse
for 34 of 37 actual submissions (previous short test: four hits); no extra
static shadow operation for those hits. The city worker test transfers
exact original bytes, real comparison frames verify unchanged source
opaque and glass pixels across three tier transitions, and reports five
prefetched changed-sector hits in its first run. Independent source resolve
still matches at 1080x540 internal / 1440x720 native. Software Vulkan timings
are not A15 frame rates. Full native ARM64 build/device-test packaging
verification is separate from physical testing; the private test package
has a separate identity/signature and does not overwrite the stable game.
No publication or release tag changes. Physical target verification is the
next gate, not assumed from these checks.
