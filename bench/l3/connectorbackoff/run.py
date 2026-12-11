#!/usr/bin/env python3
"""Compare the full pinned oracle with the hand and verified release lanes."""
import argparse
import hashlib
import os
import re
import statistics
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto  # noqa: E402

PIN = "a72d4253d93aaa32c1b320870041bf4ed9f6e91c"
SOURCE = "src/backend/automation/connector.ts"
DIGEST = "b0ccf22f26ecc5f0ee76c845d3d590c0ce8e7d12113f3b7b7f951bbe8132f8ab"


def bench_shapes(objdump, benches):
    shapes = {}
    for leaf in ("reset", "advance"):
        symbol = f"backoff_{leaf}_leaf"
        samples = {}
        for lane, bench in benches.items():
            dump = subprocess.check_output(
                [objdump, "-d", "--no-show-raw-insn", f"--disassemble={symbol}", bench], text=True,
            )
            lines = []
            inside = False
            for line in dump.splitlines():
                if f"<{symbol}>:" in line:
                    inside = True
                elif inside:
                    if not line.strip():
                        break
                    match = re.match(r"\s*[0-9a-f]+:\s+(.+)", line)
                    if match:
                        lines.append(" ".join(match.group(1).split()))
            assert lines, f"missing symbol {symbol} in {bench}"
            samples[lane] = tuple(lines)
            print(f"SHAPE {lane} {leaf}: {' | '.join(lines)}", flush=True)
        if len(set(samples.values())) == 1:
            shapes[leaf] = True
            print(f"PARITY {leaf}", flush=True)
        else:
            shapes[leaf] = False
            print(f"SHAPE GAP {leaf}; timing gated", flush=True)
    return shapes


