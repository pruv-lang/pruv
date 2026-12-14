#!/usr/bin/env python3
"""Exercise record vector layout, nested checks and ownership across the native host ABI."""
from pathlib import Path
import argparse
import subprocess
import tempfile

from check_owned_abi import HERE, ROOT, RUNTIME, RUSTC, check_process


def check(work, compiler):
    source = HERE / "winci/src/p12g_svec.pruv"
    ll, bindings, exe = work / "str.ll", work / "sol.rs", work / "caller"
    for flag in ("--no-verify", "--trust-callers"):
        subprocess.run([compiler, source, "--backend", "llvm", "--emit", "ll", "-o", ll,
                        "--rust-bindings", bindings, "--owned-header", work / "p12g_svec.h", flag], check=True)
        assert "pruv_g6_" not in ll.read_text()
        subprocess.run(["clang", "-O2", "-DPRUV_COUNT_ALLOCS", "-I", work, "-I", RUNTIME.parent, HERE / "winci/c_caller_p12g_svec.c",
                        RUNTIME, ll, "-o", exe], check=True)
        check_process([exe], 0, "", "8 8")
        for mode, reason in [("bool", "2 (bool 0..=1)"), ("nested", "2 (len of owned buffer)"),
                             ("utf8", "0 (str UTF-8, byte offset)"), ("second", "1 (len of owned buffer)")]:
            check_process([exe, mode], 101, f"pruv: invalid representation: {reason}\n", "5 0")
        if flag == "--no-verify":
            child = subprocess.run([exe, "requires"], text=True, capture_output=True)
            assert child.returncode == 101 and "requires violated: crate::checked" in child.stderr, child
            assert child.stderr.endswith("pruv-alloc-balance: 5 5\n"), child
    subprocess.run(["clang", "-O2", "-c", ll, "-o", work / "str.o"], check=True)
    subprocess.run(["clang", "-O2", "-DPRUV_RUST_ALLOCATOR", "-DPRUV_COUNT_ALLOCS", "-c", RUNTIME,
                    "-o", work / "rt.o"], check=True)
    main = work / "main.rs"
    main.write_text("""mod sol;
use sol::pruv_owned::PruvOwned;
fn main() {
    use sol::pruv_elements::Item;
    assert_eq!((Item::SIZE, Item::ALIGN), (64, 8));
    let v = sol::made();
    let title_ptr = v[0].title.as_ptr();
    let bytes_ptr = v[0].bytes.as_ptr();
    let moved = sol::keep(v);
    // The wrapper rebuilds the outer vector and transfers each item's buffers.
    assert_eq!(moved[0].title.as_ptr(), title_ptr);
    assert_eq!(moved[0].bytes.as_ptr(), bytes_ptr);
    assert_eq!(sol::number(&moved, 0), 14);
    assert_eq!(moved[0].title, "ok");
    drop(moved);
    // The second push fails before insertion. Unwinding drops both the
    // uninserted value and the initialized prefix.
    std::panic::set_hook(Box::new(|_| {}));
    assert!(std::panic::catch_unwind(|| {
        let mut items = PruvOwned::with_capacity(1);
        for n in 0..2 {
            items.push(Item { n, flag: true, title: PruvOwned::from_str("x"), bytes: PruvOwned::from_slice(b"y") });
        }
    }).is_err());
}
""")
    subprocess.run([RUSTC, "--edition=2021", "-O", main, "-o", exe, "-C", f"link-arg={work / 'str.o'}",
                    "-C", f"link-arg={work / 'rt.o'}"], check=True)
    # GAPFIX-14c6: made()'s outer, title and bytes blocks (3 runtime allocations) are adopted by the hand Vec / String /
    # Vec<u8> and freed by Rust (this counter does not see it); the 5 of the unwinding block stay paired.
    check_process([exe], 0, "", "8 5")
    print("Record vector ownership ABI passed")


