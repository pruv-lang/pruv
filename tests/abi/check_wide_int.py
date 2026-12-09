#!/usr/bin/env python3
"""Exercise R-6p-23 layouts and ownership through the raw and typed entries."""
import argparse
import subprocess
import tempfile
from pathlib import Path

from check_owned_abi import HERE, ROOT, RUNTIME, RUSTC, check_process


def check(compiler, work):
    ll, sol, header = work / "wide.ll", work / "sol.rs", work / "wide.h"
    subprocess.run([compiler, HERE / "r6p_23_wide.pruv", "--backend", "llvm", "-o", ll,
                    "--rust-bindings", sol, "--owned-header", header], check=True)
    exe = work / "caller"
    subprocess.run(["clang", "-O2", "-DPRUV_COUNT_ALLOCS", "-I", work, "-I", RUNTIME.parent,
                    HERE / "r6p_23_caller.c", RUNTIME, ll, "-o", exe], check=True)
    check_process([exe], 0, "", "1 1")
    for mode in ("field", "param", "enum"):
        check_process([exe, mode], 101, "pruv: invalid representation: 2 (record tag or pointer)\n", "0 0")

    obj, runtime = work / "wide.o", work / "runtime.o"
    subprocess.run(["clang", "-O2", "-c", ll, "-o", obj], check=True)
    subprocess.run(["clang", "-O2", "-DPRUV_RUST_ALLOCATOR", "-DPRUV_COUNT_ALLOCS",
                    "-c", RUNTIME, "-o", runtime], check=True)
    main = work / "main.rs"
    main.write_text((HERE / "r6p_23_caller.rs").read_text())
    subprocess.run([RUSTC, "--edition=2021", "-O", main, "-o", exe,
                    "-C", f"link-arg={obj}", "-C", f"link-arg={runtime}"], check=True)
    # GAPFIX-14c6 / K14-G2: Rust Vecs move in and out without runtime blocks; keys() is the one runtime block,
    # adopted by Rust (second() reads a view of the host Vec)
    check_process([exe], 0, "", "1 0")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pruvc", type=Path, default=ROOT / "pruvc-rs/target/release/pruvc")
    with tempfile.TemporaryDirectory(prefix="wide_int_") as tmp:
        check(parser.parse_args().pruvc.resolve(), Path(tmp))
    print("wide integer ABI passed")
