#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --lib --locked --release --target wasm32-unknown-unknown
mkdir -p dist
python3 - <<'PY'
from pathlib import Path
from base64 import b64encode
import os
src=Path(os.environ.get('CARGO_TARGET_DIR','target'))/'wasm32-unknown-unknown/release/veyra.wasm'
html=Path('web/index.html').read_text().replace('__BINARY__', b64encode(src.read_bytes()).decode())
Path('dist/VEYRA.html').write_text(html)
PY
