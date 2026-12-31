#!/usr/bin/env bash
# Actual water/planar reflection/glass renderer parity, no APK or release.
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
cargo build --locked --release --features vulkan-lab --example vulkan_surface_probe
exe="${CARGO_TARGET_DIR:-target}/release/examples/vulkan_surface_probe"
if ! "$exe" "${1:-target/vulkan-surface-frames}" >"$log" 2>&1;then cat "$log";exit 1;fi
cat "$log"
if grep -Ei 'VUID-|Validation Error|SYNC-HAZARD' "$log";then exit 1;fi
grep -Fq 'PASS 23 geometry shadow sky water reflection and glass comparison views' "$log"
if ! "$exe" --native-sample 15 >"$log" 2>&1;then cat "$log";exit 1;fi
cat "$log"
if grep -Ei 'VUID-|Validation Error|SYNC-HAZARD' "$log";then exit 1;fi
grep -Fq 'PASS Vulkan-only surface sample: 2073600 RGBA bytes' "$log"
cargo check --locked --release --target aarch64-linux-android --features android-vulkan-material-lab
