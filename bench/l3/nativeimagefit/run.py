#!/usr/bin/env python3
"""Compare hand Rust and proof-checked Pruv with the pinned Lair oracle."""
import argparse
import json
import os
import re
from pathlib import Path
import shutil
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto  # noqa: E402

CELLS = ("keep-below", "keep-at-cap", "resize-half-tie", "resize-one-pixel")


def run(command, env, *, payload=None, cwd=HERE):
    args = [str(arg) for arg in command]
    result = subprocess.run(args, cwd=cwd, env=env, input=payload, text=True,
                            encoding="utf-8", capture_output=True, timeout=180)
    if result.returncode:
        raise RuntimeError(f"{args[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result.stdout


def build(backend, work, env):
    out = work / backend
    out.mkdir()
    shutil.copyfile(HERE / "harness.rs", out / "harness.rs")
    rustc = env.get("RUSTC", "rustc")
    flags = []
    if backend == "hand":
        shutil.copytree(HERE / "hand", out / "hand")
        flags = ["--cfg", "hand_only"]
    else:
        compiler = env.get("PRUVC_RS", REPO / "pruvc-rs/target/release/pruvc")
        for name in ("root.pruv", "pruv.json"):
            shutil.copyfile(HERE / name, out / name)
        command = [compiler, "root.pruv", "--manifest", "pruv.json", "--backend", backend,
                   "--proof-cache", work / "proof", "--module-cache", work / "modules"]
        if backend == "llvm":
            run([*command, "--emit", "ll", "-o", "solution.ll", "--rust-bindings", "solution.rs"], env, cwd=out)
            flags = llvm_lto.bench_link_args(env.get("CLANG", "clang"), out / "solution.ll",
                                            REPO / "pruvc/runtime.c", rustc=rustc)
        else:
            run([*command, "--emit", "rs", "-o", "solution.rs"], env, cwd=out)
    exe = out / "runner"
    run([rustc, "--edition=2021", "-O", "harness.rs", "-o", exe, *flags], env, cwd=out)
    return exe


def compare(exe, cases, env):
    payload = "".join(case["input"] + "\n" for case in cases)
    lines = run([exe], env, payload=payload).splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"expected {len(cases)} results, got {len(lines)}")
    for case, actual in zip(cases, lines):
        if actual != case["expected"]:
            raise RuntimeError(f'{case["label"]} ({case["input"]}): expected {case["expected"]}, got {actual}')


def sample(exe, cell, env):
    command = [str(exe), cell, "5000000"]
    if sys.platform == "darwin":
        result = subprocess.run(["/usr/bin/time", "-l", *command], env=env, text=True,
                                capture_output=True, check=True, timeout=180)
        output = result.stdout
        max_rss = re.search(r"^\s*(\d+)\s+maximum resident set size", result.stderr, re.M)
        if not max_rss:
            raise RuntimeError("Missing macOS process high-water RSS")
    else:
        output = run(command, env)
    ns, allocs, heap, rss, checksum = output.split()
    if sys.platform == "darwin":
        rss = max_rss[1]
    if int(rss) == 0:
        raise RuntimeError("Missing process high-water RSS (VmHWM)")
    return (float(ns), int(allocs), int(heap), int(rss)), checksum


def perf(exes, rounds, env):
    for backend in ("rust", "llvm"):
        for cell in CELLS:
            samples = {"hand": [], backend: []}
            checksums = set()
            for index in range(rounds):
                order = ("hand", backend) if index % 2 == 0 else (backend, "hand")
                for lane in order:
                    metrics, checksum = sample(exes[lane], cell, env)
                    samples[lane].append(metrics)
                    checksums.add(checksum)
            if len(checksums) != 1:
                raise RuntimeError(f"{backend} {cell}: checksum mismatch")
            hand, pruv = [tuple(median(col) for col in zip(*samples[lane])) for lane in ("hand", backend)]
            pairs = ", ".join(f"{h:g}/{p:g} {unit}" for h, p, unit in zip(
                hand, pruv, ("ns/call", "allocs/call", "peak heap bytes", "max RSS bytes")))
            ratios = ", ".join(f"{p / h:.3f}" if h else ("1.000" if not p else "inf")
                               for h, p in zip(hand, pruv))
            print(f"rs/{backend} {cell}: {pairs} hand/Pruv, ratios {ratios}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", type=int, default=231)
    parser.add_argument("--random", type=int, default=20_000)
    parser.add_argument("--lane", choices=("hand", "rust", "llvm"))
    parser.add_argument("--perf", action="store_true")
    parser.add_argument("--rounds", type=int, default=9)
    args = parser.parse_args()
    if not 0 <= args.seed <= 0xffffffff or args.random < 0 or args.rounds < 5:
        parser.error("32-bit unsigned seed, --random >= 0 and --rounds >= 5 required")
    if args.perf and args.lane:
        parser.error("--perf requires all lanes")

    with TemporaryDirectory(prefix="afef_nativeimagefit_", dir="/tmp") as temp:
        work = Path(temp)
        env = dict(os.environ, TMPDIR=temp, XDG_CACHE_HOME=str(work / "cache"))
        # llvm_lto uses the parent environment as well as its subprocess environment.
        os.environ["TMPDIR"] = temp
        data = json.loads(run(["node", HERE / "judge.mjs", args.lair_copy.resolve() if args.lair_copy else "",
                               args.seed, args.random], env))
        print(f'oracle: {data["fixed"]} fixed, {args.random} seeded (seed {args.seed}), 0 exclusions', flush=True)
        for name, witness in data["mutants"]:
            print(f"mutant killed: {name} ({witness})", flush=True)
        exes = {}
        for backend in (args.lane,) if args.lane else ("hand", "rust", "llvm"):
            exe = build(backend, work, env)
            compare(exe, data["cases"], env)
            exes[backend] = exe
            print(f'{backend}: {len(data["cases"])} exact comparisons, 0 differences, 0 exclusions', flush=True)
        if args.perf:
            print(f"perf start: one-minute load {os.getloadavg()[0]:.2f}", flush=True)
            perf(exes, args.rounds, env)
            print(f"perf end: one-minute load {os.getloadavg()[0]:.2f}", flush=True)


if __name__ == "__main__":
    main()
