#!/usr/bin/env python3
"""Compare the recovery patch with Lair, and run both compiled removal-index lanes."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto  # noqa: E402


def run(args, *, stdin=None, cwd=HERE, check=True):
    result = subprocess.run([str(a) for a in args], input=stdin, cwd=cwd, text=True,
                            encoding="utf-8", capture_output=True, timeout=120)
    if check and result.returncode:
        raise RuntimeError(f"{args[0]} failed ({result.returncode}):\n{result.stdout}{result.stderr}")
    return result


def emit(compiler, source, work, backend, *, check=True):
    shutil.copyfile(source, work / "root.pruv")
    manifest = work / "pruv.json"
    shutil.copyfile(HERE / "pruv.json", manifest)
    args = [compiler, work / "root.pruv", "--manifest", manifest, "--backend", backend]
    if backend == "llvm":
        args += ["--emit", "ll", "-o", work / "solution.ll", "--rust-bindings", work / "solution.rs"]
    else:
        args += ["--emit", "rs", "-o", work / "solution.rs"]
    return run(args, cwd=work, check=check)


def build(backend, compiler, rustc, work):
    work.mkdir()
    shutil.copyfile(HERE / "harness.rs", work / "harness.rs")
    shutil.copytree(HERE / "hand", work / "hand")
    exe = work / ("runner.exe" if os.name == "nt" else "runner")
    args = [rustc, "--edition=2021", "-O", "-o", exe, work / "harness.rs"]
    if backend == "hand":
        args += ["--cfg", "hand_only"]
    else:
        emit(compiler, HERE / "root.pruv", work, backend)
        if backend == "llvm":
            args += llvm_lto.bench_link_args(os.environ.get("CLANG", "clang"),
                work / "solution.ll", REPO / "pruvc/runtime.c", rustc=rustc)
    run(args, cwd=work)
    return exe


def compare(exe, cases, expect):
    payload = "".join(c["input"] + "\n" for c in cases)
    actual = run([exe], stdin=payload).stdout.splitlines()
    if len(actual) != len(cases):
        raise RuntimeError(f"{exe}: received {len(actual)} answers for {len(cases)} cases")
    for row, got in zip(cases, actual):
        expected = expect(row)
        if expected != got:
            raise RuntimeError(f"{row['label']}: expected {expected!r}, got {got!r}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    oracle = parser.add_mutually_exclusive_group(required=True)
    oracle.add_argument("--lair-copy", type=Path)
    oracle.add_argument("--lair-repo", type=Path)
    parser.add_argument("--random", type=int, default=20_000)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--compiler", type=Path, default=os.environ.get("PRUVC_RS",
                        str(REPO / "pruvc-rs/target/release/pruvc")))
    args = parser.parse_args()
    if args.random < 0:
        parser.error("--random must be nonnegative")
    node = os.environ.get("NODE", "node")
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or str(Path.home() / ".cargo/bin/rustc")
    mode, path = ("copy", args.lair_copy) if args.lair_copy else ("git", args.lair_repo)
    suite = json.loads(run([node, HERE / "judge.mjs", mode, path.resolve(), args.random, args.seed]).stdout)
    cases = suite["cases"]
    print(f"oracle: {suite['fixed']} fixed + {args.random} seeded; 0 exclusions", flush=True)
    for name, fixture in suite["kills"]:
        print(f"mutant {name}: killed by {fixture}")

    with TemporaryDirectory(prefix="aes_", dir="/tmp" if os.name != "nt" else None) as temp:
        work = Path(temp)
        hand = build("hand", args.compiler, rustc, work / "hand")
        compare(hand, cases, lambda c: c["expected"] + "\t" + c["helper"])
        print(f"hand: {suite['fixed']} fixed + {args.random} seeded; 0 exclusions", flush=True)
        helper = [c for c in cases if c["helper"] != "-" or c["has_removal"]]
        helper_fixed = sum(not c["label"].startswith("seed-") for c in helper)
        for backend in ("rust", "llvm"):
            exe = build(backend, args.compiler, rustc, work / backend)
            compare(exe, helper, lambda c: c["helper"])
            print(f"{backend}: complete patch excluded ({suite['fixed']} fixed + {args.random} seeded); "
                  f"removal_index compared {helper_fixed} fixed + {len(helper) - helper_fixed} seeded", flush=True)
            for gap in sorted((HERE / "gaps").glob("*.pruv")):
                result = emit(args.compiler, gap, work / backend, backend, check=False)
                expected = {"append-records": "foreign_owned_type", "patch-result": "entry_signature"}
                diagnostics = [json.loads(line) for line in (result.stdout + result.stderr).splitlines()]
                if result.returncode == 0 or not any(
                    d.get("stage") == "type" and d.get("code") == expected[gap.stem] for d in diagnostics
                ):
                    raise RuntimeError(f"{backend} {gap.stem}: unexpected repro result {diagnostics}")
                print(f"{backend} {gap.stem}: {expected[gap.stem]}", flush=True)


if __name__ == "__main__":
    main()
