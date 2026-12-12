#!/usr/bin/env python3
"""Exercise the tag, native payload layout and variant-specific ownership."""
import argparse
import json
import subprocess
import tempfile
from pathlib import Path

from check_owned_abi import HERE, ROOT, RUNTIME, RUSTC, check_process


def check(work, compiler):
    source = HERE / "winci/src/p12g_enum.pruv"
    ll, exe = work / "enum.ll", work / "caller"
    def run(*args):
        subprocess.run(args, check=True)

    run("clang", "-O2", "-DPRUV_COUNT_ALLOCS", "-DPRUV_RUST_ALLOCATOR", "-c",
        RUNTIME, "-o", work / "runtime.o")
    for flag in ("--no-verify", "--trust-callers"):
        run(compiler, source, "--backend", "llvm", "--emit", "ll", "-o", ll, flag,
            "--rust-bindings", work / "sol.rs", "--owned-header", work / "p12g_enum.h")
        assert "pruv_g6_" not in ll.read_text()
        run("clang", "-O2", "-DPRUV_COUNT_ALLOCS", "-I", RUNTIME.parent, "-I", work,
            HERE / "winci/c_caller_p12g_enum.c", ll, RUNTIME, "-o", exe)
        check_process([exe], 0, "", "14 14")
        for k, count in enumerate([0, 1, 1, 1, 1, 2, 1, 0]):
            check_process([exe, "free", str(k)], 0, "", f"{count} {count}")
        for case, reason in [("tag_high", "8 (enum crate::Packet)"),
                             ("flags", "2 (bool 0..=1)"), ("record_bool", "2 (bool 0..=1)"),
                             ("record_descriptor", "-1 (len of owned buffer)"),
                             ("record_both", "-1 (len of owned buffer)"),
                             ("record_bool_overlap", "2 (bool 0..=1)"),
                             ("record_utf8", "0 (str UTF-8, byte offset)"),
                             ("tag", "-1 (enum crate::Packet)"), ("descriptor", "3 (len of owned buffer)"),
                             ("bool", "2 (bool 0..=1)"), ("utf8", "0 (str UTF-8, byte offset)")]:
            check_process([exe, case], 101, f"pruv: invalid representation: {reason}\n", "1 0")
        for case, balance in [("overlap", "1 0"), ("record_overlap", "1 0"), ("item_overlap", "2 0")]:
            check_process([exe, case], 101,
                          "pruv: requires violated: crate::overlap: inout argument overlaps another argument\n", balance)
        check_process([exe, "pair_invalid"], 101, "pruv: invalid representation: 2 (bool 0..=1)\n", "3 0")
        for case, reason in [("nested", "-1 (len of owned buffer)"), ("item_bool", "2 (bool 0..=1)")]:
            check_process([exe, case], 101, f"pruv: invalid representation: {reason}\n", "2 0")
        if flag == "--no-verify":
            check_process([exe, "pair_requires"], 101, "pruv: requires violated: crate::take_pair: ok\n", "3 3")
            check_process([exe, "requires"], 101, "pruv: requires violated: crate::keep: ok\n", "2 2")
        run("clang", "-O2", "-c", ll, "-o", work / "enum.o")
        main = work / "main.rs"
        main.write_text("""mod sol;
fn main() {
    for (k, expected) in [0, 2, 2, 1, 1, 1, 4, 37].into_iter().enumerate() {
        let p = sol::make(k as i64);
        let p = sol::keep(p, true);
        assert_eq!(sol::read(&p), expected);
    }
}
""")
        run(RUSTC, "--edition=2021", "-O", main, "-o", exe, "-C", f"link-arg={work / 'enum.o'}",
            "-C", f"link-arg={work / 'runtime.o'}")
        # GAPFIX-14c6: make()'s 7 buffers are adopted by the hand Packet and freed by Rust
        check_process([exe], 0, "", "7 0")
    # A record's Vec<S> owns both its buffer and the active text payloads.
    run(compiler, ROOT / "tests/runtime/lang49_field.pruv", "--emit", "ll", "-o", ll,
        "--owned-header", work / "field.h")
    caller = work / "field.c"
    caller.write_text("""#include "field.h"
int main(void) {
    S *items = pruv_owned_alloc_v1(3, sizeof(S), _Alignof(S));
    items[0] = (S){.tag = S_N};
    items[1] = (S){.tag = S_T, .payload.T.f_key = {pruv_owned_alloc_v1(1, 1, 1), 1, 1}};
    items[2] = (S){.tag = S_B};
    pruv_element_R r = {.f_xs = {items, 3, 3}};
    pruv_element_R_free_fields(&r);
    return r.f_xs.data != NULL;
}
""")
    run("clang", "-O2", "-DPRUV_COUNT_ALLOCS", "-I", RUNTIME.parent, caller, RUNTIME, "-o", exe)
    check_process([exe], 0, "", "2 2")
    raw = work / "raw.pruv"
    raw.write_text("pub enum E { Text(s: String), Empty }\npub fn made() -> E { return E::Empty; }\n")
    manifest = work / "pruv.json"
    manifest.write_text(json.dumps({"name": "sample", "version": "0.1.0", "root": raw.name, "raw_entries": "c"}))
    rejected = subprocess.run([compiler, raw, "--manifest", manifest, "--emit", "rs", "-o", work / "raw.rs"],
                              capture_output=True, text=True)
    assert rejected.returncode == 1 and json.loads(rejected.stdout)["code"] == "unsupported_type"
    print("Owned enum ABI passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pruvc", type=Path, default=ROOT / "pruvc-rs/target/release/pruvc")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="p12g2c_enum_") as tmp:
        check(Path(tmp), args.pruvc.resolve())
