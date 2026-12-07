#!/usr/bin/env python3
"""Exercise active Option payloads, record ownership and nested overlap."""
import argparse
from pathlib import Path
import subprocess
import tempfile

from check_owned_abi import HERE, ROOT, RUNTIME, RUSTC, check_process


def check(work, compiler):
    source = HERE / "winci/src/p12g_option.pruv"
    ll, bindings, exe = work / "option.ll", work / "sol.rs", work / "caller"
    for flag in ("--no-verify", "--trust-callers"):
        subprocess.run([compiler, source, "--backend", "llvm", "--emit", "ll", "-o", ll,
                        "--rust-bindings", bindings, "--owned-header", work / "p12g_option.h", flag], check=True)
        subprocess.run(["clang", "-O2", "-DPRUV_COUNT_ALLOCS", "-I", work, "-I", RUNTIME.parent,
                        HERE / "winci/c_caller_p12g_option.c", RUNTIME, ll, "-o", exe], check=True)
        check_process([exe], 0, "", "2 2")
        for mode, reason in [("enum", "256 (record tag or pointer)"),
                             ("option", "2 (record tag or pointer)"),
                             ("bool", "2 (bool 0..=1)"), ("row_utf8", "0 (str UTF-8, byte offset)"),
                             ("row_descriptor", "2 (len of owned buffer)")]:
            check_process([exe, mode], 101, f"pruv: invalid representation: {reason}\n", "2 0")
        child = subprocess.run([exe, "overlap"], text=True, capture_output=True)
        assert child.returncode == 101 and "overlapping argument storage" in child.stderr, child
        assert child.stderr.endswith("pruv-alloc-balance: 2 0\n"), child

    obj, runtime = work / "option.o", work / "runtime.o"
    subprocess.run(["clang", "-O2", "-c", ll, "-o", obj], check=True)
    subprocess.run(["clang", "-O2", "-DPRUV_RUST_ALLOCATOR", "-DPRUV_COUNT_ALLOCS", "-c",
                    RUNTIME, "-o", runtime], check=True)
    main = work / "main.rs"
    main.write_text("""mod sol;
fn event() -> sol::pruv_elements::Event {
    use sol::{pruv_elements::*, pruv_owned::PruvOwned};
    Event {
        kind: EventKind::Text(PruvOwned::from_slice(b"tag")), status: Status::Seen,
        at_ms: PruvOption::Some(5), key: PruvOwned::from_slice(b"key"),
        ids: PruvOwned::from_slice(&[1, 2]),
        latest: PruvOption::Some(Inner { ids: PruvOwned::from_slice(&[7]) }),
        note: PruvOption::Some(PruvOwned::from_slice(b"note")), flag: PruvOption::Some(true),
        bits: PruvOwned::with_capacity(0), labels: PruvOwned::with_capacity(0),
        items: PruvOwned::with_capacity(0),
    }
}
fn main() {
    use sol::pruv_owned::PruvOwned;
    if let Some(mode) = std::env::args().nth(1) {
        let mut row = event();
        let bad = PruvOwned::from_slice(&[b'a', 0xff]);
        match mode.as_str() {
            "string" => {
                row.labels = PruvOwned::with_capacity(1);
                row.labels.push(bad);
            }
            "record" => {
                row.key = bad;
                PruvOwned::with_capacity(1).push(row);
            }
            _ => unreachable!(),
        }
        return;
    }
    let item = sol::keep(event());
    assert_eq!(sol::read(&item), 2);
    let mut rows = sol::pruv_owned::PruvOwned::with_capacity(2);
    rows.push(item);
    assert_eq!(sol::read_rows(&rows), 1);
    let rows = sol::rows(rows);
    assert_eq!(sol::read(&rows.as_slice()[0]), 2);
    drop(rows);
}
""")
    subprocess.run([RUSTC, "--edition=2021", "-O", main, "-o", exe,
                    "-C", f"link-arg={obj}", "-C", f"link-arg={runtime}"], check=True)
    check_process([exe], 0, "", "6 6")
    for mode in ("record", "string"):
        child = subprocess.run([exe, mode], text=True, capture_output=True)
        assert child.returncode == 101, child
        assert "pruv: invalid representation: 1 (str UTF-8, byte offset)" in child.stderr, child


NESTED = """pub struct S { flag: Option<bool> }
pub struct Holder { rows: Vec<S> }
pub enum E { Empty, Data(s: S, text: String) }
pub fn read(h: Holder) -> i64 { return 1; }
pub fn read_e(e: E) -> i64 { return 7; }
"""

NESTED_C = """#include "nested.h"
#include <stdint.h>
#include <string.h>
int64_t pruv_abi_read_e(const E *);
int main(int argc, char **argv) {
    if (!strcmp(argv[1], "free")) {
        pruv_element_Holder h = {0};
        h.f_rows = (pruv_owned_v1){pruv_owned_alloc_v1(1, 2, 1), 0, 1};
        pruv_element_Holder_free_fields(&h);
        return 0;
    }
    E e = {0};
    e.tag = 1;
    if (!strcmp(argv[1], "tag")) e.payload.Data.f_s.f_flag.tag = 2;
    if (!strcmp(argv[1], "bool")) e.payload.Data.f_s.f_flag = (pruv_option_bool){1, 2};
    return (int)pruv_abi_read_e(&e);
}
"""


def check_nested(work, compiler):
    """A record of scalar Option fields reached as a Vec element or enum payload keeps native checks and cleanup."""
    source, c, ll, exe = work / "nested.pruv", work / "nested.c", work / "nested.ll", work / "nested"
    source.write_text(NESTED)
    c.write_text(NESTED_C)
    subprocess.run([compiler, source, "--backend", "llvm", "--emit", "ll", "-o", ll,
                    "--rust-bindings", work / "nested.rs", "--owned-header", work / "nested.h"], check=True)
    subprocess.run(["clang", "-O2", "-DPRUV_COUNT_ALLOCS", "-I", work, "-I", RUNTIME.parent, c, RUNTIME, ll,
                    "-o", exe], check=True)
    check_process([exe, "free"], 0, "", "1 1")
    for mode, reason in [("tag", "2 (record tag or pointer)"), ("bool", "2 (bool 0..=1)")]:
        check_process([exe, mode], 101, f"pruv: invalid representation: {reason}\n", "0 0")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--pruvc", type=Path, default=ROOT / "pruvc-rs/target/release/pruvc")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as work:
        check(Path(work), args.pruvc.resolve())
        check_nested(Path(work), args.pruvc.resolve())
