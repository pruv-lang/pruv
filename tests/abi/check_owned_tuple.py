#!/usr/bin/env python3
"""Exercise R-6p-17 through both host interfaces."""
import argparse
import subprocess
import tempfile
from pathlib import Path

from check_owned_abi import HERE, ROOT, RUNTIME, RUSTC, check_process


def check(work, compiler):
    ll, exe = work / "tuple.ll", work / "caller"

    def run(*args):
        subprocess.run(args, check=True)

    run("clang", "-O2", "-DPRUV_COUNT_ALLOCS", "-DPRUV_RUST_ALLOCATOR", "-c",
        RUNTIME, "-o", work / "runtime.o")
    for flags in ([], ["--no-verify"], ["--trust-callers"]):
        run(compiler, HERE / "winci/src/p12g_tuple.pruv", "--backend", "llvm", "--emit", "ll",
            "-o", ll, *flags, "--rust-bindings", work / "sol.rs", "--owned-header", work / "p12g_tuple.h")
        assert "pruv_g6_" not in ll.read_text()
        run("clang", "-O2", "-DPRUV_COUNT_ALLOCS", "-I", RUNTIME.parent, "-I", work,
            HERE / "winci/c_caller_p12g_tuple.c", ll, RUNTIME, "-o", exe)
        check_process([exe], 0, "", "3 3")
        for mode, balance in [("read_alias", "2 2"), ("row_free", "3 3"), ("mixed", "1 1")]:
            check_process([exe, mode], 0, "", balance)
        for mode in ("inner_fwd", "inner_rev"):
            check_process([exe, mode], 101, "pruv: requires violated: crate::two_rows: overlapping argument storage\n", "3 0")
        check_process([exe, "large"], 0, "", "40002 40002")
        for mode, entry, balance in [("separate", "separate", "1 0"), ("cross", "cross", "2 0"), ("inner", "two_rows", "3 0"),
                                     ("state", "state_alias", "1 0"), ("enum", "enum_alias", "1 0")]:
            check_process([exe, mode], 101, f"pruv: requires violated: crate::{entry}: overlapping argument storage\n", balance)
        for mode, reason, balance in [
            ("row_descriptor", "-1 (len of owned buffer)", "2 0"),
            ("row_bool", "2 (bool 0..=1)", "2 0"),
            ("second", "3 (len of owned buffer)", "2 0"),
            ("utf8", "0 (str UTF-8, byte offset)", "1 0"),
            ("bool", "2 (bool 0..=1)", "1 0"),
        ]:
            check_process([exe, mode], 101, f"pruv: invalid representation: {reason}\n", balance)
        for mode, entry in [("row_alias", "keep_rows"), ("same", "keep_pair"), ("inout", "overlap")]:
            check_process([exe, mode], 101,
                          f"pruv: requires violated: crate::{entry}: overlapping argument storage\n", "2 0")
        if flags == ["--no-verify"]:
            check_process([exe, "requires"], 101, "pruv: requires violated: crate::keep_pair: ok\n", "2 2")
        run("clang", "-O2", "-c", ll, "-o", work / "tuple.o")
        main = work / "main.rs"
        main.write_text("""mod sol;
use sol::pruv_owned::PruvOwned;
fn main() {
    let mixed = sol::keep_mixed(sol::make_mixed());
    assert_eq!((mixed.0.x, mixed.0.y, mixed.1), (-12, 44, (19, false)));
    assert_eq!(mixed.2.as_slice(), b"mix");
    assert_eq!(sol::inspect(&(sol::Coords { x: 31, y: -7 }, (23, true), mixed.2)), 3);
    let text = sol::make_text();
    assert_eq!(sol::read_text(&text), 5);
    assert_eq!(sol::keep_text(text).0.into_string(), "café");
    let pair = (PruvOwned::from_slice(&[255]), PruvOwned::from_slice(&[19, -5]));
    assert_eq!(sol::read_pair(&pair), 2);
    let (bytes, nums) = sol::keep_pair(pair, true);
    assert_eq!(bytes.as_slice(), &[255]);
    assert_eq!(nums.as_slice(), &[19, -5]);
    let arrays = sol::keep_arrays((PruvOwned::from_slice(&[-1i64, 42]), PruvOwned::from_slice(&[65535u16])));
    assert_eq!(arrays.0.as_slice(), &[-1, 42]);
    assert_eq!(arrays.1.as_slice(), &[65535]);
    // The tuple entry still exposes the C mirror for its record-vector field.
    let mut rows = PruvOwned::with_capacity(1);
    rows.push(sol::pruv_elements::Row { valid: true, label: PruvOwned::from_str("row") });
    let data = (rows, PruvOwned::from_slice(&[true, false]));
    assert_eq!(sol::read_rows(&data), 1);
    let data = sol::keep_rows(data);
    assert_eq!(data.0.as_slice()[0].label.as_slice(), b"row");
    assert_eq!(data.1.as_slice(), &[true, false]);
}
""")
        run(RUSTC, "--edition=2021", "-O", main, "-o", exe, "-C", f"link-arg={work / 'tuple.o'}",
            "-C", f"link-arg={work / 'runtime.o'}")
        # LG-LLVM-2: keep_text(..).0.into_string() adopts one runtime buffer, freed by Rust (not counted)
        check_process([exe], 0, "", "9 8")
    # GAPFIX-3C audit: more than 16 components (all empty, then two overlapping) in the nested-buffer helper
    unit = work / "nested_unit.c"
    unit.write_text("""#include <stdint.h>
#include <stdlib.h>
typedef struct { const unsigned char *field0; int64_t n, stride, comp, take; } S;
int pruv_nested_overlap_v1(const S *, int64_t);
int main(void) {
    enum { K = 20 };
    S s[K]; uint64_t blk[3 * 3] = {0};
    for (int i = 0; i < K; i++) s[i] = (S){(const unsigned char *)blk, 0, 24, i, i == 0};
    if (pruv_nested_overlap_v1(s, K)) return 1;
    unsigned char buf[8];
    uint64_t a[3] = {(uint64_t)(uintptr_t)buf, 4, 4}, b[3] = {(uint64_t)(uintptr_t)buf + 2, 4, 4};
    s[18] = (S){(const unsigned char *)a, 1, 24, 18, 1};
    s[19] = (S){(const unsigned char *)b, 1, 24, 19, 0};
    return pruv_nested_overlap_v1(s, K) ? 0 : 2;
}
""")
    run("clang", "-O2", "-I", RUNTIME.parent, unit, RUNTIME, "-o", work / "nested_unit")
    run(work / "nested_unit")
    run(compiler, HERE / "owned_tuple_grow.pruv", "--backend", "llvm", "--emit", "ll",
        "-o", ll, "--no-verify", "--owned-header", work / "grow.h")
    enum_ll = work / "enum.ll"
    run(compiler, HERE / "owned_enum_grow.pruv", "--backend", "llvm", "--emit", "ll",
        "-o", enum_ll, "--no-verify", "--owned-header", work / "enum.h")
    caller = work / "grow.c"
    caller.write_text("""#include "grow.h"
#include "enum.h"
int64_t pruv_abi_grow(void *, int64_t);
int64_t pruv_abi_grow_bytes(Bytes *, int64_t);
int main(int argc, char **argv) {
    if (argc == 1) {
        struct { pruv_owned_v1 a; int64_t n; } p = {{pruv_owned_alloc_v1(1,8,8), 1, 1}, 0};
        pruv_abi_grow(&p, 9);
    } else {
        Bytes p = {.tag = Bytes_Data, .payload.Data.f_b = {pruv_owned_alloc_v1(1,1,1), 1, 1}};
        pruv_abi_grow_bytes(&p, 9);
    }
    return 1;
}
""")
    run("clang", "-O2", "-DPRUV_COUNT_ALLOCS", "-I", RUNTIME.parent, caller, ll, enum_ll, RUNTIME, "-o", exe)
    for argv in ([exe], [exe, "enum"]):
        check_process(argv, 101, "pruv: index out of bounds: 9 (len 2)\n", "1 1")
    print("Owned tuple ABI passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pruvc", type=Path, default=ROOT / "pruvc-rs/target/release/pruvc")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="p12g3_tuple_") as tmp:
        check(Path(tmp), args.pruvc.resolve())
