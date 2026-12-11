#!/usr/bin/env python3
"""Judge the pinned refusal payload or smoke-test the two prepared scalar calls."""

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
    "src/renderer/theme-commands.ts": "528ff91375f4b06de0bff02dcc5f62bdaf9b786360473de0bbb3acbf1a44f1aa",
    "src/renderer/screen-ai-result.ts": "de169156fba46c8a898936d677a67049702621c0486e73efcec288bbac43849a",
    "src/shared/app-action-wire.ts": "248f36be7034c7cbc5dbc44c050774494f0bd1ec4ef9fac86edc73cbc334a58b",
    "src/logic/theme-values.ts": "245e865ccd3816df611c68cae736fea9d8f6992c8a0bf187cc18e981dcd5c5a3",
    "src/shared/theme-catalog.ts": "60dc9b6b3fa87ece0e2ec1b1c0d0ed7e88b15deb81a42894e2649e35a7e5afcc",
    "src/renderer/theme-contrast.ts": "683df25cc01a1befced000045c1831ef267086175e8054cb38e4ffc6e5f02eb0",
    "src/shared/conversation-color.ts": "ae542a8aa8a2c6d506db5acc18bb1bfe92426cbb40b7d67b57002af3bd5048d4",
}


def run(command, **kwargs):
    return subprocess.run(command, check=True, timeout=180, **kwargs)


def pin(args, root):
    for path, expected in PINS.items():
        blob = ((args.lair_copy / path).read_bytes() if args.lair_copy else
                run(["git", "-C", args.lair, "show", f"{PIN}:{path}"], capture_output=True).stdout)
        actual = hashlib.sha256(blob).hexdigest()
        if actual != expected:
            raise ValueError(f"{path}: expected {expected}, got {actual}")
        print(f"PIN {'copy' if args.lair_copy else 'git'} {PIN} {path} {actual}", flush=True)
        target = root / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(blob)


def measure(out, lanes):
    payload = (out / "input.txt").read_bytes()
    expected = int((out / "checksum.txt").read_text())
    samples = {lane: [] for lane in lanes}
    time = ["/usr/bin/time", "-l"] if sys.platform == "darwin" else ["/usr/bin/time", "-f", "%M"]
    for rotation in range(6):
        split = rotation % len(lanes)
        for lane in lanes[split:] + lanes[:split]:
            process = run([*time, out / lane, "smoke"], input=payload, capture_output=True)
            ns, checksum, alloc, heap, extra_heap = map(int, process.stdout.split())
            assert checksum == expected, (lane, checksum, expected)
            assert alloc == extra_heap == 0, (lane, alloc, extra_heap)
            if sys.platform == "darwin":
                rss = int(re.search(rb"(\d+)\s+maximum resident set size", process.stderr)[1])
            else:
                rss = int(process.stderr) * 1024
            sample = (ns, alloc, heap, rss)
            samples[lane].append(sample)
            print(f"SMOKE {lane} sample {rotation + 1} ns/alloc/heap/rss {sample}", flush=True)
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
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--pin-only", action="store_true")
    mode.add_argument("--smoke", action="store_true", help="Run after confirming equal emitted shape")
    parser.add_argument("--show-shape", action="store_true")
    parser.add_argument("--pruvc", default=REPO / "pruvc-rs/target/release/pruvc")
    parser.add_argument("--clang", default="clang")
    parser.add_argument("--rustc", default="rustc")
    parser.add_argument("--node", default=os.environ.get("NODE", "node"))
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="lmap-ajs-") as directory:
        out = Path(directory)
        oracle_root = out / "oracle"
        pin(args, oracle_root)
        if args.pin_only:
            return

        harness = (HERE / "harness.rs").read_text()
        lanes = ["hand", "rust", "llvm"]
        for lane in lanes:
            module = HERE / "hand.rs" if lane == "hand" else out / f"{lane}.rs"
            link = []
            if lane != "hand":
                artifact = out / "solution.ll" if lane == "llvm" else module
                bindings = ["--rust-bindings", module] if lane == "llvm" else []
                run([args.pruvc, HERE / "root.pruv", "--manifest", HERE / "pruv.json",
                     "--backend", lane, "-o", artifact, *bindings])
                if args.show_shape:
                    for path in dict.fromkeys([artifact, module]):
                        pattern = r"^(?:pub fn |fn |define )[^\n]*(?:initial_take|retry_take)[^\n]*\n.*?^}"
                        for body in re.findall(pattern, path.read_text(), re.MULTILINE | re.DOTALL):
                            print(f"SHAPE {path.name}\n{body}", flush=True)
                if lane == "llvm":
                    print(f"LLVM link: {llvm_lto.plan(args.rustc, args.clang)}", flush=True)
                    link = llvm_lto.bench_link_args(args.clang, artifact, REPO / "pruvc/runtime.c",
                                                   rustc=args.rustc)
            driver = out / f"{lane}_driver.rs"
            driver.write_text(harness.replace("@MODULE@", str(module)))
            run([args.rustc, "--edition=2021", "-O", driver, "-o", out / lane, *link])
        run([args.node, HERE / "judge.mjs", oracle_root, out,
             *(["--prepare"] if args.smoke else [out / lane for lane in lanes])])
        if args.smoke:
            measure(out, lanes)


if __name__ == "__main__":
    main()
