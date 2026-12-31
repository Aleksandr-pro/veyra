#!/usr/bin/env bash
# Development verification only: does not package, publish or sign an APK.
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_PROFILE_RELEASE_LTO="${CARGO_PROFILE_RELEASE_LTO:-off}"
export CARGO_PROFILE_RELEASE_CODEGEN_UNITS="${CARGO_PROFILE_RELEASE_CODEGEN_UNITS:-8}"
export EGL_PLATFORM="${EGL_PLATFORM:-surfaceless}"
export LIBGL_ALWAYS_SOFTWARE="${LIBGL_ALWAYS_SOFTWARE:-1}"
export LP_NUM_THREADS="${LP_NUM_THREADS:-4}"
if command -v spirv-val >/dev/null; then
  for shader in src/engine2/*.spv; do
    spirv-val --target-env vulkan1.0 "$shader"
  done
fi
cargo test --locked --release --features vulkan-lab -- --test-threads=2
cargo build --locked --release --features vulkan-lab --example vulkan_probe --example vulkan_wsi_probe
# Caller must install a real Vulkan ICD or software Vulkan driver and choose it
# via VK_DRIVER_FILES if needed. Validation is deliberately not disabled.
for mode in --world --city; do
  log="$(mktemp)"
  trap 'rm -f "$log"' EXIT
  if ! "${CARGO_TARGET_DIR:-target}/release/examples/vulkan_probe" "$mode" >"$log" 2>&1; then
    cat "$log"; exit 1
  fi
  cat "$log"
  if grep -Ei 'VUID-|Validation Error|SYNC-HAZARD' "$log"; then exit 1; fi
  grep -q 'PASS direct vs GPU indirect RGBA bit-identical' "$log"
  rm -f "$log"
  trap - EXIT
done
# Exercise genuine swapchain present calls on a driver's headless WSI.
log="$(mktemp)"
trap 'rm -f "$log"' EXIT
if ! "${CARGO_TARGET_DIR:-target}/release/examples/vulkan_wsi_probe" >"$log" 2>&1; then
  cat "$log"; exit 1
fi
cat "$log"
if grep -Ei 'VUID-|Validation Error|SYNC-HAZARD' "$log"; then exit 1; fi
grep -q 'PASS poisoned recorder teardown and new presenter' "$log"
rm -f "$log"
trap - EXIT
cargo check --locked --release --target aarch64-linux-android
cargo check --locked --release --target aarch64-linux-android --features vulkan-lab
cargo check --locked --release --target aarch64-linux-android --features android-vulkan-presenter-lab
