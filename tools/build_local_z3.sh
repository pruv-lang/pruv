#!/bin/bash
# Build the pinned Z3 (z3-src 503.3.0, runtime 5.3.3.0) once per developer machine, outside the repo,
# so local worktrees can link it instead of rebuilding the vendored copy in every target directory.
#
# Public builds and CI keep the vendored build (pruv-proof's Cargo.toml is unchanged). Only a machine
# that adds the build-script override printed at the end to ~/.cargo/config.toml uses this copy.
# pruv-proof/build.rs fails the build if the linked Z3 is not 5.3.3 or the prebuilt stamp is wrong
# (docs/M3_C4_SPEC.md section 2).
#
# Usage: tools/build_local_z3.sh [PREFIX]   (default PREFIX: ~/.cache/pruv-z3/5.3.3.0)
# The source is the same z3-src crate cargo uses (fetched into the cargo registry). The CMake options
# and compiler flags match what z3-src's build script passes through the cmake crate for a release build.
set -euo pipefail

Z3_SRC_VERSION=503.3.0
Z3_VERSION=5.3.3.0
PREFIX=${1:-$HOME/.cache/pruv-z3/$Z3_VERSION}
export PATH="$HOME/.cargo/bin:$PATH"
REPO=$(cd "$(dirname "$0")/.." && pwd)

case "$(uname -s)-$(uname -m)" in
  Darwin-arm64) TARGET_FLAG="--target=arm64-apple-macosx"; ARCH_DEFS=(-DCMAKE_OSX_ARCHITECTURES=arm64) ;;
  Darwin-x86_64) TARGET_FLAG="--target=x86_64-apple-macosx"; ARCH_DEFS=(-DCMAKE_OSX_ARCHITECTURES=x86_64) ;;
  Linux-*) TARGET_FLAG=""; ARCH_DEFS=() ;;
  *) echo "unsupported host $(uname -s)-$(uname -m)" >&2; exit 2 ;;
esac

# Locate the z3-src source cargo resolved for this workspace (fetches it if missing).
(cd "$REPO/pruvc-rs" && cargo fetch --quiet)
SRC_MANIFEST=$(cd "$REPO/pruvc-rs" && cargo metadata --format-version 1 --locked |
  python3 -c "import json,sys; d=json.load(sys.stdin); print(next(p['manifest_path'] for p in d['packages'] if p['name']=='z3-src' and p['version']=='$Z3_SRC_VERSION'))")
SRC=$(dirname "$SRC_MANIFEST")/z3
test -f "$SRC/CMakeLists.txt" || { echo "z3 source not found at $SRC" >&2; exit 1; }

# The cc crate passes -mmacosx-version-min from the active SDK; mirror it so the archive matches a vendored build.
MINVER=""
if [ "$(uname -s)" = Darwin ]; then
  MINVER="-mmacosx-version-min=${MACOSX_DEPLOYMENT_TARGET:-$(xcrun --show-sdk-version)}"
fi
FLAGS="-ffunction-sections -fdata-sections -fPIC $TARGET_FLAG $MINVER -w"

BUILD=$(mktemp -d "${TMPDIR:-/tmp}/pruv-z3-build.XXXXXX")
trap 'rm -rf "$BUILD"' EXIT
rm -rf "$PREFIX"
cmake -S "$SRC" -B "$BUILD" \
  -DCMAKE_BUILD_TYPE=Release \
  -DCMAKE_INSTALL_PREFIX="$PREFIX" \
  -DCMAKE_C_COMPILER=cc -DCMAKE_CXX_COMPILER=c++ \
  -DCMAKE_C_FLAGS="$FLAGS" -DCMAKE_CXX_FLAGS="$FLAGS" \
  "${ARCH_DEFS[@]}" \
  -DZ3_BUILD_LIBZ3_SHARED=false -DZ3_BUILD_EXECUTABLE=false \
  -DZ3_BUILD_TEST_EXECUTABLES=false -DZ3_ENABLE_EXAMPLE_TARGETS=false > "$BUILD/configure.log"
cmake --build "$BUILD" --config Release --parallel "${JOBS:-$(getconf _NPROCESSORS_ONLN)}" > "$BUILD/build.log"
cmake --install "$BUILD" --config Release > "$BUILD/install.log"

LIBDIR="$PREFIX/lib"; [ -d "$LIBDIR" ] || LIBDIR="$PREFIX/lib64"
HDR="$PREFIX/include/z3_version.h"
GOT=$(awk '/#define Z3_(MAJOR|MINOR|BUILD|REVISION)_(VERSION|NUMBER)/{v=v (v?".":"") $3} END{print v}' "$HDR")
[ "$GOT" = "$Z3_VERSION" ] || { echo "built Z3 $GOT, expected $Z3_VERSION" >&2; exit 1; }
SHA=$(shasum -a 256 "$LIBDIR/libz3.a" | cut -d' ' -f1)
cat > "$PREFIX/PRUV_Z3_STAMP" <<EOF
z3_src=$Z3_SRC_VERSION
z3=$Z3_VERSION
libz3_sha256=$SHA
flags=$FLAGS
EOF

TRIPLE=$(rustc -vV | sed -n 's/^host: //p')
CXXLIB=c++; [ "$(uname -s)" = Linux ] && CXXLIB=stdc++
cat <<EOF
Built Z3 $GOT into $PREFIX (libz3.a sha256 $SHA).
To use it in every local worktree, add this to ~/.cargo/config.toml (not to the repo):

[target.$TRIPLE.z3]
rustc-link-search = ["native=$LIBDIR"]
rustc-link-lib = ["static=z3", "$CXXLIB"]
version_major = "5"
version_minor = "3"
version_patch = "3"
min_supported_major = "4"
min_supported_minor = "13"
min_supported_patch = "3"
prebuilt = "$PREFIX"
EOF
