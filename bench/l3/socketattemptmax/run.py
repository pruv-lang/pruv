#!/usr/bin/env python3
"""Compare pinned terminal socket attempts and measure the scalar decision."""
import argparse
import hashlib
import os
from pathlib import Path
import re
import shutil
import statistics
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto

PIN = "a72d4253d93aaa32c1b320870041bf4ed9f6e91c"
SOURCE = "src/server/remote-worker.ts"
SHA = "d899191bb8dae05328fba1548d31b24ac6ebc1555e372e7a4d8a3414139503bb"
LANES = ("hand", "rust", "llvm")
METRICS = ("ns", "allocations", "heapBytes", "rssBytes")


def run(command, **options):
    return subprocess.run(command, check=True, timeout=180, **options)


def build(work, args):
    rustc = os.environ.get("RUSTC", "rustc")
    clang = os.environ.get("PRUV_CLANG", "clang")
    for lane in LANES:
        directory = work / lane
        directory.mkdir()
        binding = directory / "solution.rs"
        link = []
        if lane == "hand":
            shutil.copyfile(HERE / "hand.rs", binding)
        else:
            artifact = binding if lane == "rust" else directory / "solution.ll"
            flags = ["--rust-bindings", binding] if lane == "llvm" else []
            run([args.pruvc.resolve(), HERE / "root.pruv", "--manifest", HERE / "pruv.json",
                 "--backend", lane, "-o", artifact, *flags])
            if lane == "llvm":
                print(f"LLVM link {llvm_lto.plan(rustc, clang)}", flush=True)
                if args.show_shape:
                    for function in re.findall(r"^define [^\n]*latest[^\n]*\n.*?^}",
                                               artifact.read_text(), re.M | re.S):
                        print(function, flush=True)
                link = llvm_lto.bench_link_args(clang, artifact, REPO / "pruvc/runtime.c", rustc=rustc)
        if args.show_shape:
            functions = re.findall(r"^(?:pub )?fn latest[^\n]*\n.*?^}", binding.read_text(), re.M | re.S)
            print(f"{lane} binding:\n" + "\n".join(functions), flush=True)
        harness = directory / "harness.rs"
        shutil.copyfile(HERE / "harness.rs", harness)
        runner = directory / lane
        run([rustc, "--edition=2021", "-O", harness, "-o", runner, *link])
        yield runner


def measure(runners, prepared, checksum, work):
    samples = {runner.name: [] for runner in runners}
    for round_index in range(6):
        shift = round_index % len(runners)
        order = runners[shift:] + runners[:shift]
        if round_index % 2:
            order = order[::-1]
        for runner in order:
            rss = work / "rss"
            with prepared.open("rb") as rows:
                result = run(["/usr/bin/time", "-f", "%M", "-o", rss, runner, "smoke"],
                             stdin=rows, stdout=subprocess.PIPE, text=True)
            ns, actual, allocations, heap, extra_heap = map(int, result.stdout.split())
            assert actual == checksum and allocations == extra_heap == 0, (runner.name, result.stdout)
            sample = (ns, allocations, heap, int(rss.read_text()) * 1024)
            samples[runner.name].append(sample)
            print(f"SMOKE {runner.name} sample {round_index + 1} {dict(zip(METRICS, sample))}", flush=True)
    medians = {lane: tuple(statistics.median(column) for column in zip(*rows))
               for lane, rows in samples.items()}
    for lane, values in medians.items():
        ratios = [value / hand if hand else None for value, hand in zip(values, medians["hand"])]
        print(f"SMOKE {lane} medians {dict(zip(METRICS, values))}; ratios {dict(zip(METRICS, ratios))}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    oracle = parser.add_mutually_exclusive_group(required=True)
    oracle.add_argument("--lair", type=Path)
    oracle.add_argument("--lair-copy", type=Path)
    parser.add_argument("--pin-only", action="store_true")
    parser.add_argument("--show-shape", action="store_true")
    parser.add_argument("--smoke", action="store_true", help="measure after reviewing a successful shape run")
    parser.add_argument("--pruvc", type=Path, default=REPO / "pruvc-rs/target/release/pruvc")
    args = parser.parse_args()
    blob = ((args.lair_copy / SOURCE).read_bytes() if args.lair_copy else
            run(["git", "-C", args.lair, "show", f"{PIN}:{SOURCE}"], capture_output=True).stdout)
    actual = hashlib.sha256(blob).hexdigest()
    if actual != SHA:
        raise ValueError(f"{SOURCE}: expected {SHA}, got {actual}")
    print(f"{'copy' if args.lair_copy else 'git'} {PIN} {SOURCE} {actual}", flush=True)
    if args.pin_only:
        return

    with TemporaryDirectory(prefix="lmap-akd-") as temporary:
        work = Path(temporary)
        print(f"TEMP {work}", flush=True)
        source = work / "remote-worker.ts"
        source.write_bytes(blob)
        prepared = work / "pairs.txt"
        runners = list(build(work, args))
        judged = run([os.environ.get("NODE", "node"), HERE / "judge.mjs", source, prepared,
                      *([] if args.smoke else runners)], stdout=subprocess.PIPE, text=True)
        print(judged.stdout, end="", flush=True)
        if args.smoke:
            checksum = int(judged.stdout.split("CHECKSUM ")[-1])
            measure(runners, prepared, checksum, work)


if __name__ == "__main__":
    main()
