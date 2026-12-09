#!/usr/bin/env python3
"""LGD5-S1: a native object (`pruvc --emit obj`, `pruvc-ir-tool obj`) holds one copy of an entry body that both the raw
`pruv_abi_f` and its `pruv_abi_f__typed` twin call; a small body stays inlined into both. The .ll text (LTO input) keeps
the alwaysinline body. Usage: check_one_entry_body.py [PRUVC [WORKDIR]] (pruvc-ir-tool is taken from PRUVC's folder)"""
import os, pathlib, shutil, subprocess, sys, tempfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
LOOP = """
    let mut s: i64 = 0;
    for i in 0..len(v) invariant true {
        let n: i64 = vec_get::<R>(v, i).n;
        if len(vec_get::<R>(v, i).name) > k { s = wrapping_add(s, n); } else { s = wrapping_add(s, wrapping_mul(n, -3)); }
        if n > 100 { s = wrapping_mul(s, 7); }
    }
"""
SRC = f"""
pub struct R {{ name: String, n: i64 }}
pub struct P {{ a: i64, b: i64 }}
pub fn big(v: Vec<R>, k: i64) -> i64 {{{LOOP}    return s;
}}
pub fn pick(v: Vec<R>, k: i64) -> P requires k >= 0 {{{LOOP}    return P {{ a: s, b: k }};
}}
pub fn small(x: i64) -> i64 {{ return wrapping_add(x, 1); }}
"""


def local_bodies(names, fn):
    return [n for n in names if n.startswith(fn + "__pruv_") and n.endswith(("__pruv_body", "__pruv_entry"))]


def main():
    pruvc = sys.argv[1] if len(sys.argv) > 1 else str(ROOT / "pruvc-rs/target/release/pruvc")
    work = pathlib.Path(sys.argv[2] if len(sys.argv) > 2 else tempfile.mkdtemp(prefix="one_entry_body."))
    work.mkdir(parents=True, exist_ok=True)
    tool = os.path.join(os.path.dirname(pruvc), "pruvc-ir-tool")
    src = work / "one_body.pruv"
    src.write_text(SRC)
    nm = shutil.which("llvm-nm") or shutil.which("nm")
    problems = []
    c = subprocess.run([pruvc, str(src), "--backend", "llvm", "-o", str(work / "a.ll")], capture_output=True, text=True)
    ll = (work / "a.ll").read_text() if c.returncode == 0 else ""
    if c.returncode != 0:
        problems.append(f"pruvc --emit ll: {c.stdout}{c.stderr}")
    big_def = [l for l in ll.splitlines() if l.startswith("define") and "@big__pruv_body(" in l]
    if not big_def or not big_def[0].endswith(" alwaysinline {") or " noinline {" in ll:
        problems.append(f"ll output changed: the LTO input must keep the alwaysinline body: {big_def}")
    builds = [("pruvc --emit obj", [pruvc, src, "--backend", "llvm", "--emit", "obj", "-o", work / "a.o"], work / "a.o")]
    if os.path.exists(tool):
        builds.append(("pruvc-ir-tool obj", [tool, "obj", work / "a.ll", "-o", work / "b.o"], work / "b.o"))
    else:
        problems.append(f"no {tool}")
    for label, cmd, obj in builds:
        c = subprocess.run([str(x) for x in cmd], capture_output=True, text=True)
        if c.returncode != 0:
            problems.append(f"{label}: {c.stdout}{c.stderr}")
            continue
        names = [l.split()[-1].lstrip("_") for l in subprocess.run([nm, obj], capture_output=True, text=True).stdout.splitlines() if l.split()]
        for fn in ("big", "pick"):
            if len(local_bodies(names, fn)) != 1:
                problems.append(f"{label}: {fn}: want one shared entry body symbol, got {local_bodies(names, fn)}")
        if local_bodies(names, "small"):
            problems.append(f"{label}: small body not inlined: {local_bodies(names, 'small')}")
        for fn in ("big", "pick", "small"):
            for s in (f"pruv_abi_{fn}", f"pruv_abi_{fn}__typed"):
                if s not in names:
                    problems.append(f"{label}: missing {s}")
    print("\n".join(problems) or "ok")
    sys.exit(1 if problems else 0)


main()
