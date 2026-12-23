#!/usr/bin/env python3
"""Check owned buffer ABI v1 with C and generated Rust bindings."""
import argparse
import os
import shutil
import subprocess
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
RUNTIME = ROOT / "pruvc/runtime.c"
RUSTC = shutil.which("rustc") or os.path.expanduser("~/.cargo/bin/rustc")


def check_process(args, code, message, balance):
    child = subprocess.run(args, capture_output=True, text=True)
    expected = message + f"pruv-alloc-balance: {balance}\n"
    if (child.returncode, child.stdout, child.stderr) != (code, "", expected):
        raise AssertionError(f"{args}: expected exit {code}, stderr {expected!r}; got {child}")


def check_c_cases(exe):
    for case, balance in [("version", "0 0"), ("empty_alloc", "0 0"), ("balanced", "1 1"),
                          ("empty", "0 0"), ("limit", "0 0"), ("success", "3 3")]:
        check_process([exe, case], 0, "", balance)
    for case, value, field in [
        ("negative_len", -1, "len"), ("len", 1, "len"), ("cap", 2**40 + 1, "cap"),
        ("overflow", 2**40, "byte size"), ("misaligned", 17, "data"),
        ("nonnull_empty", 16, "data"), ("null", 0, "data"), ("second", 3, "len"),
        ("alloc_overflow", 2**40, "byte size"), ("alloc_cap", -1, "cap"),
    ]:
        message = f"pruv: invalid representation: {value} ({field} of owned buffer)\n"
        check_process([exe, case], 101, message, "2 0" if case == "second" else "0 0")
    check_process([exe, "layout"], 101, "pruv: arithmetic error: invalid element layout\n", "0 0")
    for case, expr, balance in [("requires", "ready", "2 2"), ("partial", "complete", "3 3")]:
        check_process([exe, case], 101, f"pruv: requires violated: take_two: {expr}\n", balance)


def check(work, compiler):
    exe = work / "caller"
    subprocess.run(["clang", "-O2", "-std=c11", "-DPRUV_COUNT_ALLOCS", HERE / "owned_caller.c",
                    RUNTIME, "-o", exe], check=True)
    check_c_cases(exe)
    subprocess.run([compiler, HERE / "gen/arr_ret.pruv", "--backend", "llvm", "--emit", "ll",
                    "-o", work / "arr.ll", "--rust-bindings", work / "sol.rs"], check=True)
    subprocess.run(["clang", "-O2", "-c", work / "arr.ll", "-o", work / "arr.o"], check=True)
    subprocess.run(["clang", "-O2", "-std=c11", "-DPRUV_RUST_ALLOCATOR", "-DPRUV_COUNT_ALLOCS",
                    "-c", RUNTIME, "-o", work / "runtime.o"], check=True)
    (work / "main.rs").write_text("""mod sol;
use sol::pruv_owned::PruvOwned;
fn main() {
    let source = vec![13_i64, 21];
    let copy = PruvOwned::from_slice(&source);
    drop(source);
    assert_eq!(copy.as_slice(), &[13, 21]);
    drop(copy);
    let mut buf = PruvOwned::with_capacity(3);
    buf.push(42_u16);
    buf.push(43);
    let raw = buf.into_raw();
    let result = unsafe { PruvOwned::<u16>::from_raw(raw) };
    assert_eq!((result.len(), result.capacity()), (2, 3));
    assert_eq!(result.as_slice(), &[42, 43]);
    drop(result);
}
""")
    subprocess.run([RUSTC, "--edition=2021", "-O", work / "main.rs", "-o", exe,
                    "-C", f"link-arg={work / 'arr.o'}", "-C", f"link-arg={work / 'runtime.o'}"], check=True)
    check_process([exe], 0, "", "2 2")
    print("owned buffer ABI passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pruvc", type=Path, default=ROOT / "pruvc-rs/target/release/pruvc")
    parser.add_argument("--keep", type=Path)
    args = parser.parse_args()
    if args.keep:
        args.keep.mkdir(parents=True, exist_ok=True)
        check(args.keep, args.pruvc.resolve())
    else:
        with tempfile.TemporaryDirectory(prefix="p12f_") as tmp:
            check(Path(tmp), args.pruvc.resolve())
