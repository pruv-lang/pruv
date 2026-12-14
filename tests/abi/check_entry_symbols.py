#!/usr/bin/env python3
"""LGD5-T1 (GAPFIX-14c3): the exact set of defined `pruv_abi_*` symbols per program, in every native object path
(`pruvc --emit obj`, `pruvc-ir-tool obj`, the tests/llvm_lto.py plain `clang -c` host path). The set is pinned twice:
by a literal list below and by the `--abi-manifest` entries (symbol + typed_symbol), so a stray, missing or renamed
entry symbol (a scalar-only f64 entry growing a twin, a private fn getting an entry, a package prefix lost) fails.
Usage: check_entry_symbols.py [PRUVC [WORKDIR]] (pruvc-ir-tool is taken from PRUVC's folder)"""
import json, os, pathlib, platform, shutil, subprocess, sys, tempfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
RECORDS = """
pub struct R { name: String, n: i64 }
pub fn total(v: Vec<R>) -> i64 { let mut s: i64 = 0; for i in 0..len(v) invariant true { s = wrapping_add(s, vec_get::<R>(v, i).n); } return s; }
pub fn first(v: Vec<R>) -> i64 requires len(v) > 0 { return vec_get::<R>(v, 0).n; }
pub fn bump(inout r: R) -> () { r.n = wrapping_add(r.n, 1); }
pub fn k(x: i64) -> i64 { return helper(x); }
fn helper(x: i64) -> i64 { return wrapping_add(x, 1); }
"""
FLOATS = """
pub struct Pair { x: f64, y: f64 }
pub fn pair(p: Pair) -> Pair { return p; }
pub fn avg(x: f64, y: f64) -> f64 { return (x + y) / 2.0; }
pub fn head(v: [f64]) -> f64 { if len(v) > 0 { return v[0]; } return 0.0; }
pub fn k(x: i64) -> i64 { return hidden(x); }
fn hidden(x: i64) -> i64 { return x; }
"""
# (label, source or existing .pruv path, extra pruvc flags, exact defined pruv_abi_* set)
PROGRAMS = [
    ("records", RECORDS, [], {"pruv_abi_total", "pruv_abi_total__hostview", "pruv_abi_first", "pruv_abi_first__hostview",
                              "pruv_abi_bump", "pruv_abi_bump__typed", "pruv_abi_k", "pruv_abi_k__typed"}),
    ("floats", FLOATS, [], {"pruv_abi_pair", "pruv_abi_pair__typed", "pruv_abi_avg", "pruv_abi_head",
                             "pruv_abi_k", "pruv_abi_k__typed"}),
    # GAPFIX14C3-B2: the raw C ABI excludes sealed records (SPEC R-6f-20): their entries have only the `__typed` twin
    ("sealed records", ROOT / "tests/spec/r6f_20_sealed_basic.pruv", [], {"pruv_abi_mk__typed", "pruv_abi_remaining__typed"}),
    ("f64 + [bool] raw c package", ROOT / "tests/runtime/g14c3_rt_f64_bool_bytes.pruv",
     ["--manifest", str(ROOT / "tests/runtime/g14c3_rt_f64_bool_bytes.manifest")], {"fbool__pruv_abi_mix"}),
]


def defined(nm, obj):
    """global defined symbols naming pruv_abi_ (text, weak, data, GNU unique `u`: any a C host could link); the leading `_` is
    dropped only on Mach-O, where the C name has it (ELF and x64 COFF names are taken as written)"""
    out = subprocess.run([nm, "-g", str(obj)], capture_output=True, text=True).stdout
    names = set()
    for line in out.splitlines():
        f = line.split()
        if len(f) >= 3 and f[1] not in ("U", "w", "v") and "pruv_abi_" in f[2]:
            names.add(f[2][1:] if sys.platform == "darwin" and f[2].startswith("_") else f[2])
    return names


def main():
    pruvc = sys.argv[1] if len(sys.argv) > 1 else str(ROOT / "pruvc-rs/target/release/pruvc")
    work = pathlib.Path(sys.argv[2] if len(sys.argv) > 2 else tempfile.mkdtemp(prefix="entry_symbols."))
    work.mkdir(parents=True, exist_ok=True)
    tool = os.path.join(os.path.dirname(pruvc), "pruvc-ir-tool" + (".exe" if platform.system() == "Windows" else ""))
    nm = shutil.which("llvm-nm") or shutil.which("nm")
    clang = shutil.which("clang")
    problems = []
    if not os.path.exists(tool):
        problems.append(f"no {tool}")
    if not clang:
        problems.append("no clang on PATH for the plain `clang -c` host path")
    for i, (label, src, flags, want) in enumerate(PROGRAMS):
        path = src if isinstance(src, pathlib.Path) else work / f"p{i}.pruv"
        if not isinstance(src, pathlib.Path):
            path.write_text(src)
        ll, mf = work / f"p{i}.ll", work / f"p{i}.abi.json"
        c = subprocess.run([pruvc, str(path), "--backend", "llvm", "-o", str(ll), "--abi-manifest", str(mf)] + flags,
                           capture_output=True, text=True)
        if c.returncode != 0:
            problems.append(f"{label}: pruvc: {c.stdout}{c.stderr}")
            continue
        listed = set()
        for e in json.loads(mf.read_text())["entries"]:
            listed |= {s for s in (e["symbol"], e["typed_symbol"]) if s}
        if listed != want:
            problems.append(f"{label}: --abi-manifest symbols {sorted(listed)} != {sorted(want)}")
        objs = [("pruvc --emit obj", [pruvc, str(path), "--backend", "llvm", "--emit", "obj", "-o", str(work / f"p{i}_a.o")] + flags,
                 work / f"p{i}_a.o")]
        if os.path.exists(tool):
            objs.append(("pruvc-ir-tool obj", [tool, "obj", str(ll), "-o", str(work / f"p{i}_b.o")], work / f"p{i}_b.o"))
            if clang:
                # the tests/llvm_lto.py non-LTO host path (`pruvc-ir-tool share`, then plain `clang -O2 -c`)
                sys.path.insert(0, str(ROOT / "tests"))
                import llvm_lto
                os.environ["PRUV_LTO"], os.environ["PRUV_IR_TOOL"] = "off", tool
                sub = work / f"p{i}_c"
                sub.mkdir(exist_ok=True)
                _, err = llvm_lto.host_objects("rustc", clang, str(ll), str(ROOT / "pruvc/runtime.c"), str(sub), "c")
                if err:
                    problems.append(f"{label}: llvm_lto non-LTO host_objects: {err}")
                else:
                    objs.append(("clang -c (llvm_lto non-LTO)", None, sub / "c_gen.o"))
        for olabel, cmd, obj in objs:
            if cmd:
                c = subprocess.run(cmd, capture_output=True, text=True)
                if c.returncode != 0:
                    problems.append(f"{label} / {olabel}: {c.stdout}{c.stderr}")
                    continue
            got = defined(nm, obj)
            if got != want:
                problems.append(f"{label} / {olabel}: defined {sorted(got)}, want {sorted(want)} "
                                f"(extra {sorted(got - want)}, missing {sorted(want - got)})")
    print("\n".join(problems) or "ok")
    sys.exit(1 if problems else 0)


main()
