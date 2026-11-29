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
    for flag in ("--no-verify", "--trust-callers"):
        run(compiler, HERE / "winci/src/p12g_tuple.pruv", "--backend", "llvm", "--emit", "ll",
            "-o", ll, flag, "--rust-bindings", work / "sol.rs", "--owned-header", work / "p12g_tuple.h")
        assert "pruv_g6_" not in ll.read_text()
        run("clang", "-O2", "-DPRUV_COUNT_ALLOCS", "-I", RUNTIME.parent, "-I", work,
            HERE / "winci/c_caller_p12g_tuple.c", ll, RUNTIME, "-o", exe)
        check_process([exe], 0, "", "3 3")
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
                          f"pruv: requires violated: crate::{entry}: inout argument overlaps another argument\n", "2 0")
        if flag == "--no-verify":
            check_process([exe, "requires"], 101, "pruv: requires violated: crate::keep_pair: ok\n", "2 2")
        run("clang", "-O2", "-c", ll, "-o", work / "tuple.o")
        main = work / "main.rs"
        main.write_text("""mod sol;
use sol::pruv_owned::PruvOwned;
fn main() {
    let text = sol::make_text();
    assert_eq!(sol::read_text(&text), 5);
    assert_eq!(sol::keep_text(text).0.into_string().unwrap(), "café");
    let pair = (PruvOwned::from_slice(&[255]), PruvOwned::from_slice(&[19, -5]));
    assert_eq!(sol::read_pair(&pair), 2);
    let (bytes, nums) = sol::keep_pair(pair, true);
    assert_eq!(bytes.as_slice(), &[255]);
    assert_eq!(nums.as_slice(), &[19, -5]);
    let arrays = sol::keep_arrays((PruvOwned::from_slice(&[-1i64, 42]), PruvOwned::from_slice(&[65535u16])));
    assert_eq!(arrays.0.as_slice(), &[-1, 42]);
    assert_eq!(arrays.1.as_slice(), &[65535]);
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
        check_process([exe], 0, "", "8 8")
    print("Owned tuple ABI passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pruvc", type=Path, default=ROOT / "pruvc-rs/target/release/pruvc")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="p12g3_tuple_") as tmp:
        check(Path(tmp), args.pruvc.resolve())
