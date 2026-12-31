#!/usr/bin/env bash
# Actual vehicle/traffic/dynamic depth parity, no APK/release.
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_PROFILE_RELEASE_LTO="${CARGO_PROFILE_RELEASE_LTO:-off}"
export CARGO_PROFILE_RELEASE_CODEGEN_UNITS="${CARGO_PROFILE_RELEASE_CODEGEN_UNITS:-8}"
export EGL_PLATFORM="${EGL_PLATFORM:-surfaceless}"
export LIBGL_ALWAYS_SOFTWARE="${LIBGL_ALWAYS_SOFTWARE:-1}"
export LP_NUM_THREADS="${LP_NUM_THREADS:-4}"
before="$(mktemp)";log="$(mktemp)"
trap 'rm -f "$before" "$log"' EXIT
sha256sum src/engine2/vulkan/material_shaders/* > "$before"
python3 tools/port_vulkan_materials.py --compile
sha256sum -c "$before"
cargo test --locked --release --features vulkan-lab -- --test-threads=2
cargo build --locked --release --features vulkan-lab --example vulkan_vehicle_probe
exe="${CARGO_TARGET_DIR:-target}/release/examples/vulkan_vehicle_probe"
if ! "$exe" "${1:-target/vulkan-vehicle-frames}" >"$log" 2>&1;then cat "$log";exit 1;fi
cat "$log"
if grep -Ei 'VUID-|Validation Error|SYNC-HAZARD' "$log";then exit 1;fi
grep -Fq 'PASS 11 actual vehicle, traffic and dynamic-shadow comparison views' "$log"
grep -Fq 'MOTION panther-coast samples=4 static_cache_hits=4' "$log"
grep -Fq 'MOTION city-day samples=4 static_cache_hits=4' "$log"
if ! "$exe" --native-sample 8 >"$log" 2>&1;then cat "$log";exit 1;fi
cat "$log"
if grep -Ei 'VUID-|Validation Error|SYNC-HAZARD' "$log";then exit 1;fi
grep -Fq 'PASS Vulkan-only vehicle sample 2073600 RGBA bytes' "$log"
cargo check --locked --release --target aarch64-linux-android --features android-vulkan-material-lab