EXTRA_SOURCE = """pub struct Item { n: i64, title: String }
pub struct Tail { n: i64, flag: bool }
pub fn over(inout b: [u8], v: Vec<Item>) -> bool requires len(v) == 1 && len(b) == 1 {
    b[0] = 255;
    return string_eq(vec_get::<Item>(v, 0).title, "A");
}
pub fn second_flag(v: Vec<Tail>) -> bool requires len(v) == 2 { return vec_get::<Tail>(v, 1).flag; }
pub fn consume(take v: Vec<Item>) -> i64 { return len(v); }
pub struct Narrow { a: u16, b: i32, c: u8, data: [u8] }
pub fn narrow(v: Vec<Narrow>) -> i64 { return len(v); }
"""

EXTRA_CALLER = r"""#include "extra.h"
#include <string.h>
typedef pruv_element_Item Item;
typedef pruv_element_Tail Tail;
int64_t pruv_abi_over(uint8_t *, int64_t, const pruv_owned_v1 *);
int64_t pruv_abi_second_flag(const pruv_owned_v1 *);
int64_t pruv_abi_consume(pruv_owned_v1 *);
static pruv_owned_v1 text(int64_t len, int64_t cap) {
    pruv_owned_v1 v = {pruv_owned_alloc_v1(cap, 1, 1), len, cap};
    memset(v.data, 'A', cap);
    return v;
}
int main(int argc, char **argv) {
    if (!strcmp(argv[1], "overlap")) {
        pruv_owned_v1 v = {pruv_owned_alloc_v1(1, sizeof(Item), _Alignof(Item)), 1, 1};
        Item *p = v.data;
        p[0] = (Item){1, text(1, 1)};
        pruv_abi_over(p[0].f_title.data, 1, &v);
        return 1;
    }
    if (!strcmp(argv[1], "overlap_spare")) {
        // the inout byte overlaps only the spare capacity of the title (len 1, cap 2)
        pruv_owned_v1 v = {pruv_owned_alloc_v1(1, sizeof(Item), _Alignof(Item)), 1, 1};
        Item *p = v.data;
        p[0] = (Item){1, text(1, 2)};
        pruv_abi_over((uint8_t *)p[0].f_title.data + 1, 1, &v);
        return 1;
    }
    if (!strcmp(argv[1], "disjoint")) {
        pruv_owned_v1 v = {pruv_owned_alloc_v1(1, sizeof(Item), _Alignof(Item)), 1, 1};
        Item *p = v.data;
        p[0] = (Item){1, text(1, 1)};
        uint8_t b = 0;
        if (pruv_abi_over(&b, 1, &v) != 1 || b != 255) return 2;
        pruv_element_Item_free(v);
        return 0;
    }
    if (!strcmp(argv[1], "tail")) {
        // trailing padding after the last bool field: element 1 must be read at offset sizeof(Tail)
        _Static_assert(sizeof(Tail) == 16, "Tail has trailing padding");
        pruv_owned_v1 v = {pruv_owned_alloc_v1(2, sizeof(Tail), _Alignof(Tail)), 2, 2};
        memset(v.data, 0, 2 * sizeof(Tail));
        Tail *p = v.data;
        p[0].f_flag = 0;
        p[1].f_flag = 1;
        if (pruv_abi_second_flag(&v) != 1) return 2;
        p[1].f_flag = 0;
        if (pruv_abi_second_flag(&v) != 0) return 3;
        pruv_owned_free_v1(v.data, v.cap, sizeof(Tail), _Alignof(Tail));
        return 0;
    }
    // spare capacity in the outer and nested buffers: only len elements are visited, every buffer is freed with its cap
    pruv_owned_v1 v = {pruv_owned_alloc_v1(3, sizeof(Item), _Alignof(Item)), 2, 3};
    Item *p = v.data;
    p[0] = (Item){1, text(1, 4)};
    p[1] = (Item){2, text(2, 3)};
    memset(&p[2], 0xff, sizeof(Item));
    return pruv_abi_consume(&v) == 2 ? 0 : 2;
}
"""


