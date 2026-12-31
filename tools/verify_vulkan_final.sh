#!/usr/bin/env bash
# Native final composition and WSI verification; not an Android release gate.
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_PROFILE_RELEASE_LTO="${CARGO_PROFILE_RELEASE_LTO:-off}"
export CARGO_PROFILE_RELEASE_CODEGEN_UNITS="${CARGO_PROFILE_RELEASE_CODEGEN_UNITS:-8}"
export LP_NUM_THREADS="${LP_NUM_THREADS:-4}"
before="$(mktemp)"; log="$(mktemp)"
trap 'rm -f "$before" "$log"' EXIT
sha256sum src/engine2/vulkan/material_shaders/* > "$before"
python3 tools/port_vulkan_materials.py --compile
sha256sum -c "$before"
cargo test --locked --release --features vulkan-lab -- --test-threads=2
cargo build --locked --release --features vulkan-lab --example vulkan_final_probe
exe="${CARGO_TARGET_DIR:-target}/release/examples/vulkan_final_probe"
run() {
  if ! "$exe" "$@" > "$log" 2>&1; then cat "$log"; exit 1; fi
  cat "$log"
  if grep -Ei 'VUID-|Validation Error|SYNC-HAZARD' "$log"; then exit 1; fi
}
run "${1:-target/vulkan-final-frames}"
grep -Fq 'PASS 9 Vulkan final composition scenes' "$log"
run --wsi
grep -Fq 'PASS native full composition WSI 16 presented frames, 4 rebuilds' "$log"
run --native-sample 5
grep -Fq 'PASS native composited frame 2073600 RGBA bytes' "$log"
cargo check --locked --release --target aarch64-linux-android --features android-vulkan-material-lab
