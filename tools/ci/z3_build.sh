#!/bin/bash
# Build the vendored z3 (z3-src) once and pack it as a library that any CI job can link (tools/ci/z3_lib.sh).
# Run by .github/workflows/z3-lib.yml, on the oldest runner generation whose jobs link the result.
#
# cargo compiles z3-sys alone, exactly as a vendored build does; the archive holds its headers and library and what
# the build script of z3-sys told cargo (link libraries, versions). This file is part of the name of the archive: any
# change here needs a new one (see tools/ci/z3_lib.sha256).
#
# Usage: tools/ci/z3_build.sh OUTPUT_DIR
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
mkdir -p "$1"
output=$(cd "$1" && pwd)
name=$("$root/tools/ci/z3_lib.sh" name)
cd "$root/pruvc-rs"

# The C runtime that CI links the compiler with on Windows (.github/actions/toolchain).
case $name in *windows-msvc*) export RUSTFLAGS="-C target-feature=+crt-static" ;; esac

# A short path: the Visual Studio build of z3 nests deeply.
work=${RUNNER_TEMP:-/tmp}/z3-work
if command -v cygpath > /dev/null; then work=$(cygpath -u "$work"); fi
rm -rf "$work"
target=$work/target
stage=$work/stage
cargo build --release --locked -p z3-sys --target-dir "$target"
out=$(ls -d "$target"/release/build/z3-sys-*/out)
log=$out/../output

version=$(sed -En 's/^#define Z3_FULL_VERSION[^0-9]*([0-9.]+).*/\1/p' "$out/include/z3_version.h")
[ -n "$version" ] || { echo "no Z3 version in $out/include/z3_version.h" >&2; exit 1; }
crate=$(tr -d '\r' < Cargo.lock | grep -A1 '^name = "z3-src"$' | sed -En 's/^version = "(.*)"/\1/p')

mkdir -p "$stage/lib"
cp -R "$out/include" "$stage/"
# CMake installs into lib or lib64 depending on the system.
cp "$out"/lib*/*z3* "$stage/lib/" 2>/dev/null || true
library=$(ls "$stage"/lib/libz3.a "$stage"/lib/libz3-static.lib 2>/dev/null | head -1)
[ -n "$library" ] || { echo "no static Z3 library under $out" >&2; exit 1; }

links=$(tr -d '\r' < "$log" | sed -En 's/^cargo::?rustc-link-lib=(.*)$/"\1"/p' | paste -sd, -)
[ -n "$links" ] || { echo "z3-sys named no library to link" >&2; exit 1; }
{
  echo "rustc-link-lib = [$links]"
  tr -d '\r' < "$log" | sed -En 's/^cargo::?((version|min_supported)_[a-z]+)=([0-9]+)$/\1 = "\3"/p'
} > "$stage/metadata.toml"
printf 'z3_src=%s\nz3=%s\nlibz3_sha256=%s\n' "$crate" "$version" \
  "$(sha256sum "$library" | cut -d' ' -f1)" > "$stage/PRUV_Z3_STAMP"
cat "$stage/metadata.toml" "$stage/PRUV_Z3_STAMP"

tar -czf "$output/$name" -C "$stage" include lib metadata.toml PRUV_Z3_STAMP
ls -l "$output/$name"
rm -rf "$work"
