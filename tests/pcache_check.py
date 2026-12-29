"""Proof-cache verdict cross-check: the proof cache must never change a verdict.

usage: python tests/pcache_check.py [--only GROUP]... [--sample-prefix PATH] [--no-engineimport] [--no-mutants]
                                    [--compiler-path PATH] [--work DIR]

Runs the same corpus three times and compares the verdicts of every compiler call:
  cold  no cache flags at all;
  fill  `--proof-cache DIR/proofs --module-cache DIR/modules` on every call, DIR empty at the start (programs of the
        corpus reuse each other's entries within the pass);
  warm  the same flags and the DIR the fill pass left behind.
Corpus: tests/run_all.py --only GROUP --backend rust for each GROUP (default must_reject and examples; run_all records
the verdicts with --verdicts and adds the cache flags with --cache-dir), plus the pkgs/engineimport bundle root.
A verdict is the result kind (ok/reject/...) and the sorted (stage, code, file, line, col) of every JSON diagnostic.
The script also compares the set of run_all rows that failed in each pass.

Mutants (key sensitivity): each case compiles a base program into a fresh cache, then a changed program (or the same
program with another backend) with that cache, and the changed program's verdict must equal its verdict without a
cache, and so must its generated code. The changes are ones the function-record key and the query key must cover: a
callee's requires, a callee's ensures used through a chain of calls, a struct invariant, and a backend switch (same
program; only the generated code can tell a record reused across backends).

Prints one line per difference and `pcache: N calls compared, M differences`; exit 0 only when nothing differs."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path.insert(0, str(HERE))
import compiler_driver as CD  # noqa: E402
import run_all as RA  # noqa: E402

PASSES = ("cold", "fill", "warm")
ENGINEIMPORT = ROOT / "pkgs" / "engineimport"

MUTANTS = {
    # the caller's proof needs the callee's requires; a stronger requires must fail the caller
    "callee_requires": (
        "fn inc(x: i64) -> i64\n  requires 0 <= x && x <= {bound}\n  ensures result == x + 1\n{{ let mut y: i64 = x; y = y + 1; return y; }}\n\n"
        "pub fn f(x: i64) -> i64\n  requires 0 <= x && x <= 5\n  ensures result == x + 1\n{{ return inc(x); }}\n",
        {"bound": "10"}, {"bound": "3"}),
    # c's ensures is used by b (twice), b's by a: a weaker c fails b; a still holds through b's unchanged ensures
    "transitive_contract": (
        "fn c(x: i64) -> i64\n  requires 0 <= x && x <= 100\n  ensures {ens}\n{{ let mut y: i64 = x; y = y + 1; return y; }}\n\n"
        "fn b(x: i64) -> i64\n  requires 0 <= x && x <= 50\n  ensures result == x + 2\n{{ let mut y: i64 = c(c(x)); return y; }}\n\n"
        "pub fn a(x: i64) -> i64\n  requires 0 <= x && x <= 10\n  ensures result == x + 4\n{{ return b(b(x)); }}\n",
        {"ens": "result == x + 1"}, {"ens": "result >= x"}),
    # the struct invariant is part of the type item the function's key reaches
    "struct_invariant": (
        "struct P {{\n  v: i64,\n  invariant v >= 0 && v <= {hi}\n}}\n\n"
        "fn get(p: P) -> i64\n  ensures result <= 10\n{{ return p.v; }}\n\n"
        "pub fn run(v: i64) -> i64\n  requires 0 <= v && v <= 10\n  ensures result <= 10\n"
        "{{ let p: P = P {{ v: v }}; return get(p); }}\n",
        {"hi": "10"}, {"hi": "20"}),
}


def run_group(group, cache, verdicts, args):
    """run_all.py for one group; returns the names of the failed rows"""
    cmd = [sys.executable, str(HERE / "run_all.py"), "--only", group, "--backend", "rust", "--verdicts", str(verdicts)]
    if cache:
        cmd += ["--cache-dir", str(cache)]
    if args.sample_prefix:
        cmd += ["--sample-prefix", args.sample_prefix]
    if args.compiler_path:
        cmd += ["--compiler-path", args.compiler_path]
    verdicts.unlink(missing_ok=True)
    proc = subprocess.run(cmd, capture_output=True, text=True)
    if not verdicts.exists():
        sys.exit("run_all --only %s wrote no verdicts (exit %d):\n%s" % (group, proc.returncode, proc.stdout[-2000:] +
                                                                         proc.stderr[-2000:]))
    return {line[len("FAIL "):].split("  -- ", 1)[0] for line in proc.stdout.splitlines() if line.startswith("FAIL ")}


def load(path):
    return {json.dumps(k): v for k, v in (json.loads(line) for line in path.read_text().splitlines())}


def set_cache(cache):
    RA.CACHE_FLAGS[:] = ([] if cache is None else
                         ["--proof-cache", str(cache / "proofs"), "--module-cache", str(cache / "modules")])


def calls(fn):
    """the verdicts of the RA.pruvc calls fn makes (same format as run_all --verdicts)"""
    RA.VERDICTS = {}
    try:
        fn()
        return dict(RA.VERDICTS)
    finally:
        RA.VERDICTS = None


def engineimport_flags():
    return ["--manifest", str(ENGINEIMPORT / "pruv.json"), "--rust-extern", "pruv_str=" + str(ENGINEIMPORT.parent / "json" / "adapter"),
            "--emit", "rs"]


def engineimport(work, cache):
    set_cache(cache)
    # The cold pass proves the whole bundle one query at a time, past the default limit; cvc5_check.py allows the same.
    return calls(lambda: RA.pruvc(str(ENGINEIMPORT / "root.pruv"), str(work / "engineimport.rs"), engineimport_flags(),
                                  timeout=3600))


def mutants(work):
    """[(case, (verdict, output bytes) primed with the base, the same without a cache, base verdict)]"""
    out = []
    shutil.rmtree(work / "mutants", ignore_errors=True)
    cases = [(name, text.format(**base), text.format(**mutant), "rust", "rust")
             for name, (text, base, mutant) in MUTANTS.items()]
    text, base, _ = MUTANTS["transitive_contract"]
    cases.append(("backend_switch", text.format(**base), text.format(**base), "rust", "llvm"))
    for name, before, after, b1, b2 in cases:
        d = work / "mutants" / name
        d.mkdir(parents=True)
        src = d / "m.pruv"

        def compile_(text, backend, cache):
            src.write_text(text)
            set_cache(cache)
            flags = ["--emit", "ll"] if backend == "llvm" else []
            out_file = d / "out"
            if out_file.exists():
                out_file.unlink()
            v = calls(lambda: RA.pruvc(str(src), str(out_file), flags, backend))
            # the generated code too: a record reused across backends would keep the verdict and change the output
            return v, (out_file.read_bytes() if out_file.exists() else None)

        cache = d / "cache"
        primed, _ = compile_(before, b1, cache)
        warm = compile_(after, b2, cache)
        cold = compile_(after, b2, None)
        out.append((name, warm, cold, primed))
    return out


def main():
    p = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    p.add_argument("--only", action="append", help="run_all group (repeatable; default must_reject and examples)")
    p.add_argument("--sample-prefix")
    p.add_argument("--no-engineimport", action="store_true")
    p.add_argument("--no-mutants", action="store_true")
    p.add_argument("--compiler-path")
    p.add_argument("--work", type=Path, help="keep the verdict files and caches here (default: a removed temp dir)")
    args = p.parse_args()
    groups = args.only or ["must_reject", "examples"]
    RA.DRIVER = CD.make_driver("rs", args.compiler_path)
    work = args.work or Path(tempfile.mkdtemp(prefix="pcache_"))
    work.mkdir(parents=True, exist_ok=True)
    diffs = []
    compared = 0
    try:
        cache = work / "cache"
        shutil.rmtree(cache, ignore_errors=True)
        verdicts = {}
        failed = {}
        for name in PASSES:
            c = None if name == "cold" else cache
            verdicts[name], failed[name] = {}, set()
            for g in groups:
                path = work / ("%s.%s.jsonl" % (name, g))
                failed[name] |= run_group(g, c, path, args)
                verdicts[name].update(load(path))
            if not args.no_engineimport:
                verdicts[name].update(engineimport(work, c))
            print("%s: %d calls, %d failed rows" % (name, len(verdicts[name]), len(failed[name])), flush=True)
        stored = sum(len(fs) for _, _, fs in os.walk(cache))
        print("cache files after fill+warm: %d" % stored)
        if not stored:
            diffs.append("cache stayed empty: the cached passes did not exercise the cache")
        keys = sorted(set().union(*verdicts.values()))
        compared += len(keys)
        for k in keys:
            got = [verdicts[n].get(k) for n in PASSES]
            if got[1:] != got[:1] * 2:
                diffs.append("VERDICT %s: %s" % (k, "  ".join("%s=%s" % (n, json.dumps(v)) for n, v in zip(PASSES, got))))
        for n in PASSES[1:]:
            for row in sorted(failed[n] ^ failed["cold"]):
                diffs.append("ROW %s: failed in %s, not in %s" % (
                    row, *(("cold", n) if row in failed["cold"] else (n, "cold"))))
        if not args.no_mutants:
            for name, warm, cold, primed in mutants(work):
                compared += 1
                kinds = [v[0][0] for v in list(primed.values()) + list(cold[0].values())]
                if warm != cold:
                    diffs.append("MUTANT %s: primed cache %s, no cache %s%s" % (
                        name, json.dumps(warm[0]), json.dumps(cold[0]),
                        "" if warm[0] != cold[0] else " (same verdict, different generated code)"))
                elif kinds != (["ok", "ok"] if name == "backend_switch" else ["ok", "reject"]):
                    diffs.append("MUTANT %s: unexpected base/mutant kinds %s" % (name, kinds))
    finally:
        if not args.work:
            shutil.rmtree(work, ignore_errors=True)
    for d in diffs:
        print(d)
    print("pcache: %d calls compared, %d differences" % (compared, len(diffs)))
    return 1 if diffs else 0


if __name__ == "__main__":
    sys.exit(main())
