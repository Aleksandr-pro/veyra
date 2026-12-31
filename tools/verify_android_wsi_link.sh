#!/usr/bin/env bash
# Internal linker qualification only; no application package, signing or release.
set -euo pipefail
cd "$(dirname "$0")/.."
ndk="${ANDROID_NDK_HOME:-${ANDROID_NDK_ROOT:-}}"
: "${ndk:?Set the Android NDK directory (tested r27d)}"
case "$(uname -s)" in
  Linux) host=linux-x86_64;;
  Darwin) host=darwin-x86_64;;
  *) echo "Run on Linux or macOS" >&2; exit 1;;
esac
llvm="$ndk/toolchains/llvm/prebuilt/$host/bin"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$llvm/aarch64-linux-android26-clang"
export RUSTFLAGS="${RUSTFLAGS:-} -C link-arg=-Wl,-z,max-page-size=16384 -C link-arg=-Wl,-z,common-page-size=16384"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target/wsi-link}"
for mode in lab default; do
  args=()
  if [[ "$mode" == lab ]]; then args=(--features android-vulkan-presenter-lab); fi
  cargo build --locked --release --target aarch64-linux-android "${args[@]}" --lib
  so="$CARGO_TARGET_DIR/aarch64-linux-android/release/libveyra.so"
  report="$CARGO_TARGET_DIR/$mode-elf.txt"
  "$llvm/llvm-readelf" -h -l -W --dyn-syms -d "$so" >"$report"
  awk '/Machine:.*AArch64/{arch=1}
       /Type:.*DYN/{shared=1}
       /GLOBAL +DEFAULT +[0-9]+ +ANativeActivity_onCreate$/{activity=1}
       $1=="LOAD"{loads++;if($NF!~/^0x(4000|8000|10000|20000|40000|80000|100000|200000)$/)bad=1}
       END{exit !(arch&&shared&&activity&&loads&&!bad)}' "$report"
  if grep -E 'NEEDED.*libvulkan' "$report"; then
    echo "A direct Vulkan loader dependency would break the GLES fallback" >&2; exit 1
  fi
  cp "$so" "$CARGO_TARGET_DIR/libveyra-$mode.so"
  echo "$mode: ARM64, NativeActivity export, 16 KiB aligned, no hard Vulkan loader dependency"
  if command -v sha256sum >/dev/null; then sha256sum "$CARGO_TARGET_DIR/libveyra-$mode.so"; else shasum -a 256 "$CARGO_TARGET_DIR/libveyra-$mode.so"; fi
done
