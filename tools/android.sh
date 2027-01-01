#!/usr/bin/env bash
# Build and sign a local test APK. Pass a prebuilt libveyra.so to skip Cargo.
set -euo pipefail
export LC_ALL=C
root=$(cd "$(dirname "$0")/.." && pwd)
# All permanently signed stable releases include the approved real V10.
# Source-only/local previews can opt out, but no stable synthetic fallback.
recorded=false
if [[ ",${VEYRA_EXTRA_FEATURES:-}," == *",recorded-v10,"* ]]; then
    recorded=true
    : "${VEYRA_RECORDED_V10_BANK:?Set absolute path to private prepared V10 bank}"
    [[ -s "$VEYRA_RECORDED_V10_BANK" ]] || { echo "Missing recorded V10 bank" >&2; exit 1; }
fi
if [[ "${VEYRA_SIDE_BY_SIDE:-0}" != 1 && "$recorded" != true ]]; then
    echo "Stable builds require VEYRA_EXTRA_FEATURES=recorded-v10 and the private prepared bank." >&2
    exit 1
fi
sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}
: "${sdk:?Set ANDROID_HOME to the Android SDK path}"
bt="$sdk/build-tools/${BUILD_TOOLS_VERSION:-35.0.0}"
platform="$sdk/platforms/android-35/android.jar"
[[ -f "$platform" && -x "$bt/aapt2" ]] || {
    echo "Missing SDK platform 35 or build tools in $bt" >&2
    exit 1
}
target="${CARGO_TARGET_DIR:-$root/target}"
output="$target/android"
mkdir -p "$output"
tmp=$(mktemp -d "$output/.build.XXXXXXXX")
trap 'rm -rf "$tmp"' EXIT
if (( $# == 0 )); then
    ndk=${ANDROID_NDK_HOME:-${ANDROID_NDK_ROOT:-}}
    : "${ndk:?Set ANDROID_NDK_HOME or pass a prebuilt libveyra.so}"
    case $(uname -s) in
        Linux) host=linux-x86_64 ;;
        Darwin) host=darwin-x86_64 ;;
        *) echo "Use Linux or macOS for this script." >&2; exit 1 ;;
    esac
    llvm="$ndk/toolchains/llvm/prebuilt/$host/bin"
    # Match the accepted 0.9.7 village device-test configuration: no baked city
    # archive by default; the original optional exact cache remains available.
    if [[ "${VEYRA_COMPILED_CITY:-0}" == 1 ]]; then
        cache="$target/city-cache.bin"
        env -u VEYRA_CITY_CACHE cargo run --manifest-path "$root/Cargo.toml" --target-dir "$target" \
            --locked --release --features asset-baker --example bake_city -- "$cache"
        export VEYRA_CITY_CACHE="$cache"
        # Verify every baked entry against the generator on the release host
        # before cross-linking. No silent fallback in a stable build.
        cargo test --manifest-path "$root/Cargo.toml" --target-dir "$target" \
            --locked --release --lib meridian::stream_mesh::cache::tests::every_baked_entry_matches_original_when_archive_is_enabled -- --nocapture
        sha256sum "$cache"
    fi
    export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$llvm/aarch64-linux-android26-clang"
    export RUSTFLAGS="${RUSTFLAGS:-} -C link-arg=-Wl,-z,max-page-size=16384 -C link-arg=-Wl,-z,common-page-size=16384"
    cargo build --manifest-path "$root/Cargo.toml" --target-dir "$target" \
        --lib --locked --release --features "android-vulkan-live${VEYRA_EXTRA_FEATURES:+,${VEYRA_EXTRA_FEATURES}}" --target aarch64-linux-android
    so="$target/aarch64-linux-android/release/libveyra.so"
    reader="$llvm/llvm-readelf"
