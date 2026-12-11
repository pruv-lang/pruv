#!/usr/bin/env python3
"""Verify the pinned package write caller and its scalar port."""

import argparse
import hashlib
from pathlib import Path
import re
import statistics
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto  # noqa: E402

PIN = "a72d4253d93aaa32c1b320870041bf4ed9f6e91c"
SOURCE = "src/desktop/theme/package-paths.ts"
SHA = "fa0bec8bb411870428e13cdab2b55141cf636dea59278b0ed451308b069d0ab2"


def run(command, **kwargs):
    return subprocess.run(command, check=True, timeout=180, **kwargs)


def measure(out, lanes):
    inputs = (out / "smoke.txt").read_bytes()
    cases = len(inputs.splitlines())
    checksum = int((out / "sum.txt").read_text()) * 4096 % (1 << 64)
    samples = {lane: [] for lane in lanes}
    for index in range(6):
        rotate = index % len(lanes)
        for lane in lanes[rotate:] + lanes[:rotate]:
            rss = out / "rss"
            result = run(["/usr/bin/time", "-f", "%M", "-o", rss, out / lane, "smoke"],
                         input=inputs, capture_output=True).stdout
            ns, total, allocations, heap, core_heap = map(int, result.split())
            assert total == checksum, (lane, total, checksum)
            assert allocations == core_heap == 0, (lane, allocations, core_heap)
            sample = (ns / (cases * 4096), allocations, heap, int(rss.read_text()) * 1024)
            samples[lane].append(sample)
            print(f"SMOKE {lane} round {index + 1} ns/call alloc heap RSS: {sample}", flush=True)
    medians = {lane: [statistics.median(column) for column in zip(*values)]
               for lane, values in samples.items()}
    for lane, values in medians.items():
        ratios = [value / hand if hand else "equal-zero"
                  for value, hand in zip(values, medians["hand"])]
        print(f"SMOKE {lane} medians {values}; ratios {ratios}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    oracle = parser.add_mutually_exclusive_group(required=True)
    oracle.add_argument("--lair", type=Path)
    oracle.add_argument("--lair-copy", type=Path)
    parser.add_argument("--pin-only", action="store_true")
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--show-shape", action="store_true")
    modes.add_argument("--smoke", action="store_true", help="Run after inspecting --show-shape")
    parser.add_argument("--pruvc", default=REPO / "pruvc-rs/target/release/pruvc")
    parser.add_argument("--clang", default="clang")
    parser.add_argument("--rustc", default="rustc")
    parser.add_argument("--node", default="node")
    args = parser.parse_args()
    blob = ((args.lair_copy / SOURCE).read_bytes() if args.lair_copy else
            run(["git", "-C", args.lair, "show", f"{PIN}:{SOURCE}"], capture_output=True).stdout)
    actual = hashlib.sha256(blob).hexdigest()
    if actual != SHA:
        raise ValueError(f"{SOURCE}: expected {SHA}, got {actual}")
    print(f"PIN {'copy' if args.lair_copy else 'git'} {PIN} {SOURCE} {actual}", flush=True)
    if args.pin_only:
        return

    with tempfile.TemporaryDirectory(prefix="lmap-akq-") as directory:
        print(f"TEMP {directory}", flush=True)
        out = Path(directory)
        source = out / Path(SOURCE).name
        source.write_bytes(blob)
        harness = (HERE / "harness.rs").read_text()
        lanes = ["hand", "rust", "llvm"]
        for lane in lanes:
            links = []
            module = HERE / "hand.rs"
            if lane != "hand":
                module = out / f"{lane}.rs"
                artifact = out / "solution.ll" if lane == "llvm" else module
                flags = ["--rust-bindings", module] if lane == "llvm" else []
                run([args.pruvc, HERE / "root.pruv", "--manifest", HERE / "pruv.json",
                     "--trust-callers", "--backend", lane, "-o", artifact, *flags])
                if args.show_shape:
                    pattern = r"^(?:pub fn |fn |define )[^\n]*write_left[^\n]*\n.*?^}"
                    for body in re.finditer(pattern, artifact.read_text(), re.MULTILINE | re.DOTALL):
                        print(body.group(), flush=True)
                if lane == "llvm":
                    print(f"LLVM link: {llvm_lto.plan(args.rustc, args.clang)}", flush=True)
                    links = llvm_lto.bench_link_args(args.clang, artifact, REPO / "pruvc/runtime.c",
                                                    rustc=args.rustc)
            driver = out / f"{lane}_driver.rs"
            driver.write_text(harness.replace("@MODULE@", str(module)))
            run([args.rustc, "--edition=2021", "-O", driver, "-o", out / lane, *links])
        run([args.node, HERE / "judge.mjs", source, out, *(out / lane for lane in lanes)])
        if args.smoke:
            measure(out, lanes)


if __name__ == "__main__":
    main()
