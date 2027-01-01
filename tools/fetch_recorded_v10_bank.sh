#!/usr/bin/env bash
# Retrieve only the two free GameAudioGDC 2019 source recordings from a
# publisher-listed mirror and build a private, game-only audio bank.
# License: https://sonniss.com/gdc-bundle-license/
# Do not distribute the originals or derived bank separately from the game.
set -euo pipefail
umask 077
root="$(cd "$(dirname "$0")/.." && pwd)"
[[ $# == 1 ]] || { echo "Usage: $0 /absolute/private/output/bank.pcm" >&2; exit 2; }
out="$(realpath -m "$1")"
case "$out" in
    "$root"|"$root/"*) echo "Licensed recording bank must be outside the source checkout" >&2; exit 1 ;;
esac
mkdir -p "$(dirname "$out")"
work="$(mktemp -d "$(dirname "$out")/.veyra-recorded-v10.XXXXXXXX")"
trap 'rm -rf -- "$work"' EXIT
base='https://ftpmirror.your.org/pub/misc/sonniss2019/individual/Pole%20Position%20-%20Lamborghini%20Huracan%202014'
names=(
    lamborghini_huracan_t10_ext_bys_gearshifts_left_turn_point_XY_MKH8040.wav
    lamborghini_huracan_t12_ext_start_idle_blips_off_XY_RSM191.wav
)
hashes=(
    3cc48a72de6089d39189a24dde7bcf5efb820c707627b9f2bb1ddfe6dd26cde6
    ebf1fa3fdb6118b46deeaad7d37b3eb756efa43f70a8cfccfe5b9108a798aed7
)
for i in "${!names[@]}"; do
    name="${names[$i]}"
    curl --fail --silent --show-error --location --max-redirs 3 \
        --proto '=https' --proto-redir '=https' --connect-timeout 30 \
        --max-time 240 --retry 2 --retry-delay 2 \
        --output "$work/$name" "$base/$name"
    printf '%s  %s\n' "${hashes[$i]}" "$work/$name" | sha256sum -c -
done
"${PYTHON:-python3}" "$root/tools/prepare_recorded_v10.py" "$work" "$work/bank.pcm"
test -s "$work/bank.pcm"
mv -f -- "$work/bank.pcm" "$out"
echo "Prepared private finished-game input: $out"