def check_extra(work, compiler):
    source, ll, exe = work / "extra.pruv", work / "extra.ll", work / "extra"
    source.write_text(EXTRA_SOURCE)
    (work / "extra.c").write_text(EXTRA_CALLER)
    subprocess.run([compiler, source, "--backend", "llvm", "--emit", "ll", "-o", ll,
                    "--owned-header", work / "extra.h", "--rust-bindings", work / "extra.rs", "--no-verify"], check=True)
    rs = (work / "extra.rs").read_text()
    assert "pub a: u16" in rs and "pub b: i32" in rs and "pub c: u8" in rs, rs
    subprocess.run(["clang", "-O2", "-DPRUV_COUNT_ALLOCS", "-I", work, "-I", RUNTIME.parent, work / "extra.c",
                    RUNTIME, ll, "-o", exe], check=True)
    check_process([exe, "overlap"], 101,
                  "pruv: requires violated: crate::over: inout argument overlaps another argument\n", "2 0")
    check_process([exe, "overlap_spare"], 101,
                  "pruv: requires violated: crate::over: inout argument overlaps another argument\n", "2 0")
    check_process([exe, "disjoint"], 0, "", "2 2")
    check_process([exe, "tail"], 0, "", "1 1")
    check_process([exe, "spare"], 0, "", "3 3")


