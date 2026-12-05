#!/usr/bin/env python3
"""Check the web-static ports against pinned TypeScript and the decimal/ASCII spec."""
import argparse
from collections import Counter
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
HAND = HERE / "hand/webneg.rs"
MUTANTS = {
    "ignore_later_q": ("if parsed.kind != 0 {", "if parsed.kind != 0 && weight.kind == 2 {"),
    "reverse_tie": ("return x_len >= y_len;", "return x_len > y_len;"),
    "skip_wildcard": ("if gzip.kind == 0 {", "if gzip.kind == 0 && star.kind == 1 {"),
    "wrong_weak_prefix": ("s[start] == 87 &&", "s[start] == 119 &&"),
    "omit_htm": ("if !has_hash || htm || html {", "if !has_hash || html {"),
}
CELLS = {"pick-typical-M": 100_000, "pick-long-M": 1_000, "etag-M": 5_000}


def run(command, env, payload=None, check=True, cwd=HERE):
    result = subprocess.run([str(part) for part in command], cwd=cwd, env=env,
                            input=payload, text=True, encoding="utf-8", capture_output=True,
                            timeout=600)
    if check and result.returncode:
        raise RuntimeError(f"{command[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def compiler_path():
    if os.environ.get("PRUVC_RS"):
        return Path(os.environ["PRUVC_RS"]).resolve()
    for target in (REPO / "pruvc-rs/target", REPO / "target"):
        for profile in ("release", "debug"):
            candidate = target / profile / "pruvc"
            if candidate.is_file():
                return candidate
    candidate = shutil.which("pruvc") or shutil.which("pruvc-rs")
    if candidate:
        return Path(candidate)
    raise RuntimeError("Set PRUVC_RS to the Rust Pruv compiler executable")


def structure(hand, source):
    # Erase contracts and map the scalar index, byte view and equality spellings.
    def normalize(code):
        code = re.sub(r"^\s*(?:requires|ensures|invariant|decreases)\b[^\n]*", "", code, flags=re.M)
        code = re.sub(r"//[^\n]*", "", code)
        code = re.sub(r"\bmove ", "", code)
        code = re.sub(r"let (mut )?(\w+): (?:i64|usize|u8|bool|Weight)(?= =)", r"let \1\2", code)
        code = code.replace("usize", "i64").replace("ref [u8]", "[u8]")
        code = code.replace("&[u8]", "[u8]").replace("&str", "str")
        code = re.sub(r"(\w+)\.as_bytes\(\)", r"str_bytes(\1)", code)
        code = re.sub(r"(\w+)\.len\(\)", r"len(\1)", code)
        code = re.sub(r"u8\((s\[[^\]]+\])\)", r"\1", code)
        code = re.sub(r'string_eq\(ext, ("[^"]+")\)', r"ext == \1", code)
        return re.sub(r"\s+", "", code)

    expected, actual = normalize(hand), normalize(source)
    if expected != actual:
        first = next((i for i, (a, b) in enumerate(zip(expected, actual)) if a != b),
                     min(len(expected), len(actual)))
        raise RuntimeError(f"Structure difference: hand {expected[first:first + 80]!r}, "
                           f"Pruv {actual[first:first + 80]!r}")
    print("structure: 0 differences", flush=True)


def load_cases(args, env):
    cmd = ["node", HERE / "judge.mjs", "--seed", args.seed, "--random", args.random]
    if args.lair_copy:
        cmd.extend(("--lair-copy", args.lair_copy.resolve()))
    cases = json.loads(run(cmd, env).stdout)
    counts = Counter(case["kd"] for case in cases)
    print(f"judge: {len(cases)} cases, {counts['KD-1']} KD-1, {counts['KD-2']} KD-2", flush=True)
    return cases


def link(out, hand, env, *flags):
    shutil.copyfile(HERE / "harness.rs", out / "harness.rs")
    (out / "hand").mkdir()
    (out / "hand/webneg.rs").write_text(hand, encoding="utf-8")
    exe = out / "runner"
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    run([rustc, "--edition=2021", "-O", out / "harness.rs", "-o", exe, *flags], env)
    return exe


def build(compiler, backend, source, hand, out, env):
    out.mkdir()
    if backend == "hand":
        return link(out, hand, env, "--cfg", "hand_only"), ""
    root, binding, ir = (out / name for name in ("root.pruv", "solution.rs", "solution.ll"))
    root.write_text(source, encoding="utf-8")
    shutil.copyfile(HERE / "pruv.json", out / "pruv.json")
    llvm = backend == "llvm"
    cmd = [compiler, root, "--manifest", out / "pruv.json", "--backend", backend,
           "--proof-cache", out.parent / "proof", "--module-cache", out.parent / "modules",
           "--emit", "ll" if llvm else "rs", "-o", ir if llvm else binding]
    if llvm:
        cmd.extend(("--rust-bindings", binding))
    compiled = run(cmd, env, check=False, cwd=out)
    if compiled.returncode:
        return None, compiled.stdout + compiled.stderr
    flags = []
    if llvm:
        clang = env.get("CLANG") or shutil.which("clang")
        generated, runtime = out / "generated.o", out.parent / "runtime.o"
        run([clang, "-O2", "-Wno-override-module", "-c", ir, "-o", generated], env)
        if not runtime.exists():
            run([clang, "-O2", "-std=c11", "-DPRUV_RUST_ALLOCATOR", "-c",
                 REPO / "pruvc/runtime.c", "-o", runtime], env)
        flags = ["-C", f"link-arg={generated}", "-C", f"link-arg={runtime}"]
    return link(out, hand, env, *flags), ""


def compare(exe, lane, cases, env):
    lines = run([exe, lane], env, "".join(case["input"] + "\n" for case in cases)).stdout.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"{lane}: got {len(lines)} results for {len(cases)} cases")
    return [(case["label"], case["oracle"], case["expected"], got)
            for case, got in zip(cases, lines) if got != case["expected"]]


