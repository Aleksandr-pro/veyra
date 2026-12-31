#!/usr/bin/env bash
# Real Vulkan vegetation pass, artistic comparison, wind and depth ablations.
# This diagnostic never creates an APK or changes the default GLES renderer.
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_PROFILE_RELEASE_LTO="${CARGO_PROFILE_RELEASE_LTO:-off}"
export CARGO_PROFILE_RELEASE_CODEGEN_UNITS="${CARGO_PROFILE_RELEASE_CODEGEN_UNITS:-8}"
export LP_NUM_THREADS="${LP_NUM_THREADS:-4}"
before="$(mktemp)";log="$(mktemp)"
trap 'rm -f "$before" "$log"' EXIT
sha256sum src/engine2/vulkan/material_shaders/* > "$before"
python3 tools/port_vulkan_materials.py --compile
sha256sum -c "$before"
cargo test --locked --release --features vulkan-lab -- --test-threads=2
cargo build --locked --release --features vulkan-lab --example vulkan_botanical_probe
exe="${CARGO_TARGET_DIR:-target}/release/examples/vulkan_botanical_probe"
if ! "$exe" "${1:-target/vulkan-botanical-frames}" > "$log" 2>&1; then cat "$log";exit 1;fi
cat "$log"
if grep -Ei 'VUID-|Validation Error|SYNC-HAZARD' "$log"; then exit 1;fi
grep -q 'PASS 9 actual Vulkan botanical before/after views' "$log"
grep -Eq 'BOTANICAL meadow-detail cast_shadow_pixels=[1-9][0-9]+' "$log"
grep -Eq 'BOTANICAL meadow-detail meadow_pixels=[1-9][0-9]+ wind_pixels=[1-9][0-9]+ cache=true' "$log"
if ! "$exe" --native-sample 8 > "$log" 2>&1; then cat "$log";exit 1;fi
cat "$log"
if grep -Ei 'VUID-|Validation Error|SYNC-HAZARD' "$log";then exit 1;fi
grep -Fq 'PASS native botanical frame 2073600 bytes' "$log"
cargo check --locked --release --target aarch64-linux-android --features android-vulkan-material-lab
