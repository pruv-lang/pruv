#!/usr/bin/env python3
"""Judge the pinned package read and optionally measure the scalar kernel."""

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
PINS = {
    "src/desktop/theme/package.ts": "48f0d39881238544c2fdebc8883a4656df9fc699df92a37c5cbfa657d6c29d01",
    "src/shared/theme-catalog.ts": "60dc9b6b3fa87ece0e2ec1b1c0d0ed7e88b15deb81a42894e2649e35a7e5afcc",
}


def run(command, **kwargs):
    return subprocess.run(command, check=True, timeout=180, **kwargs)


def pinned(args):
    for path, expected in PINS.items():
        blob = ((args.lair_copy / path).read_bytes() if args.lair_copy else
                run(["git", "-C", args.lair, "show", f"{PIN}:{path}"], capture_output=True).stdout)
        actual = hashlib.sha256(blob).hexdigest()
        if actual != expected:
            raise ValueError(f"{path}: expected {expected}, got {actual}")
        print(f"PIN {'copy' if args.lair_copy else 'git'} {PIN} {path} {actual}", flush=True)
        yield Path(path).name, blob


def measure(out, lanes, payload, expected):
    scalar_count = sum(line.startswith(b"size ") for line in payload.splitlines())
    checksum = sum(map(int, expected[:scalar_count])) * 4096 % (1 << 64)
    samples = {lane: [] for lane in lanes}
    order = list(lanes)
    for index in range(6):
        for lane in order[index % 3:] + order[:index % 3]:
            rss = out / "rss"
            runner = out / lane
            output = run(["/usr/bin/time", "-f", "%M", "-o", rss, runner, "smoke"],
                         input=payload, capture_output=True).stdout
            ns, actual, alloc, heap, core_heap = map(int, output.split())
            assert actual == checksum, (lane, actual, checksum)
            assert alloc == core_heap == 0, (lane, alloc, core_heap)
            sample = (ns, alloc, heap, int(rss.read_text()) * 1024)
            samples[lane].append(sample)
            print(f"SMOKE {lane} sample {index + 1} ns/alloc/heap/rss {sample}", flush=True)
    medians = {lane: [statistics.median(column) for column in zip(*values)]
               for lane, values in samples.items()}
    for lane, values in medians.items():
        ratios = [value / hand if hand else None for value, hand in zip(values, medians["hand"])]
        print(f"SMOKE {lane} medians {values}; ratios {ratios}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    oracle = parser.add_mutually_exclusive_group(required=True)
    oracle.add_argument("--lair", type=Path)
    oracle.add_argument("--lair-copy", type=Path)
    parser.add_argument("--pin-only", action="store_true")
    parser.add_argument("--smoke", action="store_true")
    parser.add_argument("--show-shape", action="store_true")
    parser.add_argument("--pruvc", default=REPO / "pruvc-rs/target/release/pruvc")
    parser.add_argument("--clang", default="clang")
    parser.add_argument("--rustc", default="rustc")
    parser.add_argument("--node", default=os.environ.get("NODE", "node"))
    args = parser.parse_args()
    blobs = list(pinned(args))
    if args.pin_only:
        return
    with tempfile.TemporaryDirectory(prefix="lmap-aje-") as directory:
        out = Path(directory)
        print(f"TEMP {out}", flush=True)
        sources = []
        for name, blob in blobs:
            source = out / name
            source.write_bytes(blob)
            sources.append(source)
        run([args.node, HERE / "judge.mjs", *sources, out])
        payload = (out / "input.txt").read_bytes()
        expected = (out / "expected.txt").read_bytes().splitlines()
        harness = (HERE / "harness.rs").read_text()
        hand = HERE / "hand.rs"

        def judge(lane, module, driver_source=harness, link=(), mutant=False):
            driver = out / (lane + "_driver.rs")
            driver.write_text(driver_source.replace("@MODULE@", str(module)))
            runner = out / lane
            run([args.rustc, "--edition=2021", "-O", driver, "-o", runner, *link])
            actual = run([runner], input=payload, capture_output=True).stdout.splitlines()
            assert len(actual) == len(expected), (lane, len(actual), len(expected))
            differences = [index for index, (a, b) in enumerate(zip(actual, expected)) if a != b]
            if mutant:
                assert differences, f"{lane} survived"
                print(f"MUTANT {lane} killed: {len(differences)} differences, first row {differences[0] + 1}",
                      flush=True)
            else:
                assert not differences, (lane, differences[:10])
                print(f"PASS {lane}: {len(expected)} complete results", flush=True)

        judge("hand", hand)
        for lane, before, after in [
            ("total", "length - done", "length"),
            ("cap", "1_048_576", "1_048_575"),
        ]:
            module = out / f"{lane}.rs"
            module.write_text(hand.read_text().replace(before, after))
            judge(lane, module, mutant=True)
        judge("advance", hand, harness.replace("done += actual", "done += requested"), mutant=True)

        lanes = ["hand"]
        for lane in ("rust", "llvm"):
            module = out / f"{lane}.rs"
            artifact = out / "solution.ll" if lane == "llvm" else module
            flags = ["--rust-bindings", module] if lane == "llvm" else []
            run([args.pruvc, HERE / "root.pruv", "--manifest", HERE / "pruv.json",
                 "--trust-callers", "--backend", lane, "-o", artifact, *flags])
            if args.show_shape:
                pattern = r"^(?:pub fn |fn |define )[^\n]*request_length[^\n]*\n.*?^}"
                for body in re.finditer(pattern, artifact.read_text(), re.MULTILINE | re.DOTALL):
                    print(body.group(), flush=True)
            link = []
            if lane == "llvm":
                print(f"LLVM link: {llvm_lto.plan(args.rustc, args.clang)}", flush=True)
                link = llvm_lto.bench_link_args(args.clang, artifact, REPO / "pruvc/runtime.c",
                                               rustc=args.rustc)
            judge(lane, module, link=link)
            lanes.append(lane)
        if args.smoke:
            measure(out, lanes, payload, expected)


if __name__ == "__main__":
    main()
