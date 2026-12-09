#!/usr/bin/env python3
"""LMAP-XK: verify the row-less auto-approval port, judge it against Lair dc75b4738, mutate it and smoke its speed.

usage: run.py [--only structure|cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]
"""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
ROOT = HERE / "root.pruv"
HAND = HERE / "hand/apprrows.rs"
BACKENDS = ("rust", "llvm")
CELLS = (("unlisted-S", 1000000), ("unlisted-M", 100000), ("unlisted-L", 1000), ("shown-M", 100000))
MUTANTS = (
    ("plan_is_tool", "AKind::Plan => { return false; }", "AKind::Plan => { return true; }"),
    ("pending_counts", "AStatus::Pending => { return false; }",
     "AStatus::Pending => { return vec_get::<Appr>(approvals, at).auto; }"),
    ("any_approval_shows", "Some(k) => { return k == at; }", "Some(k) => { return k >= at; }"),
    ("no_tool_row_needed", "if !set_contains::<ref str>(tools, id) {", "if false && !set_contains::<ref str>(tools, id) {"),
    ("keeps_non_candidates", "if is_candidate(approvals, k) && !shown_in_row(", "if !shown_in_row("),
    ("keeps_shown", "&& !shown_in_row(tools, last, approvals, k) {", "{"),
)


