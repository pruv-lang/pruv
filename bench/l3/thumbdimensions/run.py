#!/usr/bin/env python3
"""Compare the pinned Lair cut with hand Rust and both verified Pruv backends."""

import argparse
import hashlib
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto

COMMIT = "fc7754176"
SOURCE = "src/desktop/thumbnails.ts"
SHA256 = "11ee332adf2d126ebd986de141d3f10f964d91d67d0c0c9838603f8ef26bc06b"
CUT = (78, 107)


def run(args, **kwargs):
    result = subprocess.run(list(map(str, args)), capture_output=True, timeout=360, **kwargs)
    if result.returncode:
        raise SystemExit(f"{args[0]} failed ({result.returncode}):\n{result.stderr}\n{str(result.stdout)[:1000]}")
    return result


def extract(lair_copy, destination):
    lair = Path(os.environ.get("LAIR_REPO", Path.home() / "Projects/lair"))
    blob = ((lair_copy / SOURCE).read_bytes() if lair_copy
            else run(["git", "-C", lair, "show", f"{COMMIT}:{SOURCE}"]).stdout)
    digest = hashlib.sha256(blob).hexdigest()
    if digest != SHA256:
        raise SystemExit(f"{SOURCE}: expected whole SHA-256 {SHA256}, got {digest}")
    print(f"Oracle {COMMIT}:{SOURCE} SHA-256 {digest}", flush=True)
    lines = blob.decode("utf-8").splitlines()
    start, end = CUT
    destination.write_text("\n".join(lines[start - 1:end]) + "\n", encoding="utf-8")


def build(backend, out, compiler, rustc):
    root = HERE / "root.pruv"
    out.mkdir()
    binding, ir = out / "solution.rs", out / "solution.ll"
    cmd = [compiler, root, "--manifest", root.with_name("pruv.json"),
           "--backend", backend, "--proof-cache", out / "proof", "--module-cache", out / "modules"]
    if backend == "rust":
        cmd += ["--emit", "rs", "-o", binding]
    else:
        cmd += ["--emit", "ll", "-o", ir, "--rust-bindings", binding]
    run(cmd, text=True)
    link = []
    if backend == "llvm":
        link = llvm_lto.bench_link_args(os.environ.get("CLANG", "clang"), ir,
                                       REPO / "pruvc/runtime.c", rustc=rustc, native=True)
    harness = (HERE / "harness.rs").read_text(encoding="utf-8")
    hand = HERE / "hand" / (HERE.name + ".rs")
    main = out / "main.rs"
    main.write_text(harness.replace("@SOL@", str(binding)).replace("@HAND@", str(hand)),
                    encoding="utf-8")
    exe = out / "runner"
    run([rustc, "--edition=2021", "-O", "-C", "target-cpu=native", "-C", "panic=abort",
         main, "-o", exe, *link], text=True)
    return exe


def compare(backend, exe, rows):
    payload = "".join(data + "\n" for _, data, _ in rows)
    output = run([exe], text=True, input=payload).stdout.splitlines()
    if len(output) != len(rows):
        raise SystemExit(f"{backend}: expected {len(rows)} outputs, got {len(output)}")
    for index, ((label, data, expected), line) in enumerate(zip(rows, output), 1):
        hand, port = line.split("\t")
        for lane, actual in (("hand", hand), (backend, port)):
            if actual != expected:
                raise SystemExit(f"{lane} mismatch on #{index} {label} {data}: {actual} != {expected}")
    print(f"hand and {backend}: {len(rows)} compared each, 0 differences, 0 excluded", flush=True)


def time_lane(exe, lane, count, inputs):
    options = ["-l"] if sys.platform == "darwin" else ["-f", "%M"]
    payload = "".join(f"{offset} {length} {carrier.hex()}\n" for offset, length, carrier in inputs)
    timed = run(["/usr/bin/time", *options, exe, lane, count], text=True, input=payload)
    ns, allocs, heap = map(int, timed.stdout.split())
    if sys.platform == "darwin":
        rss = int(next(line.split()[0] for line in timed.stderr.splitlines()
                       if line.endswith("maximum resident set size"))) // 1024
    else:
        rss = int(timed.stderr.strip())
    return ns / (count * len(inputs)), allocs, heap, rss


def perf(backend, exe, rounds, rows):
    labels = ("png-min-unsigned-no-ihdr", "gif-high-bits", "webp-extended-min",
              "webp-lossless-min-no-signature", "webp-lossy-min")
    headers = []
    for label, data, _ in rows:
        if label in labels:
            offset, length, carrier = data.split()
            headers.append((int(offset), int(length), bytes.fromhex(carrier)))

    long_chains = []
    for offset, count in enumerate((127, 128, 129, 130)):
        segment = bytes.fromhex("ffe00005010203")
        frame = bytes.fromhex("ffc000070801230456")
        view = bytes.fromhex("ffd8") + segment * count + frame
        long_chains.append((offset, len(view), b"\xff" * offset + view + b"\xff" * 12))

    for cell, inputs, count in [("fixed-headers", headers, 8_000_000),
                                ("jpeg-long-chain", long_chains, 160_000)]:
        samples = {"hand": [], "port": []}
        for index in range(rounds):
            order = ("hand", "port") if index % 2 == 0 else ("port", "hand")
            for lane in order:
                samples[lane].append(time_lane(exe, lane, count, inputs))
        hand, port = (tuple(map(statistics.median, zip(*samples[lane])))
                      for lane in ("hand", "port"))
        print(f"perf {backend} {cell} K={rounds} calls/round={count * len(inputs)}: "
              f"ns/call={hand[0]:.3f}/{port[0]:.3f} ratio={port[0]/hand[0]:.3f} "
              f"allocs={hand[1]}/{port[1]} heap_B={hand[2]}/{port[2]} "
              f"RSS_KiB={hand[3]}/{port[3]}", flush=True)
        print(f"samples hand/port: {samples}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--oracle-only", action="store_true")
    parser.add_argument("--perf", action="store_true")
    parser.add_argument("--rounds", type=int, default=9)
    args = parser.parse_args()
    if args.perf and (args.oracle_only or args.rounds < 5):
        parser.error("--perf needs compiled lanes and at least five rounds")
    compiler = os.environ.get("PRUVC_RS", str(REPO / "pruvc-rs/target/release/pruvc"))
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or str(Path.home() / ".cargo/bin/rustc")
    with tempfile.TemporaryDirectory(prefix="lmap_thumbdimensions_", dir="/tmp") as work:
        out = Path(work)
        extracted = out / "source.ts"
        extract(args.lair_copy, extracted)
        judged = run([os.environ.get("NODE", "node"), HERE / "judge.mjs", extracted], text=True)
        print(judged.stderr, end="", flush=True)
        rows = [line.split("\t") for line in judged.stdout.splitlines()]
        if sum(label == "seeded" for label, _, _ in rows) != 20000:
            raise SystemExit("wrong seeded case count")
        if args.oracle_only:
            return
        executables = {}
        for backend in ("rust", "llvm"):
            exe = build(backend, out / backend, compiler, rustc)
            compare(backend, exe, rows)
            executables[backend] = exe
        if args.perf:
            for backend, exe in executables.items():
                perf(backend, exe, args.rounds, rows)


if __name__ == "__main__":
    main()
