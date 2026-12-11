#!/usr/bin/env python3
"""Build the three scalar lanes, run the pinned host judge, and optionally measure."""
import argparse
import os
from pathlib import Path
import random
import re
import statistics
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
from llvm_lto import bench_link_args


def run(*command, input=None):
    return subprocess.check_output([str(part) for part in command], text=True, input=input, timeout=300)


def build(work, trusted):
    compiler = os.getenv("PRUVC_RS", str(REPO / "pruvc-rs/target/release/pruvc"))
    rustc = os.getenv("RUSTC", "rustc")
    harness = (HERE / "harness.rs").read_text()
    executables = {}
    for lane in ("hand", "rust", "llvm"):
        lane_dir = work / lane
        lane_dir.mkdir()
        link = []
        impl = HERE / "hand.rs"
        if lane != "hand":
            impl = lane_dir / "solution.rs"
            artifact = lane_dir / "gen.ll" if lane == "llvm" else impl
            extra = ["--rust-bindings", impl] if lane == "llvm" else []
            if trusted:
                extra.append("--trust-callers")
            run(compiler, HERE / "root.pruv", "--manifest", HERE / "pruv.json",
                "--proof-cache", work / "proof", "--module-cache", work / "modules",
                "--backend", lane, "-o", artifact, *extra)
            if lane == "llvm":
                link = bench_link_args(os.getenv("PRUV_CLANG", "clang"), artifact,
                                       REPO / "pruvc/runtime.c", rustc=rustc)
                print("LLVM link:", "ThinLTO" if "-C" in link and "linker-plugin-lto" in link else "objects")
        source = lane_dir / "main.rs"
        source.write_text(harness.replace("@IMPL@", str(impl)))
        exe = lane_dir / "runner"
        run(rustc, "--edition=2021", "-O", source, "-o", exe, *link)
        executables[lane] = exe
    generated = (work / "rust/solution.rs").read_text()
    rust = re.findall(r"(?m)^(?:pub )?fn inclusive_bytes[^\n]*\n(?:.*\n)*?^}", generated)
    ir = (work / "llvm/gen.ll").read_text()
    llvm = re.findall(r"(?m)^define [^\n]*inclusive_bytes[^\n]*\n(?:.*\n)*?^}", ir)
    print("\n".join(rust + llvm), flush=True)
    if trusted:
        if not rust or not llvm or any("panic" in fn or "if " in fn for fn in rust):
            raise RuntimeError("generated Rust does not match the branchless scalar shape")
        if not re.search(r"end\s*-\s*start[^;]*\+[^;]*1", "\n".join(rust)):
            raise RuntimeError("generated Rust does not have the hand subtraction and addition")
        instructions = "\n".join(llvm)
        if instructions.count("sub nuw i64") != 1 or instructions.count("add nuw i64") != 1 or any(
                "br i1" in fn or "pruv_panic" in fn for fn in llvm):
            raise RuntimeError("generated LLVM does not match the branchless scalar shape")
    return executables


def smoke(executables, rounds, seed):
    rng = random.Random(seed)
    payload = "".join(f"{start} {start + rng.randrange(5 * 1024 * 1024)}\n" for start in (rng.randrange(5 * 1024 * 1024) for _ in range(8192)))
    # Forward and reverse orders alternate so each generated lane sees both sides of the hand run.
    orders = [("hand", "rust", "llvm"), ("llvm", "rust", "hand"),
              ("rust", "hand", "llvm"), ("llvm", "hand", "rust"),
              ("rust", "llvm", "hand"), ("hand", "llvm", "rust")]
    samples = {lane: [] for lane in executables}
    for i in range(rounds):
        for lane in orders[i % len(orders)]:
            fields = run(executables[lane], "bench", input=payload).split()
            samples[lane].append((float(fields[0]), *map(int, fields[1:])))
    medians = {lane: list(map(statistics.median, zip(*rows))) for lane, rows in samples.items()}
    print(f"SMOKE {sys.platform} seed={seed}, columns ns/call, allocs, extra peak heap B, VmHWM KiB")
    hand = medians["hand"]
    for lane, median in medians.items():
        ratios = [round(value / base, 5) if base else None for value, base in zip(median, hand)]
        print(f"{lane}: {median}; ratio={ratios}; runs={samples[lane]}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--lair-repo", type=Path, default=Path.home() / "Projects/lair")
    parser.add_argument("--seed", type=int, default=1668864089)
    parser.add_argument("--random", type=int, default=20000)
    parser.add_argument("--oracle-only", action="store_true", help="run the pinned JS judge without native builds")
    parser.add_argument("--bench", type=int, default=0, help="time only after reviewing generated shape (min 5)")
    args = parser.parse_args()
    if args.random < 0 or (args.bench and args.bench < 5):
        parser.error("expected a nonnegative case count and at least five timed rounds")
    mode = "copy" if args.lair_copy else "git"
    location = args.lair_copy or args.lair_repo
    if args.oracle_only:
        print(run("node", HERE / "judge.mjs", mode, location, args.seed, args.random), end="")
        return
    with tempfile.TemporaryDirectory(prefix="pruv-boardrangebytes-") as temp:
        executables = build(Path(temp), trusted=bool(args.bench))
        print(run("node", HERE / "judge.mjs", mode, location, args.seed, args.random,
                  *executables.values()), end="", flush=True)
        if args.bench:
            smoke(executables, args.bench, args.seed)


if __name__ == "__main__":
    main()