def check_nested_reader(work, compiler):
    source = ROOT / "tests/runtime/gapfix31_rt_nested_hostview.pruv"
    ll = work / "nested.ll"
    subprocess.run([compiler, source, "--backend", "llvm", "--emit", "ll", "-o", ll,
                    "--rust-bindings", work / "nested.rs"], check=True)
    ir = ll.read_text()
    def definition(symbol):
        return next(chunk for chunk in ir.split("\n}") if any(
            line.startswith("define ") and ("@" + symbol + "(") in line for line in chunk.splitlines()))
    assert "@passed_whole__pruv_body(" in definition("pruv_abi_passed_whole")
    assert "@passed_whole__hv__pruv_body(" in definition("pruv_abi_passed_whole__hostview")

    assert "second_thread__hv_n0_" in definition("passed_whole__hv__pruv_body")

    # Only repr(C) scalar records share their mirror layout. A String still needs the shim.
    plain = work / "plain.pruv"
    plain.write_text("""pub struct Point { x: i32, y: u32 }
pub struct Named { name: String, x: i32 }
pub struct Three { x: f64, y: f64, z: f64 }
pub struct Four { x: f64, y: f64, z: f64, w: f64 }
pub fn three(p: Three) -> Three { return p; }
pub fn four(p: Four) -> Four { return p; }
pub fn reflect(p: Point) -> Point { return p; }
pub fn second(rows: Vec<Point>) -> u32 requires len(rows) > 1 { return vec_get::<Point>(rows, 1).y; }
pub fn named(rows: Vec<Named>) -> i32 requires len(rows) > 0 { return vec_get::<Named>(rows, 0).x; }
""")
    subprocess.run([compiler, plain, "--backend", "llvm", "--emit", "ll", "-o", ll,
                    "--rust-bindings", work / "plain.rs"], check=True)
    ir = ll.read_text()
    direct = definition("second__hv__pruv_body")
    assert "getelementptr inbounds %pruv_t_Point" in direct and "@pruv_hl_" not in direct, direct
    assert "@pruv_hl_" in definition("named__hv__pruv_body")
    assert "pub use super::Point;" in (work / "plain.rs").read_text()
    subprocess.run(["clang", "-O2", "-c", ll, "-o", work / "plain.o"], check=True)
    caller = work / "plain_caller.rs"
    caller.write_text("""mod plain;
use plain::{Point, Three, Four};
fn main() {
    let p = Point { x: i32::MIN, y: u32::MAX };
    assert_eq!(plain::reflect(p), p);
    assert_eq!(plain::second(&vec![Point { x: 1, y: 0 }, p]), p.y);
    let a = plain::three(Three { x: -0.0, y: 1.5, z: -2.0 });
    assert_eq!((a.x.to_bits(), a.y, a.z), ((-0.0f64).to_bits(), 1.5, -2.0));
    let b = plain::four(Four { x: 9.0, y: -4.0, z: 0.5, w: -0.0 });
    assert_eq!((b.x, b.y, b.z, b.w.to_bits()), (9.0, -4.0, 0.5, (-0.0f64).to_bits()));
}
""")
    exe = work / "plain_caller"
    subprocess.run([RUSTC, "--edition=2021", caller, "-o", exe, "-C", f"link-arg={work / 'plain.o'}",
                    "-C", f"link-arg={work / 'rt.o'}"], check=True)
    subprocess.run([exe], check=True)

    review = ROOT / "tests/runtime/gapfix36_rt_results.pruv"
    subprocess.run([compiler, review, "--backend", "llvm", "--emit", "ll", "-o", ll,
                    "--rust-bindings", work / "review.rs"], check=True)
    bindings = (work / "review.rs").read_text()
    assert "pub fn review_data(" in bindings and "pub fn log_tail(" in bindings
    assert "MaybeUninit" in bindings.split("pub fn review_data(", 1)[1].split("pub fn", 1)[0]

    # The raw entry existed before native narrow results. Keep one word per u8 for its callers.
    mixed = work / "gapfix37_mixed.pruv"
    mixed.write_text("""pub struct Bytes { a: u8, b: u8, text: String }
pub fn bytes(xs: Vec<i64>) -> Bytes ! alloc {
    return Bytes { a: 3, b: 7, text: string_from("ab") };
}
pub enum Status { Idle, Code(n: i64) }
pub struct Check { name: String }
pub struct Counts { n: i64 }
pub struct Review { checks: Vec<Check>, counts: Counts, status: Status }
pub fn mixed() -> Review ! alloc {
    return Review { checks: vec_new::<Check>(), counts: Counts { n: 5 }, status: Status::Code(9) };
}
""")
    subprocess.run([compiler, mixed, "--backend", "llvm", "--emit", "ll", "-o", ll,
                    "--rust-bindings", work / "mixed.rs"], check=True)
    ir = ll.read_text()
    words = definition("pruv_abi_bytes")
    assert "zext i8" in words and "getelementptr inbounds i64" in words, words
    subprocess.run(["clang", "-O2", "-c", ll, "-o", work / "mixed.o"], check=True)
    caller = work / "mixed_caller.rs"
    caller.write_text("""mod mixed;
fn main() {
    let r = mixed::mixed();
    assert!(r.checks.is_empty());
    assert_eq!(r.counts.n, 5);
    assert!(matches!(r.status, mixed::Status::Code(9)));
}
""")
    exe = work / "mixed_caller"
    subprocess.run([RUSTC, "--edition=2021", caller, "-o", exe, "-C", f"link-arg={work / 'mixed.o'}",
                    "-C", f"link-arg={work / 'rt.o'}"], check=True)
    subprocess.run([exe], check=True)
    subprocess.run([compiler, mixed, "--backend", "rust", "--emit", "rs", "-o", work / "mixed.rs"], check=True)
    subprocess.run([RUSTC, "--edition=2021", caller, "-o", exe], check=True)
    subprocess.run([exe], check=True)

    # Distinct arm scopes may reuse a name. The root optimization keys by name,
    # so a statement binder shadowed by a value-match binder must stay mirrored.
    shadow = work / "shadow.pruv"
    shadow.write_text("""pub struct A { x: i64 }
pub struct B { x: i64, y: i64 }
pub fn sizes(a: Option<Vec<A>>, b: Option<Vec<B>>) -> i64 {
    match a { None => {} Some(v) => { if len(v) == 0 { return 0; } } }
    return match b { None => 0, Some(v) => i64(len(v)) };
}
""")
    subprocess.run([compiler, shadow, "--backend", "llvm", "--emit", "ll", "-o", ll,
                    "--rust-bindings", work / "shadow.rs"], check=True)
    assert "@pruv_abi_sizes__hostview(" not in ll.read_text()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pruvc", type=Path, default=ROOT / "pruvc-rs/target/release/pruvc")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="p12g2_svec_") as tmp:
        check(Path(tmp), args.pruvc.resolve())
        check_extra(Path(tmp), args.pruvc.resolve())
        check_nested_reader(Path(tmp), args.pruvc.resolve())
