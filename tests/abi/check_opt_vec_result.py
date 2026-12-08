#!/usr/bin/env python3
"""Exercise R-6f-23 Option<Vec<T>> entry results through the raw C entry and the typed Rust binding."""
import argparse
import subprocess
import tempfile
from pathlib import Path

from check_owned_abi import HERE, ROOT, RUNTIME, RUSTC, check_process


def check(compiler, work):
    ll, sol = work / "optvec.ll", work / "sol.rs"
    subprocess.run([compiler, HERE / "r6f_23_opt_vec.pruv", "--backend", "llvm", "-o", ll,
                    "--rust-bindings", sol], check=True)
    exe = work / "caller"
    subprocess.run(["clang", "-O2", "-DPRUV_COUNT_ALLOCS", "-I", RUNTIME.parent,
                    HERE / "r6f_23_caller.c", RUNTIME, ll, "-o", exe], check=True)
    # words(0): no buffer; words(3): outer + 3 strings; idx(5): one buffer; ids_head: one buffer
    check_process([exe], 0, "", "6 6")
    # the record argument's buffer is the 32-byte result slot: the overlap scan rejects the call before the body
    check_process([exe, "overlap"], 101, "pruv: requires violated: ids_head: overlapping argument storage\n", "0 0")

    check_process([exe, "tag"], 101, "pruv: invalid representation: 2 (option tag)\n", "0 0")
    check_process([exe, "text_overlap"], 101, "pruv: requires violated: inspect: overlapping argument storage\n", "0 0")

    obj, runtime = work / "optvec.o", work / "runtime.o"
    subprocess.run(["clang", "-O2", "-c", ll, "-o", obj], check=True)
    subprocess.run(["clang", "-O2", "-DPRUV_RUST_ALLOCATOR", "-DPRUV_COUNT_ALLOCS",
                    "-c", RUNTIME, "-o", runtime], check=True)
    main = work / "main.rs"
    main.write_text((HERE / "r6f_23_caller.rs").read_text())
    subprocess.run([RUSTC, "--edition=2021", "-O", main, "-o", exe,
                    "-C", f"link-arg={obj}", "-C", f"link-arg={runtime}"], check=True)
    # the Rust binding adopts every buffer (LG-27), so Rust frees them, not pruv_owned_free_v1; the caller checks
    # with a counting global allocator that every adopted block is freed (words(3): 4 blocks, idx(2): 1)
    check_process([exe], 0, "", "5 0")

if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pruvc", type=Path, default=ROOT / "pruvc-rs/target/release/pruvc")
    with tempfile.TemporaryDirectory(prefix="opt_vec_") as tmp:
        check(parser.parse_args().pruvc.resolve(), Path(tmp))
    print("Option<Vec<T>> result ABI passed")