def rejected_by_proof(error):
    stages = []
    for line in error.splitlines():
        try:
            diagnostic = json.loads(line)
        except ValueError:
            continue
        if isinstance(diagnostic, dict) and "stage" in diagnostic:
            stages.append(diagnostic["stage"])
    return bool(stages) and set(stages) == {"verify"}


def mutants(compiler, backend, source, hand, work, env, cases):
    lane = "hand" if backend == "hand" else "pruv"
    label = backend if backend == "hand" else f"rs/{backend}"
    killed = 0
    for name, (old, new) in MUTANTS.items():
        code = hand if lane == "hand" else source
        if code.count(old) != 1:
            raise RuntimeError(f"Mutant site is not unique: {name}")
        mutated = code.replace(old, new, 1)
        exe, error = build(compiler, backend, mutated if lane == "pruv" else source,
                           mutated if lane == "hand" else hand, work / f"{backend}-{name}", env)
        if exe:
            outcome = "judge" if compare(exe, lane, cases, env) else "survived"
        elif rejected_by_proof(error):
            outcome = "proof"
        else:
            raise RuntimeError(f"{label} {name}: unexpected compiler failure\n{error}")
        killed += outcome != "survived"
        print(f"{label} {name}: {outcome}", flush=True)
    print(f"{label}: {killed}/{len(MUTANTS)} mutants killed", flush=True)
    return killed != len(MUTANTS)


def perf(exe, label, rounds, env):
    for cell, iterations in CELLS.items():
        samples = {"hand": [], "pruv": []}
        checksums = set()
        for index in range(rounds):
            order = ("hand", "pruv") if index % 2 == 0 else ("pruv", "hand")
            for lane in order:
                ns, allocations, checksum = run([exe, lane, cell, iterations], env).stdout.split()
                samples[lane].append((float(ns), float(allocations)))
                checksums.add(checksum)
        if len(checksums) != 1:
            raise RuntimeError(f"{label} {cell}: output checksums differ")
        hand_ns, hand_allocs = (statistics.median(col) for col in zip(*samples["hand"]))
        pruv_ns, pruv_allocs = (statistics.median(col) for col in zip(*samples["pruv"]))
        print(f"{label} {cell}: {hand_ns:.1f}/{pruv_ns:.1f} ns hand/Pruv, "
              f"ratio {pruv_ns / hand_ns:.3f}, allocs/call {hand_allocs:g}/{pruv_allocs:g}, "
              f"checksum {next(iter(checksums))}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--only", choices=("judge", "hand", "cases", "mutants", "perf"))
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=100, metavar="N")
    parser.add_argument("--rounds", type=int, default=4)
    parser.add_argument("--smoke", action="store_true", help="include timing with one round")
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("--rounds >= 1, --random >= 0")
    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    hand = HAND.read_text(encoding="utf-8")
    structure(hand, source)
    with tempfile.TemporaryDirectory(prefix="run-", dir=HERE) as work:
        env = dict(os.environ, TMPDIR=work)
        cases = [] if args.only == "perf" else load_cases(args, env)
        if args.only == "judge":
            return 0
        compiler = None if args.only == "hand" else compiler_path()
        backends = ("hand",) if args.only == "hand" else ("hand", "rust", "llvm")
        failed = False
        for backend in backends:
            if args.only == "perf" and backend == "hand":
                continue
            lane = "hand" if backend == "hand" else "pruv"
            label = backend if backend == "hand" else f"rs/{backend}"
            exe, error = build(compiler, backend, source, hand, Path(work) / backend, env)
            if not exe:
                print(f"{label}: build failed\n{error}", flush=True)
                failed = True
                continue
            if cases:
                differences = compare(exe, lane, cases, env)
                print(f"{label}: {len(cases)} cases, {len(differences)} unexplained differences", flush=True)
                for name, oracle, expected, got in differences[:5]:
                    print(f"  {name}: TS {oracle}, expected {expected}, got {got}")
                failed |= bool(differences)
                if not differences and args.only in (None, "mutants"):
                    failed |= mutants(compiler, backend, source, hand, Path(work), env, cases)
            if backend != "hand" and (args.only == "perf" or (args.only is None and args.smoke)):
                perf(exe, label, 1 if args.smoke else args.rounds, env)
        return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
