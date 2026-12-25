#!/bin/bash
# Windows CI: keep the vendored z3 (z3-src) as one prebuilt static library that any job can link.
#
# cmake's Visual Studio generator ignores compiler launchers, so sccache cannot keep z3's objects as it does on macOS
# and Linux. `build` lets cargo compile z3-sys alone, exactly as a vendored build does, and copies the result to
# PREFIX; `use` selects it with a build-script override in CARGO_HOME/config.toml. pruv-proof/build.rs checks the
# version, the stamp and the archive hash (docs/M3_C4_SPEC.md section 2).
#
# Usage: tools/ci/z3_windows.sh build|use PREFIX   (PREFIX as C:/dir)
set -euo pipefail
prefix=$2
cd "$(dirname "$0")/../../pruvc-rs"

case $1 in
  build)
    target="$RUNNER_TEMP/z3-build"
    cargo build --release --locked -p z3-sys --target-dir "$target"
    out=$(ls -d "$(cygpath "$target")"/release/build/z3-sys-*/out)
    version=$(sed -n 's/^#define Z3_FULL_VERSION[^0-9]*\([0-9.]*\).*/\1/p' "$out/include/z3_version.h")
    [ -n "$version" ] || { echo "no Z3 version in $out/include/z3_version.h" >&2; exit 1; }
    crate=$(cargo metadata --format-version 1 --locked |
      python -c "import json,sys; print(next(p['version'] for p in json.load(sys.stdin)['packages'] if p['name']=='z3-src'))")
    rm -rf "$prefix"
    mkdir -p "$prefix"
    cp -r "$out/include" "$out/lib" "$prefix/"
    # What z3-sys tells the crates above it: its version and the oldest version it supports.
    sed -n 's/^cargo:\(\(version\|min_supported\)_[a-z]*\)=\([0-9]*\)\r*$/\1 = "\3"/p' "$out/../output" > "$prefix/metadata.toml"
    printf 'z3_src=%s\nz3=%s\nlibz3_sha256=%s\n' "$crate" "$version" \
      "$(sha256sum "$prefix/lib/libz3-static.lib" | cut -d' ' -f1)" > "$prefix/PRUV_Z3_STAMP"
    rm -rf "$(cygpath "$target")"
    ;;
  use)
    {
      echo "[target.x86_64-pc-windows-msvc.z3]"
      echo "rustc-link-search = [\"native=$prefix/lib\"]"
      echo 'rustc-link-lib = ["static=libz3-static"]'
      cat "$prefix/metadata.toml"
      echo "prebuilt = \"$prefix\""
    } >> "$(cygpath "${CARGO_HOME:-$USERPROFILE/.cargo}")/config.toml"
    cat "$prefix/PRUV_Z3_STAMP"
    ;;
  *) echo "usage: $0 build|use PREFIX" >&2; exit 2 ;;
esac
