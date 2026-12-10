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


INOUT_SOURCE = """pub fn write_to(s: str, inout out: String) -> () ! alloc
  requires len(out) + len(s) <= 64
  ensures len(out) == len(old(out)) + len(s)
{
  out = string_push_str(move out, s);
}
pub fn reset(inout out: String) -> () ! alloc
{
  out = string_from("new");
}
"""

INOUT_MAIN = """mod sol;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
struct Count;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static REALLOCS: AtomicUsize = AtomicUsize::new(0);
static FREES: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Relaxed); unsafe { System.alloc(l) } }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { FREES.fetch_add(1, Relaxed); unsafe { System.dealloc(p, l) } }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 { REALLOCS.fetch_add(1, Relaxed); unsafe { System.realloc(p, l, n) } }
}
#[global_allocator]
static A: Count = Count;
fn counts() -> [usize; 3] { [ALLOCS.load(Relaxed), REALLOCS.load(Relaxed), FREES.load(Relaxed)] }
fn delta(f: impl FnOnce()) -> [usize; 3] {
    let b = counts();
    f();
    let a = counts();
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn main() {
    let mode = std::env::args().nth(1).unwrap_or_default();
    // spare capacity: no allocator call, the host block stays
    let mut s = String::with_capacity(32);
    s.push_str("ab");
    let p = s.as_ptr();
    assert_eq!(delta(|| sol::write_to("cdé", &mut s)), [0, 0, 0]);
    assert!(s == "abcdé" && s.as_ptr() == p && s.capacity() == 32);
    // empty: one block allocated in Pruv, adopted by the host
    let mut e = String::new();
    assert_eq!(delta(|| sol::write_to("x", &mut e)), [1, 0, 0]);
    assert_eq!(e, "x");
    // empty with a reserved block: the block is freed first (empty = null / 0 / 0), then Pruv allocates once
    let mut r = String::with_capacity(16);
    assert_eq!(delta(|| sol::write_to("y", &mut r)), [1, 0, 1]);
    assert_eq!(r, "y");
    // growth past the capacity: one realloc of the host block, nothing freed or copied twice
    let mut g = String::with_capacity(2);
    g.push_str("ab");
    assert_eq!(delta(|| sol::write_to("0123456789", &mut g)), [0, 1, 0]);
    assert_eq!(g, "ab0123456789");
    // whole replacement: the new block is allocated once and the old one freed once
    assert_eq!(delta(|| sol::reset(&mut g)), [1, 0, 1]);
    assert_eq!(g, "new");
    drop((s, e, g, r));
    if mode == "requires" {
        // the stop leaves stdout written before the call in place and exits 101 before the body writes `out`
        println!("before");
        let mut big = String::from("0123456789");
        sol::write_to(&"z".repeat(60), &mut big);
        println!("after");
    }
}
"""


def check_inout(work, compiler):
    """LG7-9 (R-6g-14a): `inout String` entry parameters hand the host String's own block over (no copy)."""
    src, ll, bindings, exe = work / "inout.pruv", work / "inout.ll", work / "sol.rs", work / "inout"
    src.write_text(INOUT_SOURCE)
    for flag in ([], ["--no-verify"]):
        subprocess.run([compiler, src, "--backend", "llvm", "--emit", "ll", "-o", ll, "--rust-bindings", bindings, *flag],
                       check=True)
        text = ll.read_text()
        # only the typed entry exists: `&mut String` has no raw C symbol
        assert "@pruv_abi_write_to__typed(" in text and "define void @pruv_abi_write_to(" not in text, "raw symbol"
        subprocess.run(["clang", "-O2", "-c", ll, "-o", work / "inout.o"], check=True)
        subprocess.run(["clang", "-O2", "-DPRUV_RUST_ALLOCATOR", "-c", RUNTIME, "-o", work / "rt_inout.o"], check=True)
        (work / "main.rs").write_text(INOUT_MAIN)
        subprocess.run([RUSTC, "--edition=2021", "-O", work / "main.rs", "-o", exe, "-C", f"link-arg={work / 'inout.o'}",
                        "-C", f"link-arg={work / 'rt_inout.o'}"], check=True)
        child = subprocess.run([exe], capture_output=True, text=True)
        assert (child.returncode, child.stdout, child.stderr) == (0, "", ""), child
        child = subprocess.run([exe, "requires"], capture_output=True, text=True)
        assert child.returncode == 101 and child.stdout == "before\n", child
        assert "requires violated: crate::write_to" in child.stderr, child
    print("inout String ABI passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pruvc", type=Path, default=ROOT / "pruvc-rs/target/release/pruvc")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="p12g1b_string_") as tmp:
        check(Path(tmp), args.pruvc.resolve())
    with tempfile.TemporaryDirectory(prefix="lg79_inout_string_") as tmp:
        check_inout(Path(tmp), args.pruvc.resolve())