elif (( $# == 1 )); then
    so=$1
    reader=${READELF:-readelf}
else
    echo "Usage: $0 [path/to/libveyra.so]" >&2
    exit 2
fi

# A 16 KiB aligned ZIP entry cannot fix 4 KiB aligned ELF load segments.
"$reader" -h -l -W --dyn-syms "$so" > "$tmp/elf"
awk '
    /Machine:.*AArch64/ { arch=1 }
    /Type:.*DYN/ { shared=1 }
    /GLOBAL +DEFAULT +[0-9]+ +ANativeActivity_onCreate$/ { activity=1 }
    $1=="LOAD" { loads++; if ($NF !~ /^0x(4000|8000|10000|20000|40000|80000|100000|200000)$/) invalid=1 }
    END { exit !(arch && shared && activity && loads && !invalid) }
' "$tmp/elf" || {
    echo "Expected an ARM64 shared library exporting ANativeActivity_onCreate with 16 KiB or higher alignment." >&2
    exit 1
}
# Also guard the prebuilt-library path: a feature flag or credits alone
# cannot prove the actual sampled engine has been linked.
if [[ "$recorded" == true ]]; then
    python3 - "$so" "$VEYRA_RECORDED_V10_BANK" <<'PY'
import sys
from pathlib import Path
bank=Path(sys.argv[2]).read_bytes()
assert bank[:8]==b"VEYRV10R" and len(bank)>100000
assert bank in Path(sys.argv[1]).read_bytes(), "Recorded V10 bank missing from native library"
PY
fi

"$bt/aapt2" compile --dir "$root/android/res" -o "$tmp/res.zip"
# Include third-party asset and library attribution even when the APK is shared standalone.
mkdir -p "$tmp/credits"
cp "$root/assets/vehicles/huracan/ATTRIBUTION.md" "$tmp/credits/Huracan-ATTRIBUTION.md"
cp "$root/assets/terrain/ATTRIBUTION.md" "$tmp/credits/Terrain-ATTRIBUTION.md"
cp "$root/assets/rural/ATTRIBUTION.md" "$tmp/credits/Rural-ATTRIBUTION.md"
cp "$root/assets/workshop/ATTRIBUTION.md" "$tmp/credits/Workshop-ATTRIBUTION.md"
cp "$root/assets/taiga/ATTRIBUTION.md" "$tmp/credits/Taiga-ATTRIBUTION.md"
cp "$root/assets/earth/ATTRIBUTION.md" "$tmp/credits/Earth-ATTRIBUTION.md"
cp "$root/assets/quarry/ATTRIBUTION.md" "$tmp/credits/Quarry-ATTRIBUTION.md"
cp "$root/assets/winter/ATTRIBUTION.md" "$tmp/credits/Winter-ATTRIBUTION.md"
cp "$root/assets/meridian/ATTRIBUTION.md" "$tmp/credits/Meridian-ATTRIBUTION.md"
if [[ -f "$root/assets/pedestrians/ATTRIBUTION.md" ]]; then cp "$root/assets/pedestrians/ATTRIBUTION.md" "$tmp/credits/Pedestrians-ATTRIBUTION.md"; fi
cp "$root/assets/miniz-oxide-LICENSE.txt" "$tmp/credits/"
cp "$root/assets/adler2-LICENSE.txt" "$tmp/credits/"
if [[ ",${VEYRA_EXTRA_FEATURES:-}," == *",astc-dedup,"* ]]; then
    cp "$root/assets/astc-decode-LICENSE.txt" "$tmp/credits/"
    cp "$root/docs/ASTC_RELEASE.md" "$tmp/credits/ASTC-ATTRIBUTION.md"
fi
if [[ ",${VEYRA_EXTRA_FEATURES:-}," == *",recorded-v10,"* ]]; then
    cp "$root/docs/RECORDED_V10.md" "$tmp/credits/Huracan-recordings-ATTRIBUTION.md"
fi
manifest="$root/android/AndroidManifest.xml"
apk_name=veyra-arm64.apk
# Alternate package for testing alongside an existing alpha with a different signer.
# The normal package, application and signing options are unchanged.
if [[ "${VEYRA_SIDE_BY_SIDE:-0}" == 1 ]]; then
    manifest="$tmp/preview-manifest.xml"
    # Version-specific preview package avoids certificate conflicts even
    # if a fresh test environment no longer has the previous alpha key.
    version=$(sed -n 's/.*android:versionName="\([^"]*\)".*/\1/p' "$root/android/AndroidManifest.xml")
    suffix=$(printf '%s' "$version" | tr -cd '0-9')
    [[ -n "$suffix" ]] || { echo "Missing preview version" >&2; exit 1; }
    label="VEYRA $version Preview"
    if [[ -n "${VEYRA_DEVICE_TEST_ID:-}" ]]; then
        [[ "$VEYRA_DEVICE_TEST_ID" =~ ^[a-z0-9_]{1,48}$ ]] || { echo "Invalid device-test suffix" >&2; exit 1; }
        suffix="${suffix}_${VEYRA_DEVICE_TEST_ID}"
        label="${VEYRA_DEVICE_TEST_LABEL:-VEYRA Engine 2 Test}"
        [[ "$label" =~ ^[A-Za-z0-9\ ]{1,32}$ ]] || { echo "Invalid test application label" >&2; exit 1; }
    fi
    sed -e "s/package=\"kz.veyra.drive\"/package=\"kz.veyra.drive.preview.v$suffix\"/" \
        -e "s/android:authorities=\"kz.veyra.drive.updates\"/android:authorities=\"kz.veyra.drive.preview.v$suffix.updates\"/" \
        -e "s/android:label=\"VEYRA\"/android:label=\"$label\"/" \
        "$root/android/AndroidManifest.xml" > "$manifest"
    apk_name=veyra-preview-arm64.apk
    if [[ -n "${VEYRA_DEVICE_TEST_ID:-}" ]]; then apk_name=veyra-engine2-device-test-arm64.apk; fi
fi
# Direct-download Preview can optionally use Android's supported extracted
# native library packaging. It reduces transfer size without reducing texture
# quality. Installed size is larger; the ELF is still verified at 16 KiB.
zip_level=-0
if [[ "${VEYRA_COMPRESSED_NATIVE:-0}" == 1 ]]; then
    sed 's/android:extractNativeLibs="false"/android:extractNativeLibs="true"/' "$manifest" > "$tmp/compressed-manifest.xml"
    manifest="$tmp/compressed-manifest.xml"
    zip_level=-9
fi
"$bt/aapt2" link -I "$platform" --manifest "$manifest" \
    -A "$tmp/credits" -o "$tmp/base.apk" "$tmp/res.zip"
# A small Java wrapper hosts the update dialogs; the native engine stays
# in libveyra.so. Compile against the pinned Android SDK and dex it.
mkdir -p "$tmp/classes" "$tmp/dex"
mapfile -t java_sources < <(find "$root/android/src" -type f -name '*.java' | sort)
javac -encoding UTF-8 --release 8 -classpath "$platform" \
    -d "$tmp/classes" "${java_sources[@]}"
jar cf "$tmp/updater.jar" -C "$tmp/classes" .
"$bt/d8" --min-api 26 --lib "$platform" --output "$tmp/dex" "$tmp/updater.jar"
cp "$tmp/dex/classes.dex" "$tmp/classes.dex"
(cd "$tmp" && zip -q -9 -X base.apk classes.dex)
mkdir -p "$tmp/lib/arm64-v8a"
cp "$so" "$tmp/lib/arm64-v8a/libveyra.so"
(cd "$tmp" && zip -q "$zip_level" -X base.apk lib/arm64-v8a/libveyra.so)
"$bt/zipalign" -P 16 4 "$tmp/base.apk" "$tmp/aligned.apk"

# Never publish a stable package with an ephemeral debug key.
if [[ "${VEYRA_SIDE_BY_SIDE:-0}" == 1 ]]; then
    keystore="${XDG_CONFIG_HOME:-$HOME/.config}/veyra/debug.p12"
    if [[ ! -f "$keystore" ]]; then
        (umask 077
         mkdir -p "$(dirname "$keystore")"
         keytool -genkeypair -keystore "$keystore" -storetype PKCS12 -storepass android \
            -keypass android -alias veyra -keyalg RSA -keysize 2048 -validity 10000 \
            -dname "CN=Veyra Test, O=Local Development")
    fi
    "$bt/apksigner" sign --ks "$keystore" --ks-key-alias veyra --ks-pass pass:android \
        --v4-signing-enabled false --out "$tmp/signed.apk" "$tmp/aligned.apk"
else
    : "${VEYRA_RELEASE_KEYSTORE:?Permanent release signing file required}"
    : "${VEYRA_RELEASE_STOREPASS:?Permanent release signing password required}"
    [[ -f "$VEYRA_RELEASE_KEYSTORE" ]] || { echo "Missing release keystore" >&2; exit 1; }
    "$bt/apksigner" sign --ks "$VEYRA_RELEASE_KEYSTORE" --ks-key-alias veyra \
        --ks-pass env:VEYRA_RELEASE_STOREPASS --key-pass env:VEYRA_RELEASE_STOREPASS \
        --v4-signing-enabled false --out "$tmp/signed.apk" "$tmp/aligned.apk"
    # A replaced secret cannot silently create an incompatible update.
    "$bt/apksigner" verify --print-certs "$tmp/signed.apk" | grep -F \
        "Signer #1 certificate SHA-256 digest: a56ec36775d0e9c9b3a51f86f19436740a7b45bfaab544e876e6a1b510814d0c" >/dev/null
fi
"$bt/zipalign" -c -P 16 4 "$tmp/signed.apk"
"$bt/apksigner" verify --verbose "$tmp/signed.apk"
mv "$tmp/signed.apk" "$output/$apk_name"
echo "APK: $output/$apk_name"
