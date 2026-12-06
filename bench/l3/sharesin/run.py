#!/usr/bin/env python3
"""Compare the hand Rust and both Pruv backends with pinned Lair input readers."""

import argparse
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

# The shared build helper lives outside this bundle.
sys.dont_write_bytecode = True

HERE = Path(__file__).resolve().parent
LAIR = Path("/Users/spica4345/Projects/lair")
COMMIT = "b7af0679"
SOURCES = (
    "src/backend/inputs/shares.ts",
    "src/backend/inputs/pane-sets.ts",
    "src/backend/inputs/transfer.ts",
    "src/backend/inputs/common.ts",
    "src/backend/requests/common.ts",
    "src/backend/input-limits.ts",
    "src/shared/input-limits.ts",
    "src/shared/share-format.ts",
    "src/shared/pane-sets-policy.ts",
    "src/backend/transfer/schema.ts",
)
MUTANTS = {
    "share-turn-cap": ("return 100;", "return 101;"),
    "share-file-cap": ("file_count > files_max()", "file_count >= files_max()"),
    "share-expiry": ("days != 1 && days != 7 && days != 30", "days != 1 && days != 7 && days != 31"),
    "pane-import-cap": ("if count > pane_max()", "if count >= pane_max()"),
    "choice-append": ("picks[i] > 5", "picks[i] > 4"),
    "path-max": ("return 8192;", "return 8191;"),
}


def run(command):
    proc = subprocess.run([str(arg) for arg in command], capture_output=True, text=True, timeout=600)
    if proc.returncode:
        raise RuntimeError(f"{command[0]}: exit {proc.returncode}\n{proc.stdout}\n{proc.stderr}")
    return proc.stdout


def copy_lair(directory):
    for source in SOURCES:
        target = directory / source
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(run(["git", "-C", LAIR, "show", f"{COMMIT}:{source}"]), encoding="utf-8")


def fixture(work, args):
    lair = args.lair_copy
    if lair is None:
        lair = work / "lair"
        copy_lair(lair)
    config = work / "suite.json"
    config.write_text(json.dumps({"seed": args.seed, "random": args.random}), encoding="utf-8")
    wire = work / "wire.txt"
    judge = [os.environ.get("NODE", "node"), HERE / "judge.mjs", lair, config]
    count = int(run([*judge, "--wire", wire]))
    return judge, wire, count


def compare(exe, suite, work, label, lanes, compare_codes=False):
    judge, wire, count = suite
    outputs = []
    for lane in lanes:
        output = work / f"{lane}.jsonl"
        output.write_text(run([exe, lane, wire]), encoding="ascii")
        outputs.append(output)
    reports = json.loads(run([*judge, *outputs]))
    for lane, report in zip(lanes, reports):
        print(f"{label}/{lane}: {count} cases, {report['differences']} unexplained", flush=True)
        for example in report["examples"]:
            print(json.dumps(example, ensure_ascii=True))
    differences = [report["differences"] for report in reports]
    if compare_codes:
        hand, pruv = (output.read_text().splitlines() for output in outputs)
        mismatches = sum(h != p for h, p in zip(hand, pruv))
        print(f"{label}: {mismatches} hand/Pruv code or flag mismatches", flush=True)
        differences.append(mismatches)
    return differences


def mutate(common, compiler, compiler_run, work, suite, harness):
    root = (HERE / "root.pruv").read_text()
    killed = 0
    for name, (before, after) in MUTANTS.items():
        if root.count(before) != 1:
            raise RuntimeError(f"non-unique mutant anchor: {name}")
        directory = work / name
        directory.mkdir()
        source = directory / "root.pruv"
        source.write_text(root.replace(before, after, 1))
        manifest = directory / "pruv.json"
        shutil.copyfile(HERE / "pruv.json", manifest)
        try:
            exe = common.build(compiler, compiler_run, "rs", "rust", source, directory,
                               harness, "sharesin", ["--manifest", str(manifest)])
        except RuntimeError as error:
            if "'stage': 'verify'" not in str(error) or "timeout" in str(error).lower():
                raise
            print(f"mutant {name}: killed by verifier", flush=True)
            killed += 1
        else:
            hand, pruv = compare(exe, suite, directory, name, ("hand", "pruv"))
            killed += int(hand == 0 and pruv > 0)
    print(f"mutants: {killed}/{len(MUTANTS)} killed", flush=True)
    return killed >= 5


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--prepare-lair-copy", type=Path, metavar="DIR")
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("--hand-only", action="store_true")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=250)
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.prepare_lair_copy:
        copy_lair(args.prepare_lair_copy)
        return 0
    if args.random < 0 or args.rounds < 1:
        parser.error("--random must be nonnegative and --rounds positive")
    if args.hand_only and args.only != "cases":
        parser.error("--hand-only requires --only cases")

    harness = (HERE / "harness.rs").read_text().replace(
        '"hand/sharesin.rs"', json.dumps(str(HERE / "hand/sharesin.rs"), ensure_ascii=False))
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as temp:
        work = Path(temp)
        os.environ["TMPDIR"] = str(work)
        suite = fixture(work, args) if args.only != "perf" else None
        if args.hand_only:
            source, exe = work / "main.rs", work / "runner"
            source.write_text(harness)
            rustc = os.environ.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
            run([rustc, "--edition", "2021", "-O", "--cfg", "hand_only", source, "-o", exe])
            return int(any(compare(exe, suite, work, "hand-only", ("hand",))))

        spec = importlib.util.spec_from_file_location("l3_common", HERE.parent / "supervisor/common.py")
        common = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(common)
        compiler, compiler_run = common.configure(work)
        compiler.RUSTC = os.environ.get("RUSTC", compiler.RUSTC)
        flags = ["--manifest", str(HERE / "pruv.json")]
        failed = False
        rust_clean = False
        for backend in ("rust",) if args.only == "mutants" else ("rust", "llvm"):
            directory = work / backend
            label = f"rs/{backend}"
            try:
                exe = common.build(compiler, compiler_run, "rs", backend, HERE / "root.pruv",
                                   directory, harness, "sharesin", flags)
                if suite:
                    clean = not any(compare(exe, suite, directory, label, ("hand", "pruv"), compare_codes=True))
                    failed |= not clean
                    rust_clean = clean if backend == "rust" else rust_clean
                if args.only in (None, "perf"):
                    print(label, flush=True)
                    print(run([exe, "perf", args.rounds]), end="", flush=True)
            except RuntimeError as error:
                print(f"{label}: {error}", file=sys.stderr, flush=True)
                failed = True
        if args.only in (None, "mutants"):
            if rust_clean:
                failed |= not mutate(common, compiler, compiler_run, work, suite, harness)
            else:
                print("mutants: blocked by rs/rust baseline", file=sys.stderr)
                failed = True
        return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
