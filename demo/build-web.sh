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
# Keep the loader and WebAssembly on the same version across browser reloads.
build=$(python -c 'import uuid; print(uuid.uuid4().hex, end="")')
sed "s/BUILD_ID/$build/g" index.html > web/index.html
