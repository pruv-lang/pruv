#!/bin/sh
# LG-4 (tests/llvm_lto.py): macOS linker driver for `rustc -C linker-plugin-lto`. Links with the system ld64 and the
# libLTO of the bitcode clang (`--pruv-lto-lib=PATH`, same LLVM major as rustc), run through the clang named by
# `--pruv-cc=PATH`. rustc's own ld64.lld also links, but its LTO output loses the unwind info of the Rust frames
# (every panic aborts with "failed to initiate panic, error 5"), so it is not used. rustc passes the GNU-style
# `-Wl,-plugin-opt=...` which ld64 does not know: mcpu becomes `-mllvm -mcpu=CPU` (gen.ll functions carry no
# target-cpu attribute; without the LTO CPU they get other target features than the Rust callers and are never
# inlined), the rest is dropped.
cc=
lib=
n=$#
i=0
while [ $i -lt $n ]; do
  a=$1; shift; i=$((i + 1))
  case $a in
    --pruv-cc=*) cc=${a#--pruv-cc=} ;;
    --pruv-lto-lib=*) lib=${a#--pruv-lto-lib=} ;;
    -Wl,-plugin-opt=*)
      c=$(printf '%s' "$a" | sed -n 's/.*-plugin-opt=mcpu=\([^,]*\).*/\1/p')
      [ -n "$c" ] && set -- "$@" "-Wl,-mllvm,-mcpu=$c" ;;
    *) set -- "$@" "$a" ;;
  esac
done
[ -n "$cc" ] && [ -n "$lib" ] || { echo "lto_cc_darwin.sh: needs --pruv-cc=PATH and --pruv-lto-lib=PATH" >&2; exit 2; }
# The system ld64 by absolute path (not whatever linker the bitcode clang defaults to), and the libLTO path as its own
# argument (`-Wl,` would split a path holding a comma).
ld=$(xcrun -f ld 2>/dev/null)
[ -x "$ld" ] || ld=/usr/bin/ld
exec "$cc" "$@" "--ld-path=$ld" -Xlinker -lto_library -Xlinker "$lib"
