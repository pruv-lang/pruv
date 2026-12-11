#!/usr/bin/env python3
"""Judge the incremental vault count against the pinned Lair pane."""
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
    "src/renderer/browser-vault.ts": "e9780abd903f542cef2e0042ec870b868838660a0320152f24bc262cbf8c995b",
}
ENTRY = "displayed"


def pin_sources(args, work):
    blobs = []
    for path, expected in SOURCES.items():
        content = ((args.lair_copy / path).read_bytes() if args.lair_copy else
                   subprocess.check_output(["git", "-C", args.lair, "show", f"{PIN}:{path}"]))
        actual = hashlib.sha256(content).hexdigest()
        if actual != expected:
            raise ValueError(f"{path}: expected SHA-256 {expected}, got {actual}")
        print(f"PIN {'copy' if args.lair_copy else 'git'} {PIN}:{path} {actual}", flush=True)
        target = work / Path(path).name
        target.write_bytes(content)
        blobs.append(target)
    return blobs


def build(args, work):
    template = (HERE / "harness.rs").read_text()
    runners = {}
    for lane in ("hand", "rust", "llvm"):
        binding = HERE / "hand.rs" if lane == "hand" else work / f"{lane}.rs"
        link = []
        if lane != "hand":
            artifact = work / "entry.ll" if lane == "llvm" else binding
            flags = ["--rust-bindings", binding] if lane == "llvm" else []
            subprocess.run([args.pruvc, HERE / "root.pruv", "--manifest", HERE / "pruv.json",
                            "--backend", lane, "--trust-callers", "-o", artifact, *flags], check=True)
            if args.show_entries:
                for source in dict.fromkeys((binding, artifact)):
                    for block in re.findall(r"^(?:(?:pub )?fn |define ).*?^}", source.read_text(), re.M | re.S):
                        if ENTRY in block.splitlines()[0]:
                            print(block, flush=True)
            if lane == "llvm":
                link = llvm_lto.bench_link_args(args.clang, artifact, REPO / "pruvc/runtime.c", rustc=args.rustc)
                print(f"LLVM link plan: {llvm_lto.plan(args.rustc, args.clang)}", flush=True)
        harness = work / f"{lane}_runner.rs"
        harness.write_text(template.replace("@MODULE@", binding.as_posix()))
        executable = work / lane
        subprocess.run([args.rustc, "--edition=2021", "-O", harness, "-o", executable, *link], check=True)
        runners[lane] = executable
    return runners


def sample(executable, prepared, calls, repeats):
    prepared.seek(0)
    with tempfile.TemporaryFile() as output:
        proc = subprocess.Popen([executable, str(repeats)], stdin=prepared, stdout=output)
        _, status, usage = os.wait4(proc.pid, 0)
        proc.returncode = os.waitstatus_to_exitcode(status)
        if proc.returncode != 0:
            raise RuntimeError(f"{executable} exited {proc.returncode}")
        output.seek(0)
        elapsed, allocations, peak, checksum = map(int, output.read().split())
    rss = usage.ru_maxrss / 1024 if sys.platform == "darwin" else usage.ru_maxrss
    return (elapsed / calls, allocations, peak, rss), checksum


def smoke(runners, rounds):
    # Each cursor is a non-initial page boundary. Include both branches and equality.
    pairs = [((2 + i % 11) * 300, ((2 + i % 11) * 300) + (-1, 0, 1, 299)[i % 4])
             for i in range(4096)]
    repeats = 4096
    calls = repeats * len(pairs)
    expected = (sum(min(a, b) for a, b in pairs) * repeats) % (2 ** 64)
    samples = {lane: [] for lane in runners}
    order = tuple(runners)
    with tempfile.TemporaryFile() as prepared:
        prepared.write("".join(f"{a} {b}\n" for a, b in pairs).encode("ascii"))
        for index in range(rounds):
            for lane in order if index % 2 == 0 else reversed(order):
                row, checksum = sample(runners[lane], prepared, calls, repeats)
                if checksum != expected:
                    raise ValueError(f"{lane}: incorrect batch checksum {checksum}, expected {expected}")
                samples[lane].append(row)
    print(f"SMOKE {rounds} alternating rounds, {calls} calls/sample")
    hand = tuple(statistics.median(column) for column in zip(*samples["hand"]))
    for lane, rows in samples.items():
        medians = tuple(statistics.median(column) for column in zip(*rows))
        ratios = tuple(current / base if base else ("equal zero" if not current else "above zero")
                       for current, base in zip(medians, hand))
        print(f"{lane}: median ns/call, allocations, extra peak heap B, max RSS KiB: {medians}; "
              f"ratios {ratios}; samples {rows}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    origin = parser.add_mutually_exclusive_group(required=True)
    origin.add_argument("--lair", type=Path)
    origin.add_argument("--lair-copy", type=Path)
    parser.add_argument("--pruvc", type=Path, default=REPO / "pruvc-rs/target/release/pruvc")
    parser.add_argument("--rustc", default=os.environ.get("RUSTC", "rustc"))
    parser.add_argument("--clang", default=os.environ.get("PRUV_CLANG", "clang"))
    parser.add_argument("--node", default=os.environ.get("NODE", "node"))
    parser.add_argument("--oracle-only", action="store_true")
    parser.add_argument("--show-entries", action="store_true")
    parser.add_argument("--smoke-only", action="store_true", help="reuse a completed full judge run")
    parser.add_argument("--shape-reviewed", action="store_true")
    parser.add_argument("--bench", type=int, metavar="ROUNDS")
    args = parser.parse_args()
    if args.bench is not None and (args.bench < 5 or not args.shape_reviewed or args.oracle_only
                                   or int(os.environ.get("LMAP_RANDOM", "20000")) < 20000):
        parser.error("smoke requires reviewed shape, full judgement and at least five rounds")
    if args.smoke_only and args.bench is None:
        parser.error("--smoke-only requires --bench")
    os.environ["PRUVC_RS"] = str(args.pruvc.resolve())
    with tempfile.TemporaryDirectory(prefix=f"{HERE.name}-") as temp:
        work = Path(temp)
        blobs = pin_sources(args, work)
        runners = {} if args.oracle_only else build(args, work)
        if not args.smoke_only:
            subprocess.run([args.node, HERE / "judge.mjs", *blobs, *runners.values()], check=True)
        if args.bench is not None:
            smoke(runners, args.bench)


if __name__ == "__main__":
    main()