def smoke(objdump, benches):
    shapes = bench_shapes(objdump, benches)
    cpu = min(os.sched_getaffinity(0))
    print(f"SMOKE PC Linux: CPU {cpu}, 33554432 calls/sample, load start {os.getloadavg()}", flush=True)
    for leaf, parity in shapes.items():
        if not parity:
            continue
        samples = {lane: [] for lane in benches}
        checksums = set()
        ring = list(benches)
        for index in range(6):
            for lane in ring[index % 3:] + ring[:index % 3]:
                raw = subprocess.check_output(
                    ["taskset", "-c", str(cpu), "/usr/bin/time", "-f", "%M", "-o",
                     str(benches[lane].parent / "rss"), benches[lane], leaf],
                    text=True, timeout=90,
                )
                ns, allocations, peak, extra, checksum = map(int, raw.split())
                rss = int((benches[lane].parent / "rss").read_text())
                checksums.add(checksum)
                samples[lane].append((ns, allocations, peak, extra, rss))
                print(f"SAMPLE {leaf} {lane} {ns=} {allocations=} {peak=} {extra=} {rss=} {checksum=}", flush=True)
        assert len(checksums) == 1, f"timed output mismatch: {leaf}"
        medians = {lane: tuple(map(statistics.median, zip(*values))) for lane, values in samples.items()}
        for lane, metrics in medians.items():
            ratios = tuple(value / base if base else None for value, base in zip(metrics, medians["hand"]))
            print(f"MEDIAN {leaf} {lane} (ns, allocs, heap bytes, extra bytes, RSS KiB) {metrics}; ratios {ratios}",
                  flush=True)
    print(f"SMOKE load end {os.getloadavg()}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    oracle = parser.add_mutually_exclusive_group(required=True)
    oracle.add_argument("--lair", type=Path)
    oracle.add_argument("--lair-copy", type=Path)
    parser.add_argument("--smoke", action="store_true", help="judge trusted inputs, then time only identical native leaves on PC Linux")
    parser.add_argument("--objdump", default="objdump")
    parser.add_argument("--show-entries", action="store_true")
    parser.add_argument("--pin-only", action="store_true")
    parser.add_argument("--pruvc", default=REPO / "pruvc-rs/target/release/pruvc")
    parser.add_argument("--rustc", default="rustc")
    parser.add_argument("--clang", default="clang")
    parser.add_argument("--node", default=os.environ.get("NODE", "node"))
    args = parser.parse_args()

    if args.lair_copy:
        blob = (args.lair_copy / SOURCE).read_bytes()
    else:
        blob = subprocess.check_output(["git", "-C", args.lair, "show", f"{PIN}:{SOURCE}"])
    digest = hashlib.sha256(blob).hexdigest()
    if digest != DIGEST:
        parser.error(f"{SOURCE}: expected {DIGEST}, got {digest}")
    print(f"PIN {'copy' if args.lair_copy else 'git'} {PIN} {SOURCE} {digest}", flush=True)
    if args.pin_only:
        return 0

    with tempfile.TemporaryDirectory(prefix="ajb_", dir="/tmp") as temporary:
        out = Path(temporary)
        print(f"TEMP {out}", flush=True)
        source = out / Path(SOURCE).name
        source.write_bytes(blob)
        harness = (HERE / "harness.rs").read_text()
        runners = []
        benches = {}
        unavailable = []

        def build_runner(lane, module, link):
            driver = out / f"{lane}_driver.rs"
            driver.write_text(harness.replace("@MODULE@", str(module)))
            runner = out / lane
            subprocess.run([args.rustc, "--edition=2021", "-O", driver,
                            "-o", runner, *link], check=True, timeout=180)
            runners.append(runner)
            if args.smoke:
                bench = out / f"{lane}_bench"
                bench_driver = out / f"{lane}_bench.rs"
                bench_driver.write_text((HERE / "bench.rs").read_text().replace("@MODULE@", str(module)))
                subprocess.run([args.rustc, "--edition=2021", "-O", bench_driver,
                                "-o", bench, *link], check=True, timeout=180)
                benches[lane] = bench

        build_runner("hand", HERE / "hand.rs", [])
        for lane in ("rust", "llvm"):
            binding = out / f"{lane}.rs"
            artifact = out / "solution.ll" if lane == "llvm" else binding
            flags = ["--rust-bindings", binding] if lane == "llvm" else []
            if args.smoke:
                flags.append("--trust-callers")
            result = subprocess.run(
                [args.pruvc, HERE / "root.pruv", "--manifest", HERE / "pruv.json",
                 "--backend", lane, "-o", artifact, *flags],
                capture_output=True, text=True, timeout=180,
            )
            if result.returncode:
                unavailable.append(lane)
                print(f"{lane} rejected the requested entry:\n{result.stdout}{result.stderr}", flush=True)
                continue
            if args.show_entries:
                print(f"ENTRY {lane} {binding.name}", flush=True)
                if lane == "llvm":
                    relevant = False
                    for line in artifact.read_text().splitlines():
                        if line.startswith("define "):
                            relevant = any(name in line for name in ('delay_after_close', 'advance_delay'))
                        if relevant:
                            print(line, flush=True)
                        if line == "}":
                            relevant = False
                    for line in binding.read_text().splitlines():
                        if "pub fn " in line and any(name in line for name in ('delay_after_close', 'advance_delay')):
                            print(line, flush=True)
                else:
                    print(binding.read_text().split("#[allow(unused_mut", 1)[1], flush=True)
            link = (llvm_lto.bench_link_args(args.clang, artifact, REPO / "pruvc/runtime.c",
                                            rustc=args.rustc) if lane == "llvm" else [])
            build_runner(lane, binding, link)

        subprocess.run([args.node, HERE / "judge.mjs", source, *runners], check=True, timeout=180)
        if unavailable:
            print(f"UNAVAILABLE: {', '.join(unavailable)}", flush=True)
            return 2
        if args.smoke:
            smoke(args.objdump, benches)
    return 0


if __name__ == "__main__":
    sys.exit(main())
