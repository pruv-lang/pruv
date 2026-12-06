#!/usr/bin/env python3
"""Compare hand Rust and both Pruv backends with the pinned Node judge."""

import argparse
from collections import Counter
import json
import os
from pathlib import Path
import re
import shutil
from statistics import median
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
HAND = HERE / "hand/limitwin.rs"
ROOT = HERE / "root.pruv"
MANIFEST = HERE / "pruv.json"
CELLS = {"sorted_windows M": 20000, "sorted_windows L": 100,
         "parse_version M": 10000, "top_window M": 100000}
MUTANTS = {
    "warn_boundary": ("if used_micro >= 80000000", "if used_micro > 80000000"),
    "reset_boundary": ("return reset <= now_ms", "return reset < now_ms"),
    "unstable_sort": ("scope_rank[previous] <= scope_rank[i]", "scope_rank[previous] < scope_rank[i]"),
    "last_top_tie": ("used_micro[i] > used_micro[prior]", "used_micro[i] >= used_micro[prior]"),
    "skip_cached_error": ("if bad_count(ck, cv)", "if ik != 0 && ok != 0 && bad_count(ck, cv)"),
    "stop_after_failed_run": ("at = major.end;", "at = n;"),
}


def check_structure():
    rust = HAND.read_text()
    pruv = ROOT.read_text()
    rust = re.sub(r"\bpub (\w+:)", r"\1", rust)
    rust = re.sub(r"&(?=str|\[)", "", rust)
    rust = rust.replace("usize", "i64").replace(" as i64", "")
    rust = re.sub(r"\b(\w+)\.len\(\)", r"len(\1)", rust)
    rust = rust.replace("text.as_bytes()", "str_bytes(text)").replace("i64::from(digit)", "digit")
    rust = re.sub(r'(id|kind) (==|!=) ("[^"]+")',
                  lambda m: ("!" if m[2] == "!=" else "") + f"string_eq({m[1]}, {m[3]})", rust)
    rust = re.sub(r"minutes\.(rem_euclid|div_euclid)\((\d+)\)", r"\1(minutes, \2)", rust)
    pruv = re.sub(r"^\s*(?:requires|ensures|invariant|decreases)\b[^\n]*", "", pruv, flags=re.M)
    pruv = re.sub(r"(\blet (?:mut )?\w+): (?:i64|usize|u8|Run|Vec<i64>|ref \[u8\]) =", r"\1 =", pruv)
    pruv = pruv.replace(" ! alloc", "").replace("move ", "").replace("usize", "i64")
    pruv = re.sub(r"\b(?:i64|usize)\((\w+)\)", r"\1", pruv)
    pruv = pruv.replace("vec_new::<i64>();\n    vec_reserve::<i64>(inout order, n);", "Vec::with_capacity(n);")
    pruv = pruv.replace("order = vec_push::<i64>(order, i);", "order.push(i);")
    pruv = pruv.replace("vec_get::<i64>(order, at - 1)", "order[at - 1]")
    pruv = re.sub(r"let old_\w+ = replace\(inout (order\[[^\]]+\]), (\w+)\);", r"\1 = \2;", pruv)
    tokens = r'"[^"\n]*"|\w+|[^\w\s]'
    left, right = re.findall(tokens, rust), re.findall(tokens, pruv)
    if left != right:
        first = next((i for i, pair in enumerate(zip(left, right)) if pair[0] != pair[1]),
                     min(len(left), len(right)))
        raise RuntimeError(f"structure differs at token {first}: {left[first:first + 8]} / {right[first:first + 8]}")
    print("Structure: identical normalized implementation tokens", flush=True)


