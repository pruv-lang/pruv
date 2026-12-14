#!/usr/bin/env python3
"""Exercise R-6p-23 layouts and ownership through the raw and typed entries."""
import argparse
import json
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


def check_growth_and_payloads(compiler, work):
    growth = ROOT / "tests/spec/r6f_21_inout_vec_param.pruv"
    payloads = ROOT / "tests/spec/r6p_21_entry_option_vec.pruv"
    source = work / "both.pruv"
    source.write_text(growth.read_text() + payloads.read_text())
    main, sol, exe = work / "main.rs", work / "sol.rs", work / "caller"
    ll, obj, rt = work / "host.ll", work / "host.o", work / "rt.o"
    main.write_text("""mod sol;
fn main() {
    if std::env::args().len() > 1 {
        sol::grow(&mut vec![0; 1000], 1);
        panic!("expected a precondition failure");
    }
    for mut v in [Vec::new(), Vec::with_capacity(8), vec![4, 5]] {
        let mut expected = v.clone();
        for n in [3, i64::MIN, i64::MAX] {
            let spare = v.capacity() > v.len();
            let before = (v.as_ptr(), v.capacity());
            expected.push(n);
            assert_eq!(sol::grow(&mut v, n), expected.len() as i64);
            assert_eq!(v, expected);
            if spare { assert_eq!(before, (v.as_ptr(), v.capacity())); }
        }
    }
    let mut v = Vec::new();
    assert_eq!(sol::push_error(&mut v), Err(-1));
    assert_eq!(v, [42]);
    for present in [true, false] {
        let card = sol::card(-7, present);
        assert_eq!(card.verify, present.then(|| vec![-7]));
        assert_eq!(card.flags, present.then(Vec::new));
        let mut ids = Vec::with_capacity(7);
        ids.push(-3);
        let before = (ids.as_ptr(), ids.capacity());
        let e = sol::Event { key: "entry".into(), ids: Some(ids), vec_in: Some(vec![true, false]) };
        let out = sol::maybe(e, present);
        assert_eq!(out.is_some(), present);
        if let Some(out) = out {
            let ids = out.ids.unwrap();
            assert_eq!(before, (ids.as_ptr(), ids.capacity()));
            assert_eq!(ids, [-3]);
            assert_eq!(out.vec_in, Some(vec![true, false]));
            assert_eq!(out.key, "entry");
        }
    }
    for n in [0, 1u64 << 63, u64::MAX] {
        assert!(matches!(sol::status(n, false), Ok(x) if x == n));
        assert!(matches!(sol::status(n, true), Err(sol::Probe::Missing)));
        assert!(matches!(sol::propagate(Ok(n)), Ok(1)));
        assert!(matches!(sol::propagate(Err(sol::Probe::Failed)), Err(sol::Probe::Failed)));
        let map = std::collections::HashMap::from([(String::from("k"), n as usize)]);
        assert_eq!(sol::lookup(n as usize), map["k"]);
    }
}
""")
    for backend in ("rust", "llvm"):
        link = []
        if backend == "rust":
            subprocess.run([compiler, source, "--emit", "rs", "-o", sol], check=True)
        else:
            # A second vector function must not supply missing declarations for grow.
            subprocess.run([compiler, growth, "--backend", backend, "--emit", "ll", "-o", ll], check=True)
            subprocess.run(["clang", "-c", ll, "-o", obj], check=True)
            subprocess.run([compiler, source, "--backend", backend, "--emit", "ll", "-o", ll,
                            "--rust-bindings", sol], check=True)
            assert "@pruv_abi_grow(" not in ll.read_text()
            subprocess.run(["clang", "-O2", "-c", ll, "-o", obj], check=True)
            subprocess.run(["clang", "-O2", "-DPRUV_RUST_ALLOCATOR", "-c", RUNTIME, "-o", rt], check=True)
            link = ["-C", f"link-arg={obj}", "-C", f"link-arg={rt}"]
        subprocess.run([RUSTC, "--edition=2021", "-O", main, "-o", exe, *link], check=True)
        subprocess.run([exe], check=True)
        failed = subprocess.run([exe, "requires"], capture_output=True, text=True)
        assert failed.returncode == 101 and "requires violated" in failed.stderr, failed


def check_admission_limits(compiler, work):
    cases = [
        ("entry_signature", "pub enum Tree { Empty, Node(value: i64, left: Tree, right: Tree) } "
         "pub fn f(t: Tree) -> Tree ! alloc { return Tree::Empty; }"),
        ("entry_signature", "pub enum Json { Null, List(items: Vec<Json>) } "
         "pub fn f(value: Json) -> i64 { match value { Json::Null => { return 0; } "
         "Json::List(xs) => { return len(xs); } } }"),
        ("recursive_type", "pub enum Bad { Next(child: Bad) } pub fn f(x: Bad) -> i64 { return 0; }"),
        ("foreign_owned_type", "pub struct Stored { name: str, n: i64 } "
         "pub fn f(v: Vec<Stored>) -> i64 { return len(v); }"),
        # R-6f-3a admits a String-to-i64 index on Rust, but not a boolean map.
        ("entry_signature", "pub struct FileMap { files: HashMap<String, bool> } "
         "pub fn f() -> FileMap ! alloc { return FileMap { files: map_new::<String, bool>() }; }"),
        # A synthesized tuple is not a named index record.
        ("entry_signature", "pub fn f() -> (HashMap<String, i64>, i64) ! alloc { "
         "return (map_new::<String, i64>(), 0); }"),
        ("small_int_unsupported", "pub enum E { Bad(n: i64) } "
         "pub fn f(n: u64) -> Result<u64, E> { return Ok::<u64, E>(n); }"),
        ("small_int_unsupported", "pub fn f() -> i64 ! alloc { "
         "let m: HashMap<i64, usize> = map_new::<i64, usize>(); return len(m); }"),
    ]
    src = work / "limits.pruv"
    for code, source in cases:
        src.write_text(source)
        for backend in ("rust", "llvm"):
            child = subprocess.run([compiler, src, "--backend", backend, "-o", work / "out"],
                                   capture_output=True, text=True)
            diag = json.loads((child.stdout + child.stderr).splitlines()[0])
            assert (child.returncode, diag["stage"], diag["code"]) == (1, "type", code), (source, diag)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pruvc", type=Path, default=ROOT / "pruvc-rs/target/release/pruvc")
    with tempfile.TemporaryDirectory(prefix="wide_int_") as tmp:
        compiler = parser.parse_args().pruvc.resolve()
        check(compiler, Path(tmp))
        check_growth_and_payloads(compiler, Path(tmp))
        check_admission_limits(compiler, Path(tmp))
    print("wide integer ABI passed")
