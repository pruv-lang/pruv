#!/bin/bash
# The z3 that CI links: built once by .github/workflows/z3-lib.yml, kept as an asset of a release of this repository
# and pinned by SHA-256 in tools/ci/z3_lib.sha256, so that no Actions cache eviction or runner image change compiles
# z3 again. tools/build_local_z3.sh is the counterpart for a developer machine.
#
# `use` downloads the asset, checks its hash and selects it with a build-script override in CARGO_HOME/config.toml;
# pruv-proof/build.rs then checks the version, the stamp and the library hash (docs/M3_C4_SPEC.md section 2). It never
# falls back to building z3 (that takes about half an hour): without the pinned library it fails and says why.
#
# Usage: tools/ci/z3_lib.sh name           the asset for this machine and these sources
#        tools/ci/z3_lib.sh tag            the release that holds it
#        tools/ci/z3_lib.sh use PREFIX     unpack it under PREFIX and link it
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
pins=tools/ci/z3_lib.sha256
releases=https://github.com/pruv-lang/pruv/releases/download

fail() { echo "::error::$*" >&2; exit 1; }
lock_version() {
  tr -d '\r' < "$root/pruvc-rs/Cargo.lock" | grep -A1 "^name = \"$1\"\$" | sed -En 's/^version = "(.*)"/\1/p'
}
# What a change of the built library comes from: the z3 sources, what z3-sys reports, the build script and the C flags.
tag() {
  local recipe
  recipe=$({ lock_version z3-sys; cat "$root/tools/ci/z3_build.sh" "$root/pruvc-rs/.cargo/config.toml"; } |
    tr -d '\r' | sha256sum | cut -c1-10)
  echo "z3-lib-$(lock_version z3-src)-$recipe"
}
host() { (cd "$root/pruvc-rs" && rustc -vV) | tr -d '\r' | sed -En 's/^host: (.*)/\1/p'; }
name() {
  local t h
  t=$(tag)
  h=$(host) && [ -n "$h" ] || fail "rustc -vV names no host"
  echo "${t/z3-lib-/z3-}-$h.tar.gz"
}

case ${1:-} in
  tag) tag ;;
  name) name ;;
  use)
    prefix=$2
    if command -v cygpath > /dev/null; then prefix=$(cygpath -m "$prefix"); fi
    asset=$(name)
    url=$releases/$(tag)/$asset
    want=$(tr -d '\r' < "$root/$pins" | awk -v name="$asset" '$2 == name { print $1 }')
    [ -n "$want" ] || fail "no Z3 library is pinned for $asset (the Z3 version or its build options changed, or this" \
      "is a new platform). Run the z3-lib workflow and put its SHA-256 lines into $pins."
    download=$(mktemp -d)
    curl -sSfL --retry 5 --retry-all-errors --connect-timeout 20 --max-time 600 -o "$download/$asset" "$url" ||
      fail "cannot download the pinned Z3 library $url (run the job again if GitHub was unreachable)"
    got=$(sha256sum "$download/$asset" | cut -d' ' -f1)
    [ "$got" = "$want" ] || fail "$url has SHA-256 $got, $pins pins $want; not using it"
    # A directory per library: cargo sees only the override text, so a new library has to have a new path, or a cached
    # z3-sys would keep linking the old one.
    prefix=$prefix/${want:0:16}
    rm -rf "$prefix"
    mkdir -p "$prefix"
    (cd "$prefix" && tar -xzf - < "$download/$asset")
    rm -rf "$download"
    cargo_home=${CARGO_HOME:-$HOME/.cargo}
    if command -v cygpath > /dev/null; then cargo_home=$(cygpath -u "$cargo_home"); fi
    mkdir -p "$cargo_home"
    {
      echo "[target.$(host).z3]"
      echo "rustc-link-search = [\"native=$prefix/lib\"]"
      cat "$prefix/metadata.toml"
      echo "prebuilt = \"$prefix\""
    } >> "$cargo_home/config.toml"
    echo "linking $asset"
    cat "$prefix/PRUV_Z3_STAMP"
    ;;
  *) echo "usage: $0 name|tag|use PREFIX" >&2; exit 2 ;;
esac
