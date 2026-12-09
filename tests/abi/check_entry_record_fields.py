#!/usr/bin/env python3
"""Check record field validation, ownership transfer and word-result adoption."""
import argparse
from pathlib import Path
import shutil
import subprocess
import tempfile

from check_owned_abi import HERE, ROOT, RUNTIME, RUSTC, check_process


def check(work, compiler):
    source = ROOT / "tests/runtime/r6p_21_owned_fields.pruv"
    ll, exe = work / "fields.ll", work / "caller"
    subprocess.run([compiler, source, "--backend", "llvm", "--emit", "ll", "-o", ll,
                    "--rust-bindings", work / "sol.rs", "--owned-header", work / "fields.h"], check=True)
    subprocess.run(["clang", "-O2", "-DPRUV_COUNT_ALLOCS", "-I", work, "-I", RUNTIME.parent,
                    HERE / "entry_record_fields.c", RUNTIME, ll, "-o", exe], check=True)
    check_process([exe], 0, "", "4 4")
    for mode, reason in [("option", "2 (record tag or pointer)"),
                         ("enum", "99 (record tag or pointer)"),
                         ("descriptor", "-1 (len of owned buffer)"),
                         ("gate_descriptor", "41 (len of owned buffer)")]:
        check_process([exe, mode], 101, f"pruv: invalid representation: {reason}\n", "1 0")

    for case, entry in [("gate_overlap", "gate_pair"), ("gate_out", "gate_keep")]:
        check_process([exe, case], 101, f"pruv: requires violated: {entry}: overlapping argument storage\n", "1 0")

    # GAPFIX-16: f64 / Option<f64> record fields and f64 enum payloads are `double` in the owned header (8 bytes,
    # alignment 8), so its layout asserts hold under a C compiler.
    for name in ["g16_rt_f64_records", "g16_rt_f64_elements"]:
        header = work / f"{name}.h"
        subprocess.run([compiler, ROOT / f"tests/runtime/{name}.pruv", "--backend", "llvm", "--emit", "ll",
                        "-o", work / f"{name}.ll", "--owned-header", header], check=True)
        probe = work / f"{name}_probe.c"
        probe.write_text(f'#include "{name}.h"\nint main(void) {{ return 0; }}\n')
        subprocess.run(["clang", "-fsyntax-only", "-I", work, "-I", RUNTIME.parent, probe], check=True)

    obj, runtime = work / "fields.o", work / "runtime.o"
    subprocess.run(["clang", "-O2", "-c", ll, "-o", obj], check=True)
    subprocess.run(["clang", "-O2", "-DPRUV_RUST_ALLOCATOR", "-DPRUV_COUNT_ALLOCS",
                    "-c", RUNTIME, "-o", runtime], check=True)
    main = work / "main.rs"
    shutil.copyfile(HERE / "entry_record_fields.rs", main)
    subprocess.run([RUSTC, "--edition=2021", "-O", main, "-o", exe,
                    "-C", f"link-arg={obj}", "-C", f"link-arg={runtime}"], check=True)
    # Both byte buffers move into ordinary Rust Vecs and are released by Rust.
    # GAPFIX-14c6: hand-typed host values are Rust blocks; the runtime allocates gate_make's bytes (adopted, freed by
    # Rust) and change()'s name (moved back in by change_take and freed by the runtime).
    check_process([exe], 0, "", "2 1")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pruvc", type=Path, default=ROOT / "pruvc-rs/target/release/pruvc")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as directory:
        check(Path(directory), args.pruvc.resolve())
    print("Entry record fields ABI passed")
