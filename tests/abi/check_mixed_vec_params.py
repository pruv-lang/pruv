#!/usr/bin/env python3
"""Exercise native mixed vector arguments from raw C and safe Rust."""
import argparse
from pathlib import Path
import shutil
import subprocess
import tempfile

from check_owned_abi import HERE, ROOT, RUNTIME, RUSTC, check_process


def check(work, compiler):
    ll, exe = work / "mixed.ll", work / "caller"
    subprocess.run([compiler, ROOT / "tests/runtime/mixed_vec_params.pruv", "--backend", "llvm",
                    "--emit", "ll", "-o", ll, "--rust-bindings", work / "sol.rs",
                    "--owned-header", work / "mixed.h"], check=True)
    ir = ll.read_text()
    assert " @pruv_abi_with_view(" not in ir
    for name in ("with_inout", "keep", "reverse", "keep_ids", "gate_take", "scalar"):
        raw = ir.split(f" @pruv_abi_{name}(", 1)[1].split("\n}", 1)[0]
        typed = ir.split(f" @pruv_abi_{name}__typed(", 1)[1].split("\n}", 1)[0]
        if name == "with_inout":
            # The mixed record scan must reuse the direct array length guard.
            for body in (raw, typed):
                assert body.count("%a.bytes.n, 1099511627776") == 1
                assert "icmp ugt i64 %a.bytes.n, 1099511627776" in body
        assert "@pruv_check_utf8" in raw and "@pruv_check_utf8" not in typed
        assert raw.count("call i32 @pruv_region_check_v1") == 1
        assert "@pruv_overlap" not in raw
        assert "@pruv_region_" not in typed and "@pruv_overlap" not in typed
    subprocess.run(["clang", "-O2", "-DPRUV_COUNT_ALLOCS", "-I", work, "-I", RUNTIME.parent,
                    HERE / "mixed_vec_params.c", RUNTIME, ll, "-o", exe], check=True)
    check_process([exe], 0, "", "4 4")
    for mode in ("utf8", "ids_first", "rows_first"):
        check_process([exe, mode], 101, "pruv: invalid representation: 0 (str UTF-8, byte offset)\n", "4 0")
    for mode in ("overlap", "result"):
        check_process([exe, mode], 101, "pruv: requires violated: keep: overlapping argument storage\n", "4 0")
    check_process([exe, "inout"], 101, "pruv: requires violated: with_inout: overlapping argument storage\n", "4 0")
    check_process([exe, "requires"], 101, "pruv: requires violated: crate::keep_ids: ready\n", "4 4")

    obj, runtime = work / "mixed.o", work / "runtime.o"
    subprocess.run(["clang", "-O2", "-c", ll, "-o", obj], check=True)
    subprocess.run(["clang", "-O2", "-DPRUV_RUST_ALLOCATOR", "-DPRUV_COUNT_ALLOCS",
                    "-c", RUNTIME, "-o", runtime], check=True)
    main = work / "main.rs"
    shutil.copyfile(HERE / "mixed_vec_params.rs", main)
    subprocess.run([RUSTC, "--edition=2021", "-O", main, "-o", exe,
                    "-C", f"link-arg={obj}", "-C", f"link-arg={runtime}"], check=True)
    # Rust owns the two allocations in the returned Vec<String>.
    # GAPFIX-14c6 / K14-G2: 6 runtime allocations (ids, "blue", select_rows' 2, the two empty take vectors); 4 are
    # adopted by Rust (out, its "blue", selected, "selected") and 4 Rust blocks (rows' outer and "red", gate's bytes,
    # scalar's numbers) are freed by the runtime: 6 + 4 == 6 + 4.
    check_process([exe], 0, "", "6 6")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pruvc", type=Path, default=ROOT / "pruvc-rs/target/release/pruvc")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as directory:
        check(Path(directory), args.pruvc.resolve())
    print("Mixed vector parameter ABI passed")
