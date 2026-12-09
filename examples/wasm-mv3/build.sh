#!/bin/sh
# Builds the wasm modules and JS glue the demo loads into ./pkg (needs pruvc-rs built and the wasm32 target).
set -e
here=$(cd "$(dirname "$0")" && pwd)
python3 "$here/../../bridge/wasm/build.py" --only split_text,image_shrink --out "$here/pkg"
rm -f "$here"/pkg/*.rs "$here"/pkg/*.foreign.json
