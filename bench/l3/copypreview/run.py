#!/usr/bin/env python3
"""Compare copy preview classifications with the pinned Lair TypeScript."""
import argparse
import json
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
PAIRS = ("rust", "llvm")
COMMIT = "8bd72631"
SOURCES = ("src/backend/isolated-copy.ts",)
MUTANTS = {
    "trailing_prefix_only": ("if path[i] == 47 {\n      let prefix", "if path[i] == 47 && i + 1 == len(path) {\n      let prefix"),
    "omit_missing_conflict": ("if missing { return 4; }", "if missing { return 0; }"),
    "allow_extra_lose_name": ("return count < 10;", "return count <= 10;"),
    "reverse_deleted_order": ("str_cmp(vec_get::<String>(paths, prev), vec_get::<String>(paths, i)) <= 0",
                              "str_cmp(vec_get::<String>(paths, prev), vec_get::<String>(paths, i)) >= 0"),
}

def run(command, env, payload=None, check=True):
    result = subprocess.run([str(arg) for arg in command], cwd=HERE, env=env, input=payload,
                            text=True, encoding="utf-8", capture_output=True, timeout=600)
    if check and result.returncode:
        raise RuntimeError(f"{command[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def rustc():
    return os.environ.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"


def compiler_path():
    if os.environ.get("PRUVC_RS"):
        return Path(os.environ["PRUVC_RS"]).resolve()
    for target in (REPO / "pruvc-rs/target", REPO / "target"):
        for profile in ("release", "debug"):
            candidate = target / profile / "pruvc"
            if candidate.is_file():
                return candidate
    candidate = shutil.which("pruvc")
    if candidate:
        return Path(candidate)
    raise RuntimeError("Set PRUVC_RS to an existing Rust pruvc executable")


def load_cases(args, work, env):
    if args.lair_copy:
        copy = args.lair_copy.resolve()
    else:
        copy = work / "lair"
        repo = env.get("LAIR_REPO", str(Path.home() / "Projects/lair"))
        for name in SOURCES:
            path = copy / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(run([env.get("GIT", "git"), "-C", repo, "show", f"{COMMIT}:{name}"], env).stdout.encode("utf-8"))
    cases = json.loads(run(["node", HERE / "judge.mjs", copy, args.seed, args.random], env).stdout)
    print(f"judge: {len(cases)} pinned oracle cases generated", flush=True)
    print(f"judge: {sum(case['expected'] != case['pinned'] for case in cases)} known UTF-16 versus UTF-8 ordering differences", flush=True)
    return cases


def link(out, env, *flags):
    shutil.copyfile(HERE / "harness.rs", out / "harness.rs")
    shutil.copytree(HERE / "hand", out / "hand")
    exe = out / "runner"
    run([rustc(), "--edition=2021", "-O", out / "harness.rs", "-o", exe, *flags], env)
    return exe


def build(compiler, backend, source, out, env):
    out.mkdir()
    root, binding, ir = (out / name for name in ("root.pruv", "solution.rs", "solution.ll"))
    root.write_text(source, encoding="utf-8")
    shutil.copyfile(HERE / "pruv.json", out / "pruv.json")
    llvm = backend == "llvm"
    command = [compiler, root, "--manifest", out / "pruv.json", "--backend", backend,
               "--proof-cache", out.parent / "proof", "--module-cache", out.parent / "modules",
               "--emit", "ll" if llvm else "rs", "-o", ir if llvm else binding]
    if llvm:
        command += ["--rust-bindings", binding]
    result = run(command, env, check=False)
    if result.returncode:
        return None, result.stdout + result.stderr
    flags = []
    if llvm:
        clang = env.get("CLANG") or shutil.which("clang")
        generated, runtime = out / "generated.o", out.parent / "runtime.o"
        run([clang, "-O2", "-Wno-override-module", "-c", ir, "-o", generated], env)
        if not runtime.exists():
            run([clang, "-O2", "-std=c11", "-DPRUV_RUST_ALLOCATOR", "-c",
                 REPO / "pruvc/runtime.c", "-o", runtime], env)
        flags = ["--cfg", "pruv_llvm", "-C", f"link-arg={generated}", "-C", f"link-arg={runtime}"]
    return link(out, env, *flags), ""


def compare(exe, lane, label, cases, env):
    lines = run([exe, lane], env, "".join(case["input"] + "\n" for case in cases)).stdout.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"{label}: got {len(lines)} results for {len(cases)} cases")
    differences = [(case["label"], case["expected"], got)
                   for case, got in zip(cases, lines) if case["expected"] != got]
    return differences


