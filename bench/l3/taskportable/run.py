#!/usr/bin/env python3
"""Compare task portability ports with the pinned Lair TypeScript."""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import statistics
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
PAIRS = ("rust", "llvm")

COMMIT = "8bd72631"
SOURCES = ("src/backend/automation/task-transfer.ts",)
MUTANTS = {
    "drop_dedupe": ("if fresh {", "if fresh || i >= 0 {"),
    "swap_added_order": (
        "let name: str = need_name(code);\n        if (added / bit) % 2 == 1",
        "let slot: i64 = if code == 0 { 1 } else if code == 1 { 0 } else { code };\n"
        "        let slot_bit: i64 = if code == 0 { 2 } else if code == 1 { 1 } else { bit };\n"
        "        let name: str = need_name(slot);\n        if (added / slot_bit) % 2 == 1",
    ),
    "empty_schedule_id": ("let use_link: bool = source == 1 && len(schedule_id) > 0",
                          "let use_link: bool = source == 1 && len(schedule_id) >= 0"),
    "keep_project_id": ("let keep: i64 = keys - 4 * ((keys / 4) % 2)", "let keep: i64 = keys"),
    "drop_prefix": ("deliver: if has_prefix { 2 } else { 1 }",
                          "deliver: if has_prefix { 1 } else { 1 }"),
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


def structure(source):
    # Normalize syntax and ownership spellings while preserving executable statements.
    def normalize(code):
        code = re.sub(r"^\s*(?:requires|ensures|invariant|decreases)\b[^\n]*(?:\n\s*\+[^\n]*)*", "", code, flags=re.M)
        code = re.sub(r"^use std::collections::HashSet;\n", "", code, flags=re.M)
        code = re.sub(r"\b(?:pub |move |inout |as i64)", "", code)
        code = code.replace(" ! alloc", "").replace("usize", "i64")
        code = code.replace("&'static str", "str").replace("&str", "ref str")
        code = re.sub(r"&(Vec|HashSet|seen)", r"\1", code)
        code = code.replace("ref str", "str")
        code = re.sub(r"let (mut )?(\w+): (?:Vec<i64>|i64|bool|str)(?= =)", r"let \1\2", code)
        code = code.replace("HashSet::new()", "set_new::<str>()")
        code = code.replace("Vec::new()", "vec_new::<i64>()")
        code = re.sub(r"out = vec_push::<i64>\(out, ", "out.push(", code)
        code = code.replace("set_insert::<str>(seen, vec_get::<String>(carried, i))", "seen.insert(carried[i].as_str())")
        code = code.replace("set_contains::<str>(seen, name)", "seen.contains(name)")
        code = re.sub(r"(\w+)\.len\(\)", r"len(\1)", code)
        code = re.sub(r'string_eq\(name, ("[^"]+")\)', r"name == \1", code)
        return re.sub(r"\s+", "", code)

    hand = (HERE / "hand/taskportable.rs").read_text(encoding="utf-8")
    expected, actual = normalize(hand), normalize(source)
    if actual != expected:
        prefix = next((i for i, pair in enumerate(zip(expected, actual)) if pair[0] != pair[1]),
                      min(len(expected), len(actual)))
        raise RuntimeError(f"Structure difference: hand {expected[prefix:prefix + 80]!r}, "
                           f"Pruv {actual[prefix:prefix + 80]!r}")
    print("structure: 0 differences", flush=True)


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
    stage = work / "judge"
    stage.mkdir()
    cases = json.loads(run(["node", HERE / "judge.mjs", copy, stage, args.seed, args.random], env).stdout)
    print(f"judge: {len(cases)} pinned oracle cases generated", flush=True)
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
        if name == "swap_added_order":
            mutated = mutated.replace("move out, -(code + 1)", "move out, -(slot + 1)", 1)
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
    for cell in ("needs-L", "trigger-tiny", "defmask-tiny"):
        samples = {"hand": [], "pruv": []}
        checks = set()
        for round_index in range(rounds):
            lanes = ("hand", "pruv") if round_index % 2 == 0 else ("pruv", "hand")
            for lane in lanes:
                ns, allocations, check = run([exe, lane, cell, 1000 if cell == "needs-L" else 1_000_000], env).stdout.split()
                samples[lane].append((float(ns), float(allocations)))
                checks.add(check)
        if len(checks) != 1:
            raise RuntimeError(f"{label} {cell}: timing runs produced different output checksums")
        hand_ns, hand_allocs = [statistics.median(column) for column in zip(*samples["hand"])]
        pruv_ns, pruv_allocs = [statistics.median(column) for column in zip(*samples["pruv"])]
        print(f"{label} {cell}: hand {hand_ns:.1f} ns, Pruv {pruv_ns:.1f} ns, "
              f"ratio {pruv_ns / hand_ns:.3f}, allocations/call {hand_allocs:.2f}/{pruv_allocs:.2f}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--only", choices=("judge", "hand", "cases", "mutants", "perf"))
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=100, metavar="N")
    parser.add_argument("--rounds", type=int, default=4)
    parser.add_argument("--smoke", action="store_true", help="also run the performance cells")
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("--rounds >= 1, --random >= 0")

    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    structure(source)
    with tempfile.TemporaryDirectory(prefix="run-", dir=HERE) as tmp:
        work = Path(tmp)
        env = dict(os.environ, TMPDIR=tmp, TZ="UTC")
        cases = [] if args.only == "perf" else load_cases(args, work, env)
        if args.only == "judge":
            return 0
        failed = False
        if cases:
            hand_dir = work / "hand-only"
            hand_dir.mkdir()
            hand = link(hand_dir, env, "--cfg", "hand_only")
            failed = check_cases(hand, "hand", "hand", cases, env)
        if args.only == "hand":
            return int(failed)
        compiler = compiler_path()
        for backend in PAIRS:
            label = f"rs/{backend}"
            exe, error = build(compiler, backend, source, work / backend, env)
            if not exe:
                print(f"{label}: build failed\n{error}", flush=True)
                failed = True
                continue
            if cases:
                differs = check_cases(exe, "pruv", label, cases, env)
                failed |= differs
                if not differs and args.only in (None, "mutants"):
                    failed |= mutants(compiler, backend, source, work, env, cases)
            if args.only == "perf" or (args.only is None and args.smoke):
                perf(exe, label, args.rounds, env)
        return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
