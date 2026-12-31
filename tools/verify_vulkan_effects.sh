#!/usr/bin/env bash
# Fixed-tick source-car replays and actual Vulkan particle motion. No APK.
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
cargo build --locked --release --features vulkan-lab --example vulkan_effect_probe
exe="${CARGO_TARGET_DIR:-target}/release/examples/vulkan_effect_probe"
if ! "$exe" "${1:-target/vulkan-effect-frames}" > "$log" 2>&1;then cat "$log";exit 1;fi
cat "$log"
if grep -Ei 'VUID-|Validation Error|SYNC-HAZARD' "$log";then exit 1;fi
grep -Fq 'PASS 9 actual Vulkan particle motion scenarios' "$log"
grep -Eq 'EFFECT_SUMMARY clean-coast .*max_live=0 .*max_pixels=0' "$log"
grep -Eq 'EFFECT_SUMMARY covered-garage .*max_live=0 .*max_pixels=0' "$log"
grep -Eq 'EFFECT_SUMMARY parked-rain .*body_hits=[1-9][0-9]* .*ground_hits=[1-9][0-9]*' "$log"
if ! "$exe" --native-sample 3 > "$log" 2>&1;then cat "$log";exit 1;fi
cat "$log"
if grep -Ei 'VUID-|Validation Error|SYNC-HAZARD' "$log";then exit 1;fi
grep -Fq 'PASS native particle frame 2073600 bytes' "$log"
cargo check --locked --release --target aarch64-linux-android --features android-vulkan-material-lab
