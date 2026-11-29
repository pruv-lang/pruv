#!/usr/bin/env python3
"""Exercise generated scalar vector entries across the C and Rust boundaries."""
import argparse
from pathlib import Path
import subprocess
import tempfile

from check_owned_abi import HERE, ROOT, RUNTIME, RUSTC, check_process


ORDER = """
pub fn order(take b: Vec<bool>, take a: Vec<i64>) -> i64 { return wrapping_add(len(a), len(b)); }
"""


def check(compiler, work):
    source = HERE / "winci/src/p12g_vec.pruv"
    ll, bindings, exe = work / "vec.ll", work / "sol.rs", work / "caller"
    for flags in (["--no-verify"], ["--trust-callers"]):
        program = work / "order.pruv"
        program.write_text(source.read_text() + ORDER)
        if flags == ["--no-verify"]:
            program = work / "unchecked.pruv"
            program.write_text(source.read_text() + ORDER + """
fn inner(k: i64) -> i64 requires k > 0 { return k; }
pub fn nested(take a: Vec<i64>, k: i64) -> i64 ! alloc {
    let v: Vec<i64> = vec_push::<i64>(move a, 1);
    let n: i64 = inner(k);
    return wrapping_add(len(v), n);
}
""")
        subprocess.run([compiler, program, "--backend", "llvm", "--emit", "ll", "-o", ll,
                        "--rust-bindings", bindings, *flags], check=True)
        assert "pruv_g6_bridge_v1" not in ll.read_text()
        subprocess.run(["clang", "-O2", "-DPRUV_COUNT_ALLOCS", "-DTEST_ORDER", *(["-DTEST_NESTED"] if flags == ["--no-verify"] else []), HERE / "winci/c_caller_p12g.c",
                        RUNTIME, ll, "-o", exe], check=True)
        check_process([exe], 0, "", "2 2")
        check_process([exe, "bool"], 101, "pruv: invalid representation: 2 (bool 0..=1)\n", "0 0")
        check_process([exe, "second"], 101, "pruv: invalid representation: 2 (len of owned buffer)\n", "2 0")
        # descriptors of every input before any bool byte; a bad bool byte in a taken input frees nothing
        check_process([exe, "order"], 101, "pruv: invalid representation: 2 (len of owned buffer)\n", "2 0")
        check_process([exe, "takebool"], 101, "pruv: invalid representation: 2 (bool 0..=1)\n", "2 0")
        if flags == ["--no-verify"]:
            for mode, name, balance in (("requires", "checked", "2 2"), ("nested", "inner", "1 1")):
                child = subprocess.run([exe, mode], text=True, capture_output=True)
                assert child.returncode == 101 and not child.stdout, child
                assert f"requires violated: crate::{name}:" in child.stderr, child
                assert child.stderr.endswith(f"pruv-alloc-balance: {balance}\n"), child
    subprocess.run(["clang", "-O2", "-c", ll, "-o", work / "vec.o"], check=True)
    subprocess.run(["clang", "-O2", "-DPRUV_RUST_ALLOCATOR", "-DPRUV_COUNT_ALLOCS", "-c", RUNTIME,
                    "-o", work / "rt.o"], check=True)
    main = work / "main.rs"
    main.write_text("""mod sol;
use sol::pruv_owned::PruvOwned;
fn main() {
    let input = PruvOwned::from_slice(&[2, 1, 4]);
    assert_eq!(sol::fold(&input), 14);
    let p = input.as_slice().as_ptr();
    let result = sol::keep(input);
    assert_eq!(p, result.as_slice().as_ptr());
    assert_eq!(sol::made().as_slice(), &[73]);
    let input = PruvOwned::from_slice(&[true, false, true]);
    let p = input.as_slice().as_ptr();
    let flags = sol::keep_bits(input);
    assert_eq!(p, flags.as_slice().as_ptr());
    assert_eq!(sol::bits(&flags), 5);
}
""")
    subprocess.run([RUSTC, "--edition=2021", "-O", main, "-o", exe, "-C", f"link-arg={work / 'vec.o'}",
                    "-C", f"link-arg={work / 'rt.o'}"], check=True)
    check_process([exe], 0, "", "3 3")
    print("scalar vector ownership ABI passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pruvc", type=Path, default=ROOT / "pruvc-rs/target/release/pruvc")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="p12g1_") as tmp:
        check(args.pruvc.resolve(), Path(tmp))
