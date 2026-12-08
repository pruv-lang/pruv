#!/usr/bin/env python3
"""Exercise String ownership and UTF-8 validation across the native host ABI."""
from pathlib import Path
import argparse
import subprocess
import tempfile

from check_owned_abi import HERE, ROOT, RUNTIME, RUSTC, check_process


def check(work, compiler):
    source = HERE / "winci/src/p12g_str.pruv"
    combined = work / "text_and_bytes.pruv"
    combined.write_text(source.read_text() + "\npub fn byte_count(b: [u8]) -> i64 { return len(b); }\n")
    ll, bindings, exe = work / "str.ll", work / "sol.rs", work / "caller"
    for flag in ("--no-verify", "--trust-callers"):
        subprocess.run([compiler, combined, "--backend", "llvm", "--emit", "ll", "-o", ll,
                        "--rust-bindings", bindings, flag], check=True)
        assert "pruv_g6_" not in ll.read_text()
        subprocess.run(["clang", "-O2", "-DPRUV_COUNT_ALLOCS", HERE / "winci/c_caller_p12g_str.c",
                        RUNTIME, ll, "-o", exe], check=True)
        check_process([exe], 0, "", "2 2")
        for mode in ("invalid", "lone", "truncated"):
            check_process([exe, mode], 101, "pruv: invalid representation: 0 (str UTF-8, byte offset)\n", "1 0")
        for mode in ("overlong", "surrogate"):
            check_process([exe, mode], 101, "pruv: invalid representation: 2 (str UTF-8, byte offset)\n", "1 0")
        check_process([exe, "second"], 101, "pruv: invalid representation: 1 (len of owned buffer)\n", "1 0")
        if flag == "--no-verify":
            child = subprocess.run([exe, "requires"], text=True, capture_output=True)
            assert child.returncode == 101 and "requires violated: crate::checked" in child.stderr, child
            assert child.stderr.endswith("pruv-alloc-balance: 1 1\n"), child
    subprocess.run(["clang", "-O2", "-c", ll, "-o", work / "str.o"], check=True)
    subprocess.run(["clang", "-O2", "-DPRUV_RUST_ALLOCATOR", "-DPRUV_COUNT_ALLOCS", "-c", RUNTIME,
                    "-o", work / "rt.o"], check=True)
    main = work / "main.rs"
    main.write_text("""mod sol;
use sol::pruv_owned::PruvText;
fn main() {
    assert!(PruvText::from_utf8(&[0xff]).is_err());
    assert_eq!(PruvText::from_utf8("é".as_bytes()).unwrap().into_string(), "é");
    let empty = PruvText::from(String::new());
    assert!(empty.as_raw().data.is_null());
    assert_eq!(empty.into_string(), "");
    let mut spare = String::with_capacity(65536);
    spare.push_str("é");
    let (ptr, cap) = (spare.as_ptr(), spare.capacity());
    let spare = PruvText::from(spare);
    assert_eq!(spare.as_str(), "é");
    assert_eq!(spare.as_ptr(), ptr);
    assert_eq!(spare.into_string().capacity(), cap);
    assert_eq!(sol::byte_count(&[255]), 1);
    let s = PruvText::from("héllo→");
    assert_eq!(sol::length(&s), 9);
    let p = s.as_slice().as_ptr();
    let result = sol::keep(s);
    assert_eq!(p, result.as_slice().as_ptr());
    assert_eq!(result.into_string(), "héllo→");
}
""")
    subprocess.run([RUSTC, "--edition=2021", "-O", main, "-o", exe, "-C", f"link-arg={work / 'str.o'}",
                    "-C", f"link-arg={work / 'rt.o'}"], check=True)
    # LG-LLVM-2: into_string adopts the runtime buffer (Vec::from_raw_parts), so Rust frees it, not pruv_free
    check_process([exe], 0, "", "2 0")
    print("String ownership ABI passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pruvc", type=Path, default=ROOT / "pruvc-rs/target/release/pruvc")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="p12g1b_string_") as tmp:
        check(Path(tmp), args.pruvc.resolve())