def run(command, env=None, check=True, timeout=900, **kw):
    result = subprocess.run(list(map(str, command)), capture_output=True, text=True, encoding="utf-8",
                            env=env, timeout=timeout, **kw)
    if check and result.returncode:
        raise RuntimeError(f"{command}: exit {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result


def structure():
    pattern = re.compile(r"^(?:pub )?fn (\w+)", re.M)
    pruv, hand = (pattern.findall(p.read_text()) for p in (ROOT, HAND))
    print(f"structure: {len(pruv)} fns, diff vs hand = {int(pruv != hand)}", flush=True)
    return pruv == hand


def build(root, backend, out):
    out.mkdir(parents=True)
    llvm = backend == "llvm"
    binding, ir = out / "solution.rs", out / "solution.ll"
    compiler = os.environ.get("PRUVC_RS") or REPO / "pruvc-rs/target/release/pruvc"
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    cmd = [compiler, root, "--backend", backend, "--emit", "ll" if llvm else "rs", "-o", ir if llvm else binding]
    if llvm:
        cmd += ["--rust-bindings", binding]
    result = run(cmd, check=False)
    if result.returncode:
        return None, (result.stdout + result.stderr).strip()
    link = []
    if llvm:
        sys.path.insert(0, str(REPO / "tests"))
        import llvm_lto
        clang = os.environ.get("CLANG") or os.environ.get("PRUV_CLANG") or "clang"
        link = llvm_lto.bench_link_args(clang, ir, REPO / "pruvc/runtime.c", rustc=rustc)
    harness = out / "main.rs"
    harness.write_text((HERE / "harness.rs").read_text().replace("@SOL@", str(binding)).replace("@HAND@", str(HAND)))
    exe = out / "runner"
    run([rustc, "--edition=2021", "-O", harness, "-o", exe, *link])
    return exe, ""


def differences(exe, cases, lanes=("hand", "pruv")):
    answers = run([exe, "cases"], input="".join(c["input"] + "\n" for c in cases)).stdout.splitlines()
    if len(answers) != len(cases):
        raise RuntimeError(f"expected {len(cases)} answers, got {len(answers)}")
    for case, answer in zip(cases, answers):
        for lane, value in zip(("hand", "pruv"), answer.split("|")):
            if lane in lanes and value != case["expected"]:
                yield lane, case["input"][:200], case["expected"], value


def mutants(cases, work):
    source = ROOT.read_text()
    survivors = []
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise RuntimeError(f"stale mutant {name}: {source.count(old)} occurrences")
        root = work / name / "root.pruv"
        root.parent.mkdir()
        root.write_text(source.replace(old, new, 1))
        shutil.copyfile(HERE / "pruv.json", root.parent / "pruv.json")
        exe, log = build(root, "rust", work / name / "build")
        if exe:
            hits = sum(1 for _ in differences(exe, cases, lanes=("pruv",)))
            status = f"killed by judge ({hits} cases)" if hits else "SURVIVED"
        elif '"verify"' in log and "timeout" not in log.lower():
            status = "killed by proof"
        else:
            status = f"UNRESOLVED: {log[:300]}"
        if not status.startswith("killed"):
            survivors.append(name)
        print(f"mutant {name}: {status}", flush=True)
    print(f"mutants: {len(MUTANTS) - len(survivors)}/{len(MUTANTS)} killed", flush=True)
    return not survivors


def perf(exe, backend, rounds):
    """Smoke only. Hand and Pruv alternate, one process per round, so each has its own max RSS (Linux)."""
    supervisor = ("import resource, subprocess, sys; c = subprocess.run(sys.argv[1:]); "
                  "print(resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss, file=sys.stderr); sys.exit(c.returncode)")
    linux = sys.platform == "linux"
    for cell, calls in CELLS:
        rows, rss = {"hand": [], "pruv": []}, {"hand": 0, "pruv": 0}
        for round_ in range(rounds):
            for lane in (("hand", "pruv") if round_ % 2 == 0 else ("pruv", "hand")):
                command = [exe, "perf", cell, calls, lane]
                result = run([sys.executable, "-c", supervisor, *command] if linux else command)
                rows[lane].append(json.loads(result.stdout))
                if linux:
                    rss[lane] = max(rss[lane], int(result.stderr.splitlines()[-1]))
        mid = {lane: sorted(r["ns"] for r in data)[len(data) // 2] for lane, data in rows.items()}
        mem = {lane: f"allocs/call {data[-1]['allocs_per_call']:g} peak {data[-1]['peak_heap_bytes']} rss_kb {rss[lane]}"
               for lane, data in rows.items()}
        print(f"rs/{backend} {cell}: hand {mid['hand'] / calls:.1f} ns/call, Pruv {mid['pruv'] / calls:.1f} ns/call, "
              f"ratio {mid['pruv'] / mid['hand']:.3f} | hand {mem['hand']} | Pruv {mem['pruv']} (smoke, {rounds} rounds)", flush=True)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--only", choices=("structure", "cases", "mutants", "perf"))
    cli.add_argument("--lair-copy", type=Path, help="Lair source tree at dc75b4738")
    cli.add_argument("--seed", type=int, default=1)
    cli.add_argument("--random", type=int, default=3000)
    cli.add_argument("--rounds", type=int, default=5)
    args = cli.parse_args()
    ok = structure()
    if args.only == "structure":
        return int(not ok)
    with tempfile.TemporaryDirectory(prefix="apprrows-") as tmp:
        work = Path(tmp)
        cases = []
        if args.only != "perf":
            node = os.environ.get("REQ_NODE") or os.environ.get("NODE") or "node"
            copy = args.lair_copy.resolve() if args.lair_copy else ""
            cases = json.loads(run([node, HERE / "judge.mjs", copy, args.seed, args.random]).stdout)
            print(f"Lair dc75b4738: {len(cases)} cases ({sum(c['fixed'] for c in cases)} fixed)", flush=True)
        for backend in BACKENDS:
            if args.only == "mutants":
                break
            exe, log = build(ROOT, backend, work / backend)
            if exe is None:
                print(f"rs/{backend}: {log}")
                ok = False
                continue
            if args.only in (None, "cases"):
                bad = list(differences(exe, cases))
                print(f"rs/{backend}: {len(cases)} cases, {len(bad)} unexplained differences", flush=True)
                for diff in bad[:5]:
                    print("  lane, input, expected, got", diff)
                ok &= not bad
            if args.only in (None, "perf"):
                perf(exe, backend, args.rounds)
        if args.only in (None, "mutants"):
            ok &= mutants(cases, work)
    return int(not ok)


if __name__ == "__main__":
    sys.exit(main())
