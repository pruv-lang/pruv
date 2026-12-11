#!/usr/bin/env python3
"""Verify pinned board image upload and its two scalar ports."""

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
PINS = {
    "src/web/bridge.ts": "d4fa3a4c094d1a37549793b1536dadb83c214fe1d2ae00ee865ae887de7aa9d4",
    "src/shared/board-types.ts": "078badbeeed783d54a4168dd10294b9700b5db116ee355080bf9b87e8b87b264",
}



def run(command, **kwargs):
    return subprocess.run(command, check=True, timeout=180, **kwargs)


def measure(out, lanes, op):
    inputs = (out / f"smoke-{op}.txt").read_bytes()
    cases = len(inputs.splitlines())
    checksum = int((out / f"sum-{op}.txt").read_text()) * 4096 % (1 << 64)
    samples = {lane: [] for lane in lanes}
    for index in range(6):
        rotate = index % len(lanes)
        for lane in lanes[rotate:] + lanes[:rotate]:
            rss = out / "rss"
            result = run(["/usr/bin/time", "-f", "%M", "-o", rss, out / lane, op],
                         input=inputs, capture_output=True).stdout
            ns, total, allocations, heap, core_heap = map(int, result.split())
            assert total == checksum, (lane, total, checksum)
            assert allocations == core_heap == 0, (lane, allocations, core_heap)
            sample = (ns / (cases * 4096), allocations, heap, int(rss.read_text()) * 1024)
            samples[lane].append(sample)
            print(f"SMOKE {op}/{lane} round {index + 1} ns/call alloc heap RSS: {sample}", flush=True)
    medians = {lane: [statistics.median(column) for column in zip(*values)]
               for lane, values in samples.items()}
    for lane, values in medians.items():
        ratios = [value / hand if hand else "equal-zero"
                  for value, hand in zip(values, medians["hand"])]
        print(f"SMOKE {op}/{lane} medians {values}; ratios {ratios}", flush=True)


def pinned(args):
    for source, sha in PINS.items():
        blob = ((args.lair_copy / source).read_bytes() if args.lair_copy else
                run(["git", "-C", args.lair, "show", f"{PIN}:{source}"], capture_output=True).stdout)
        actual = hashlib.sha256(blob).hexdigest()
        if actual != sha:
            raise ValueError(f"{source}: expected {sha}, got {actual}")
        print(f"PIN {'copy' if args.lair_copy else 'git'} {PIN} {source} {actual}", flush=True)
        yield Path(source).name, blob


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
    blobs = list(pinned(args))
    if args.pin_only:
        return

    with tempfile.TemporaryDirectory(prefix="lmap-akr-") as directory:
        print(f"TEMP {directory}", flush=True)
        out = Path(directory)
        sources = []
        for name, blob in blobs:
            source = out / name
            source.write_bytes(blob)
            sources.append(source)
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
                    pattern = r"^(?:pub fn |fn |define )[^\n]*(?:chunk_bytes|slice_end)[^\n]*\n.*?^}"
                    for body in re.finditer(pattern, artifact.read_text(), re.MULTILINE | re.DOTALL):
                        print(body.group(), flush=True)
                if lane == "llvm":
                    print(f"LLVM link: {llvm_lto.plan(args.rustc, args.clang)}", flush=True)
                    links = llvm_lto.bench_link_args(args.clang, artifact, REPO / "pruvc/runtime.c",
                                                    rustc=args.rustc)
            driver = out / f"{lane}_driver.rs"
            driver.write_text(harness.replace("@MODULE@", str(module)))
            run([args.rustc, "--edition=2021", "-O", driver, "-o", out / lane, *links])
        run([args.node, HERE / "judge.mjs", *sources, out, *(out / lane for lane in lanes)])
        if args.smoke:
            for op in ("chunk", "end"):
                measure(out, lanes, op)


if __name__ == "__main__":
    main()
