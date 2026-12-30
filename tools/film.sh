#!/usr/bin/env bash
# Linux Mesa EGL + ffmpeg. Records deterministic control input, not a frame-rate benchmark.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p dist
cargo build --release --locked --example capture
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
exe="$(pwd)/target/release/examples/capture"
(cd "$stage" && "$exe" 1280 640 film | ffmpeg -loglevel error -f rawvideo -pix_fmt rgba -s:v 1280x640 -r 24 -i - -vf vflip -pix_fmt yuv420p -preset fast -c:v libx264 -crf 16 -y play.mp4)
ffmpeg -loglevel error -i "$stage/play.mp4" -f f32le -ar 48000 -ac 1 -i "$stage/synth.f32" -c:v copy -c:a aac -b:a 128k -af "afade=t=in:d=0.24,afade=t=out:st=10.6:d=0.4" -movflags +faststart -y dist/VEYRA-drive.mp4
