#!/usr/bin/env python3
"""GAPFIX-1b: a relaxed Vec<String> host signature has no raw C symbol, only the typed one (standard library only).

Usage: python3 tests/abi/check_vecstr_typed_only.py [--pruvc PATH]
The raw `pruv_abi_<f>` entry checks no overlap of string element buffers (two `take` vectors sharing a string buffer
would double-free, an `inout` array write could overwrite string bytes), so a signature that only the relaxed
`host_vec_string` rule accepts is emitted without it; the safe Rust binding calls `pruv_abi_<f>__typed`. Cases:
  take_two   `take` Vec<String> x2 beside arrays   -> only __typed is defined; a C caller of the raw symbol fails to link
  read_inout read Vec<String> beside `inout` array -> only __typed is defined; a C caller of the raw symbol fails to link
  old_take   sole `take` Vec<String> beside an int -> raw and __typed are defined and the raw one runs from C
Exit: 0 all pass / 1 some fail.
"""
import argparse
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
RUNTIME = ROOT / "pruvc" / "runtime.c"

SOURCE = """pub fn take_two(take a: Vec<String>, ok: [bool], take b: Vec<String>) -> i64 ! alloc
  requires len(a) == len(ok)
{ return len(a) + len(b); }

pub fn read_inout(words: Vec<String>, inout counts: [i64]) -> ()
  requires len(counts) == len(words)
  ensures len(counts) == len(old(counts))
{ return; }

pub fn old_take(take a: Vec<String>, n: i64) -> i64 ! alloc
{ return len(a) + n; }
"""


def defines(ll, name):
    return [l for l in ll.splitlines() if l.startswith("define ") and f" @pruv_abi_{name}(" in l]


def typed(ll, name):
    return [l for l in ll.splitlines() if l.startswith("define ") and f" @pruv_abi_{name}__typed(" in l]


def link(work, ll, decl, call):
    main = work / "caller.c"
    main.write_text(f"{decl}\nint main(void) {{ {call} return 0; }}\n")
    return subprocess.run(["clang", "-O0", main, RUNTIME, ll, "-o", work / "caller"], capture_output=True, text=True)


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--pruvc", type=Path, default=ROOT / "pruvc-rs/target/release/pruvc")
    args = ap.parse_args()
    fails = []
    with tempfile.TemporaryDirectory(prefix="gf1b_") as tmp:
        work = Path(tmp)
        src, ll_path = work / "v.pruv", work / "v.ll"
        src.write_text(SOURCE)
        r = subprocess.run([str(args.pruvc.resolve()), str(src), "--backend", "llvm", "--emit", "ll", "-o", str(ll_path), "--no-verify"],
                           capture_output=True, text=True)
        if r.returncode != 0:
            print("FAIL compile:", r.stderr[-400:]); return 1
        ll = ll_path.read_text()
        for name in ("take_two", "read_inout"):
            if defines(ll, name) or len(typed(ll, name)) != 1:
                fails.append(f"{name}: expected only __typed, raw={len(defines(ll, name))} typed={len(typed(ll, name))}")
            c = link(work, ll_path, f"extern long pruv_abi_{name}(void);", f"void (*volatile p)(void) = (void (*)(void))pruv_abi_{name}; (void)p;")
            if c.returncode == 0 or f"pruv_abi_{name}" not in c.stderr:
                fails.append(f"{name}: a C caller of the raw symbol must fail to link: {c.stderr[-200:]}")
        if len(defines(ll, "old_take")) != 1 or len(typed(ll, "old_take")) != 1:
            fails.append("old_take: expected raw and typed defines")
        c = link(work, ll_path, "extern long pruv_abi_old_take(void *, long);", "void (*volatile p)(void) = (void (*)(void))pruv_abi_old_take; (void)p;")
        if c.returncode != 0:
            fails.append(f"old_take: raw symbol must link: {c.stderr[-200:]}")
    for f in fails:
        print("FAIL", f)
    print("ok" if not fails else f"{len(fails)} failed")
    return 1 if fails else 0


if __name__ == "__main__":
    sys.exit(main())