def run(argv, env, payload=None, check=True):
    result = subprocess.run(list(map(str, argv)), cwd=HERE, env=env, input=payload,
                            encoding="utf-8", capture_output=True, timeout=180)
    if check and result.returncode:
        raise RuntimeError(f"{argv[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def link(work, env, hand=HAND, solution=None, flags=()):
    work.mkdir(exist_ok=True)
    harness = work / "main.rs"
    harness.write_text((HERE / "harness.rs").read_text()
                       .replace("@HAND@", str(hand)).replace("@SOL@", str(solution or hand)))
    exe = work / "runner"
    rustc = env.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    cfg = [] if solution else ["--cfg", "hand_only"]
    run([rustc, "--edition=2021", "-O", *cfg, harness, "-o", exe, *flags], env)
    return exe


def build(compiler, backend, work, env, root=ROOT, manifest=MANIFEST):
    work.mkdir(exist_ok=True)
    binding, ir = work / "solution.rs", work / "solution.ll"
    llvm = backend == "llvm"
    command = [compiler, root, "--manifest", manifest, "--backend", backend,
               "--proof-cache", work.parent / "proof", "--module-cache", work.parent / "modules",
               "--emit", "ll" if llvm else "rs", "-o", ir if llvm else binding]
    if llvm:
        command.extend(("--rust-bindings", binding))
    result = run(command, env, check=False)
    if result.returncode:
        return None, result
    flags = []
    if llvm:
        clang = env.get("CLANG", "clang")
        generated, runtime = work / "generated.o", work / "runtime.o"
        run([clang, "-O2", "-Wno-override-module", "-c", ir, "-o", generated], env)
        run([clang, "-O2", "-std=c11", "-DPRUV_RUST_ALLOCATOR", "-c",
             REPO / "pruvc/runtime.c", "-o", runtime], env)
        flags = ["-C", f"link-arg={generated}", "-C", f"link-arg={runtime}"]
    return link(work, env, solution=binding, flags=flags), None


def compare(exe, cases, env, lanes):
    payload = "".join(case["input"] + "\n" for case in cases)
    actual = run([exe], env, payload).stdout.splitlines()
    if len(actual) != len(cases):
        raise RuntimeError(f"expected {len(cases)} rows, got {len(actual)}")
    diffs = []
    for i, (case, output) in enumerate(zip(cases, actual)):
        values = output.split("\t")
        if len(values) != len(lanes):
            raise RuntimeError(f"wrong lane count on row {i}")
        for lane, value in zip(lanes, values):
            if value != case["expected"]:
                diffs.append((i, lane, case["input"][:80], case["expected"][:100], value[:100]))
    return diffs


def report(name, cases, diffs):
    print(f"{name}: {len(cases)} cases per lane, {len(diffs)} unexplained differences", flush=True)
    for diff in diffs[:8]:
        print("  DIFF", diff, flush=True)
    return bool(diffs)


def smoke(exe, cases, env, backend, rounds):
    timed = {case["smoke"]: case for case in cases if "smoke" in case}
    if set(timed) != set(CELLS):
        raise RuntimeError("missing smoke cells")
    failed = False
    for cell, iterations in CELLS.items():
        samples = {"hand": [], "pruv": []}
        checksums = set()
        for index in range(rounds):
            lanes = ("hand", "pruv") if index % 2 == 0 else ("pruv", "hand")
            for lane in lanes:
                ns, allocs, checksum = run([exe, lane, iterations], env,
                                           timed[cell]["input"] + "\n").stdout.split()
                samples[lane].append((float(ns), float(allocs)))
                checksums.add(checksum)
        if len(checksums) != 1:
            print(f"rs/{backend} {cell}: checksum mismatch {sorted(checksums)}", flush=True)
            failed = True
            continue
        times = [tuple(median(col) for col in zip(*samples[lane])) for lane in ("hand", "pruv")]
        (hand_ns, hand_alloc), (pruv_ns, pruv_alloc) = times
        print(f"rs/{backend} {cell}: {hand_ns:.1f}/{pruv_ns:.1f} ns/call hand/Pruv, "
              f"{hand_alloc:g}/{pruv_alloc:g} allocs/call, checksum {next(iter(checksums))}", flush=True)
    return failed


def mutate(source, destination, before, after):
    contents = source.read_text()
    if contents.count(before) != 1:
        raise RuntimeError(f"{source}: expected exactly one {before!r}")
    destination.write_text(contents.replace(before, after))


def mutants(work, cases, env, compiler):
    killed = Counter()
    for name, (before, after) in MUTANTS.items():
        folder = work / name
        folder.mkdir()
        hand = folder / HAND.name
        mutate(HAND, hand, before, after)
        diffs = compare(link(folder, env, hand=hand), cases, env, ("hand",))
        killed["hand"] += bool(diffs)
        print(f"hand {name}: {'judge' if diffs else 'survived'}", flush=True)
        if compiler is None:
            continue
        root, manifest = folder / ROOT.name, folder / MANIFEST.name
        mutate(ROOT, root, before, after)
        shutil.copyfile(MANIFEST, manifest)
        exe, rejection = build(compiler, "rust", folder, env, root, manifest)
        if rejection:
            diagnostics = (rejection.stdout + rejection.stderr).splitlines()
            try:
                proof = diagnostics and all(json.loads(line).get("stage") == "verify" for line in diagnostics)
            except (ValueError, AttributeError):
                proof = False
            if not proof:
                raise RuntimeError(f"{name} compiler failure\n" + "\n".join(diagnostics))
            outcome = "proof"
        else:
            diffs = compare(exe, cases, env, ("hand", "Pruv"))
            outcome = "judge" if any(diff[1] == "Pruv" for diff in diffs) else "survived"
        killed["Pruv"] += outcome != "survived"
        print(f"Pruv {name}: {outcome}", flush=True)
    lanes = ("hand", "Pruv") if compiler else ("hand",)
    for lane in lanes:
        print(f"{lane} mutants: {killed[lane]}/{len(MUTANTS)} killed", flush=True)
    return any(killed[lane] != len(MUTANTS) for lane in lanes)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=lambda path: Path(path).resolve(), default=HERE / "lair-copy")
    parser.add_argument("--only", choices=("judge", "hand", "cases", "mutants", "perf", "rust", "llvm"))
    parser.add_argument("--smoke", action="store_true")
    parser.add_argument("--rounds", type=int, default=1)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=300)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("--rounds must be positive and --random must be nonnegative")
    check_structure()
    target = HERE / "target"
    target.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=target) as temp:
        work = Path(temp)
        env = dict(os.environ, TMPDIR=temp)
        generated = run([env.get("NODE", "node"), HERE / "judge.mjs", "--lair-copy", args.lair_copy,
                         "--seed", args.seed & 0xffffffff, "--random", args.random], env)
        cases = json.loads(generated.stdout)
        print(generated.stderr.splitlines()[0], flush=True)
        print("KD rows:", dict(Counter(c["kd"] for c in cases if "kd" in c)), flush=True)
        if args.only == "judge":
            return False
        failed = False
        if args.only in (None, "cases", "hand"):
            exe = link(work / "hand", env)
            failed |= report("hand", cases, compare(exe, cases, env, ("hand",)))
        if args.only == "hand":
            return failed | mutants(work, cases, env, None)
        compiler = env.get("PRUVC_RS") or shutil.which("pruvc")
        if not compiler:
            raise RuntimeError("Set PRUVC_RS to a prebuilt compiler.")
        if args.only != "mutants":
            backends = [args.only] if args.only in ("rust", "llvm") else ["rust", "llvm"]
            for backend in backends:
                try:
                    exe, rejection = build(compiler, backend, work / backend, env)
                    if rejection:
                        raise RuntimeError(rejection.stdout + rejection.stderr)
                    if args.only != "perf":
                        failed |= report(f"rs/{backend}", cases, compare(exe, cases, env, ("hand", "Pruv")))
                    if args.smoke or args.only == "perf":
                        failed |= smoke(exe, cases, env, backend, args.rounds)
                except (OSError, RuntimeError, subprocess.TimeoutExpired) as error:
                    print(f"rs/{backend}: {error}", flush=True)
                    failed = True
        if args.only in (None, "mutants"):
            failed |= mutants(work, cases, env, compiler)
        return failed


if __name__ == "__main__":
    try:
        raise SystemExit(int(main()))
    except (OSError, RuntimeError, subprocess.TimeoutExpired) as error:
        raise SystemExit(str(error))