def check_cases(exe, lane, label, cases, env):
    differences = compare(exe, lane, label, cases, env)
    print(f"{label}: {len(cases)} cases, {len(differences)} differences", flush=True)
    for name, expected, got in differences[:5]:
        print(f"  {name}: expected {expected}, got {got}")
    return bool(differences)


def rejected_by_proof(error):
    diagnostics = []
    for line in error.splitlines():
        try:
            entry = json.loads(line)
        except ValueError:
            continue
        if isinstance(entry, dict) and "stage" in entry:
            diagnostics.append(entry["stage"])
    return bool(diagnostics) and all(stage == "verify" for stage in diagnostics)


def mutants(compiler, backend, source, work, env, cases):
    killed = 0
    for name, (old, new) in MUTANTS.items():
        if source.count(old) != 1:
            raise RuntimeError(f"mutant site is not unique: {name}")
        mutated = source.replace(old, new, 1)
        exe, error = build(compiler, backend, mutated,
                           work / f"{backend}-{name}", env)
        if exe:
            outcome = "oracle" if compare(exe, "pruv", name, cases, env) else "survived"
        elif rejected_by_proof(error):
            outcome = "proof"
        else:
            raise RuntimeError(f"{name}: unexpected compiler failure\n{error}")
        killed += outcome in ("oracle", "proof")
        print(f"rs/{backend} {name}: {outcome}", flush=True)
    print(f"rs/{backend}: {killed}/{len(MUTANTS)} mutants detected")
    return killed != len(MUTANTS)


def perf(exe, label, rounds, env):
    cells = {"excluded_above-L": 1500, "apply_code-M": 1000000, "manifest_counts-L": 3000, "manifest_new-L": 3000}
    for cell, iterations in cells.items():
        samples = {"hand": [], "pruv": []}
        checks = set()
        for turn in range(rounds):
            lanes = ("hand", "pruv") if turn % 2 == 0 else ("pruv", "hand")
            for lane in lanes:
                ns, check = run([exe, lane, cell, iterations], env).stdout.split()
                samples[lane].append(float(ns))
                checks.add(check)
        if len(checks) != 1:
            raise RuntimeError(f"{label} {cell}: timing checksums differ")
        hand = statistics.median(samples["hand"])
        pruv = statistics.median(samples["pruv"])
        print(f"{label} {cell}: hand {hand:.2f} ns, Pruv {pruv:.2f} ns, ratio {pruv / hand:.3f}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--only", choices=("judge", "hand", "cases", "mutants", "perf"))
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=200)
    parser.add_argument("--rounds", type=int, default=5)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("--rounds >= 1 and --random >= 0 required")

    env = dict(os.environ)
    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    failed = False
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as directory:
        work = Path(directory)
        env["TMPDIR"] = str(work)
        cases = [] if args.only == "perf" else load_cases(args, work, env)
        if args.only == "judge":
            return 0
        if args.only in (None, "cases", "hand"):
            hand = work / "hand"
            hand.mkdir()
            exe = link(hand, env, "--cfg", "hand_only")
            failed |= check_cases(exe, "hand", "hand", cases, env)
        if args.only == "hand":
            return int(failed)

        compiler = compiler_path()
        for backend in PAIRS:
            label = f"rs/{backend}"
            if args.only != "mutants":
                exe, error = build(compiler, backend, source, work / backend, env)
                if exe is None:
                    print(f"{label}: baseline build failed\n{error}", flush=True)
                    failed = True
                    continue
                if args.only in (None, "cases"):
                    failed |= check_cases(exe, "pruv", label, cases, env)
                if args.only in (None, "perf"):
                    perf(exe, label, args.rounds, env)
            if args.only in (None, "mutants"):
                failed |= mutants(compiler, backend, source, work, env, cases)
    return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
