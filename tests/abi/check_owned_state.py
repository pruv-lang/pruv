#!/usr/bin/env python3
"""Exercise mutable state layout, nested checks and ownership across the native host ABI."""
from pathlib import Path
import argparse
import subprocess
import tempfile

from check_owned_abi import HERE, ROOT, RUNTIME, RUSTC, check_process

CALLER = HERE / "winci/c_caller_p12g_state.c"
RENAMES = ["-Dpruv_node_free_v1=runtime_node_free", "-Dpruv_owned_free_v1=runtime_owned_free"]
REQUIRES = "pruv: requires violated: crate::checked: (len(v) == 0)\n"


def check_rust(work, ll, exe, flag):
    subprocess.run(["clang", "-O2", "-c", ll, "-o", work / "str.o"], check=True)
    subprocess.run(["clang", "-O2", "-Dmain=c_state_main", "-I", work, "-I", RUNTIME.parent,
                    "-c", CALLER, "-o", work / "watch.o"], check=True)
    main = work / "main.rs"
    main.write_text("""mod sol;
use sol::{pruv_owned::PruvOwned, State};
fn main() {
    let mut st = State { tag: 1, delta: 2, count: 3, n: 3, ready: true,
        title: "x".to_string(), bytes: vec![173] };
    if std::env::args().nth(1).is_some() {
        // The C driver checks the mirror state and free hooks on failure.
        let taken = PruvOwned::from_str("z");
        sol::checked(&mut st, taken, &[]);
        panic!("expected requires failure");
    }
    assert_eq!(sol::update(&mut st), 19);
    assert_eq!((st.tag, st.delta, st.count, st.ready, st.n), (241, -2049, 305419896, false, 19));
    assert_eq!(st.title, "longer title");
    assert_eq!(st.bytes.as_slice(), &[173]);
}
""")
    subprocess.run([RUSTC, "--edition=2021", "-O", main, "-o", exe,
                    "-C", f"link-arg={work / 'str.o'}", "-C", f"link-arg={work / 'watch.o'}",
                    "-C", f"link-arg={work / 'rust_rt.o'}"], check=True)
    # GAPFIX-14c6: update() allocates the new title (adopted back into st) and frees the old Rust "x" block
    check_process([exe], 0, "", "1 1")
    if flag == "--no-verify":
        # GAPFIX-14c6: st is Rust-owned now; only the taken "z" is a runtime block, freed on the failure path
        check_process([exe, "requires"], 101, REQUIRES, "1 1")


def check(work, compiler):
    source = HERE / "winci/src/p12g_state.pruv"
    ll, bindings, exe = work / "str.ll", work / "sol.rs", work / "caller"
    for output, flags in [("rt.o", []), ("rust_rt.o", ["-DPRUV_RUST_ALLOCATOR"])]:
        subprocess.run(["clang", "-O2", "-DPRUV_COUNT_ALLOCS", *RENAMES, *flags,
                        "-c", RUNTIME, "-o", work / output], check=True)
    for flag in ("--no-verify", "--trust-callers"):
        subprocess.run([compiler, source, "--backend", "llvm", "--emit", "ll", "-o", ll,
                        "--rust-bindings", bindings, "--owned-header", work / "p12g_state.h", flag], check=True)
        assert "pruv_g6_" not in ll.read_text()
        subprocess.run(["clang", "-O2", "-I", work, "-I", RUNTIME.parent, CALLER,
                        work / "rt.o", ll, "-o", exe], check=True)
        check_process([exe], 0, "", "3 3")
        for mode, reason in [("bool", "2 (bool 0..=1)"), ("nested", "2 (len of owned buffer)"),
                             ("descriptor_bool", "2 (len of owned buffer)"),
                             ("utf8_overlap", "0 (str UTF-8, byte offset)"),
                             ("utf8", "0 (str UTF-8, byte offset)"), ("null", "0 (data of owned buffer)")]:
            balance = "3 0" if mode == "descriptor_bool" else "2 0"
            check_process([exe, mode], 101, f"pruv: invalid representation: {reason}\n", balance)
        for mode, entry in [("region", "read"), ("spare", "other"), ("element", "records"),
                            ("overlap_requires", "checked")]:
            balance = "3 0" if mode == "overlap_requires" else "2 0"
            check_process([exe, mode], 101, f"pruv: requires violated: crate::{entry}: inout argument overlaps another argument\n", balance)
        if flag == "--no-verify":
            check_process([exe, "requires"], 101, REQUIRES, "3 1")
        else:
            check_process([exe, "trusted"], 0, "", "3 3")
        check_rust(work, ll, exe, flag)
    print("Mutable state ownership ABI passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pruvc", type=Path, default=ROOT / "pruvc-rs/target/release/pruvc")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="p12g2b_state_") as tmp:
        check(Path(tmp), args.pruvc.resolve())
