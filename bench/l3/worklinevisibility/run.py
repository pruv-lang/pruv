#!/usr/bin/env python3
"""Compare the pinned work-line visibility decisions with hand Rust and verified Pruv backends."""

import argparse
import hashlib
import os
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
SOURCES = {
    "src/renderer/work-status.ts": "66589802662d29b7df0c28e3f7a2f4d7e6d7e13ba8c319b982ea145ad0aefcee",
}
ENTRIES = ("progress_hidden", "progress_clipped")


def capture(command):
    return subprocess.check_output(command, timeout=300)


def build(args, temp, lane):
    bindings = temp / f"{lane}.rs"
    link = []
    if lane == "hand":
        bindings = HERE / "hand.rs"
    else:
        artifact = temp / "kernel.ll" if lane == "llvm" else bindings
        options = ["--rust-bindings", bindings] if lane == "llvm" else []
        subprocess.run([args.pruvc, HERE / "root.pruv", "--manifest", HERE / "pruv.json",
                        "--backend", lane, "-o", artifact, *options], check=True, timeout=300)
        if args.show_entries:
            print(f"SHAPE {lane}", flush=True)
            source = bindings.read_text()
            for name in ENTRIES:
                for line in source.splitlines():
                    if name in line:
                        print(line)
            if lane == "rust":
                for body in re.findall(r"^(?:pub )?fn [^\n]+\{.*?^}", source, re.M | re.S):
                    if any(name in body.split("\n", 1)[0] for name in ENTRIES):
                        print(body)
            else:
                for body in re.findall(r"^define [^\n]+\{.*?^}", artifact.read_text(), re.M | re.S):
                    if any(name in body.split("\n", 1)[0] for name in ENTRIES):
                        print(body)
        if lane == "llvm":
            link = llvm_lto.bench_link_args(args.clang, artifact, REPO / "pruvc/runtime.c",
                                            rustc=args.rustc)
            print("LINK LLVM", "ThinLTO" if "linker-plugin-lto" in link else "native objects", flush=True)
    runner_source = temp / f"{lane}_runner.rs"
    runner_source.write_text((HERE / "harness.rs").read_text().replace("@MODULE@", str(bindings)))
    runner = temp / f"{lane}_runner"
    capture([args.rustc, "--edition=2021", "-O", runner_source, "-o", runner, *link])
    if args.show_entries and sys.platform == "linux":
        assembly = capture(["objdump", "-Cd", runner]).decode()
        for block in assembly.split("\n\n"):
            if block.splitlines() and "::smoke" in block.splitlines()[0]:
                print(f"LINKED SHAPE {lane}\n{block}", flush=True)
    return runner


def smoke(temp, runners, rounds, entries):
    rss_file = temp / "rss"
    for entry in entries:
        samples = {runner.name: [] for runner in runners}
        checksum = None
        for i in range(rounds):
            order = runners if i % 2 == 0 else runners[::-1]
            for runner in order:
                row = capture(["/usr/bin/time", "-f", "%M", "-o", rss_file,
                               runner, "--smoke", entry])
                elapsed, allocs, peak, total = map(int, row.split())
                if checksum is None:
                    checksum = total
                assert total == checksum, (runner.name, entry, total, checksum)
                rss = int(rss_file.read_text())
                samples[runner.name].append((elapsed, allocs, peak, rss))
                print("SAMPLE", entry, i + 1, runner.name, elapsed, allocs, peak, rss,
                      flush=True)
        baseline = samples[runners[0].name]
        for runner in runners:
            lane = samples[runner.name]
            elapsed = statistics.median(row[0] for row in lane)
            ratio = statistics.median(row[0] / hand[0] for row, hand in zip(lane, baseline))
            allocs = max(row[1] for row in lane)
            peak = max(row[2] for row in lane)
            rss = statistics.median(row[3] for row in lane)
            rss_ratio = statistics.median(row[3] / hand[3] for row, hand in zip(lane, baseline))
            print(f"SMOKE {entry} {runner.name} {elapsed / 4_194_304:.6f} ns/call "
                  f"time_ratio={ratio:.6f} allocs={allocs} extra_peak_B={peak} "
                  f"RSS_KiB={rss:.1f} rss_ratio={rss_ratio:.6f}", flush=True)
            if ratio >= 1.5 or rss_ratio >= 1.5:
                # The kernel is inlined into the timed loop under LTO.
                # Dump only those functions for comparison when an investigation is needed.
                for binary in (runners[0], runner):
                    assembly = capture(["objdump", "-Cd", binary]).decode()
                    for block in assembly.split("\n\n"):
                        if block.splitlines() and "::smoke" in block.splitlines()[0]:
                            print(f"DIAGNOSTIC {binary.name} {entry}\n{block}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    origin = parser.add_mutually_exclusive_group(required=True)
    origin.add_argument("--lair", type=Path)
    origin.add_argument("--lair-copy", type=Path)
    parser.add_argument("--pin-only", action="store_true")
    parser.add_argument("--hand-only", action="store_true")
    parser.add_argument("--show-entries", action="store_true")
    parser.add_argument("--smoke-after-shape", action="store_true")
    parser.add_argument("--smoke-entry", choices=("hidden_short", "hidden_medium", "hidden_long", "progress_clipped"), action="append")
    parser.add_argument("--rounds", type=int, default=5)
    parser.add_argument("--pruvc", default=REPO / "pruvc-rs/target/release/pruvc")
    parser.add_argument("--rustc", default="rustc")
    parser.add_argument("--clang", default="clang")
    parser.add_argument("--node", default=os.environ.get("NODE", "node"))
    args = parser.parse_args()
    if args.smoke_after_shape and (args.hand_only or sys.platform != "linux" or args.rounds < 5):
        parser.error("smoke requires both generated lanes, Linux, and at least five rounds")
    sources = {}
    for path, expected in SOURCES.items():
        data = ((args.lair_copy / path).read_bytes() if args.lair_copy else
                capture(["git", "-C", args.lair, "show", f"{PIN}:{path}"]))
        actual = hashlib.sha256(data).hexdigest()
        if actual != expected:
            raise ValueError(f"{path}: expected {expected}, got {actual}")
        print(f"PIN {'copy' if args.lair_copy else 'git'} {PIN} {path} {actual}", flush=True)
        sources[path] = data
    if args.pin_only:
        return
    with tempfile.TemporaryDirectory(prefix="pruv_alp_", dir="/tmp") as scratch:
        temp = Path(scratch)
        blobs = []
        for path, data in sources.items():
            blob = temp / Path(path).name
            blob.write_bytes(data)
            blobs.append(blob)
        lanes = ("hand",) if args.hand_only else ("hand", "rust", "llvm")
        runners = [build(args, temp, lane) for lane in lanes]
        if args.smoke_after_shape:
            smoke(temp, runners, args.rounds, args.smoke_entry or ("progress_clipped",))
        else:
            subprocess.run([args.node, HERE / "judge.mjs", *blobs, *runners], check=True, timeout=300)


if __name__ == "__main__":
    main()
