#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"

target=wasm32-unknown-unknown
cargo +1.99.1 build --target "$target" --release --target-dir target
wasm-bindgen --target web --out-dir web --out-name app \
    "target/$target/release/rune_expressive_demo.wasm"

# Use the font files from the same Rune checkout that Cargo built.
assets=$(cargo +1.99.1 metadata --format-version 1 --locked --offline --filter-platform "$target" | python -c '
import json, pathlib, sys
rune = next(p for p in json.load(sys.stdin)["packages"] if p["name"] == "rune")
print((pathlib.Path(rune["manifest_path"]).parent / "assets/web").as_posix(), end="")
')
cp "$assets"/Inter-{Regular,Medium,SemiBold}.ttf web/
cp "$assets/../Inter-LICENSE.txt" web/
cp ../LICENSE ../NOTICE web/
cp playground.js web/
# Both hosts need the palette before WebAssembly starts. Publish it with the
# same build ID as the loader so a reload can't mix different versions.
python - <<'PY'
from pathlib import Path
import re, uuid

source = Path('src/theme.rs').read_text(encoding='utf-8')
pairs = re.findall(r'\b(\w+):\s*pair\("(#[\da-f]{6})",\s*"(#[\da-f]{6})"\)', source, re.I)
if not pairs or len(pairs) != source.count('pair('):
    raise ValueError('Invalid playground theme pair in src/theme.rs')
roles = [f'  --rune-{role.replace("_", "-")}: light-dark({day}, {night});' for role, day, night in pairs]
Path('web/theme.css').write_text(':root {\n' + '\n'.join(roles) + '\n}\n', encoding='utf-8')
html = Path('index.html').read_text(encoding='utf-8')
Path('web/index.html').write_text(html.replace('BUILD_ID', uuid.uuid4().hex), encoding='utf-8')
PY
