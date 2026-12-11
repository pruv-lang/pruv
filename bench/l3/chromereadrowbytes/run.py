#!/usr/bin/env python3
"""Build the three scalar lanes, run the pinned host judge, and optionally measure."""
import argparse
import hashlib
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
sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / "tests"))
from llvm_lto import bench_link_args

PIN = "a72d4253d93aaa32c1b320870041bf4ed9f6e91c"
BLOBS = {
    "src/desktop/browser/chrome/tabs.ts": "7c8a5919a2cde103cfed53edc82e9456a7b3f6c0ff4f6c3b3ece2d6a1b06aa9c",
    "src/desktop/browser/net-redact.ts": "67601189e917c77149eb26e67f0a15d48d3fe1da9d7dc600aef19041b588595d",
    "src/shared/engine-text-browser-results.ts": "10d6a7431091f182a2a2f4fb866d4634844822ddb86eab3d216b83cb1ae3c4ee",
    "src/desktop/browser/read-limits.ts": "bbd5cb139dd39c918a09fa2b3e99768081b2803d11d6f7dd35fd83c0bfd4df6c",
}


def run(*command, input=None):
    result = subprocess.run([str(part) for part in command], text=True, input=input,
                            stdout=subprocess.PIPE, timeout=300)
    if result.returncode:
        print(result.stdout, end="", file=sys.stderr)
        result.check_returncode()
    return result.stdout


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
    artifact = work / "llvm/gen.ll"
    ir = artifact.read_text()
    optimized = run(os.getenv("PRUV_CLANG", "clang"), "-Wno-override-module", "-O2",
                    "-S", "-emit-llvm", artifact, "-o", "-") if trusted else ""
    hand = (HERE / "hand.rs").read_text()
    print(f"{'trusted' if trusted else 'checked'} entries:", flush=True)
    name = "charged_bytes"
    rust_bodies = re.findall(rf"(?m)^(?:pub )?fn {name}(?:__pruv_\w+)?\([^\n]*\n.*?^}}",
                             generated, re.S | re.M)
    llvm_bodies = re.findall(rf"(?m)^define [^\n]*@(?:\w+__pruv_abi_)?{name}(?:__\w+)?\([^\n]*\n.*?^}}",
                             ir, re.S | re.M)
    print(*rust_bodies, *llvm_bodies, sep="\n", flush=True)
    if not trusted:
        return executables
    original = re.search(rf"(?m)^pub fn {name}\([^\n]*\n.*?^}}", hand, re.S | re.M).group()
    leaf = next(body for body in rust_bodies if f"{name}__pruv_body(" in body.splitlines()[0])
    wrapper = next(body for body in rust_bodies if f"pub fn {name}(" in body)
    args = re.findall(r"(\w+): usize", original.splitlines()[0])
    call = f"{name}__pruv_body(" + ", ".join(args) + ")"
    # The trusted Rust wrapper forwards the arguments and the leaf matches
    # the hand function aside from explicit returns, parentheses and literal suffixes.
    normalize = lambda text: re.sub(r"\s|[();]|\breturn\b|(?<=\d)usize\b", "", text)
    if normalize(leaf.replace(f"fn {name}__pruv_body", f"pub fn {name}")) != normalize(original):
        raise RuntimeError(f"{name}: generated Rust body differs from hand Rust")
    if wrapper.split("{", 1)[1].strip().removesuffix("}").strip() != call:
        raise RuntimeError(f"{name}: generated Rust wrapper adds work")
    llvm_leaf = next(body for body in llvm_bodies if f"@{name}__pruv_body(" in body.splitlines()[0])
    wrappers = [body for body in llvm_bodies if body != llvm_leaf]
    if not wrappers or any(body.count("call ") != 1 or f"call i64 @{name}__pruv_body(" not in body
                           or re.search(r"\b(?:br|icmp|alloca|load|store)\b", body)
                           for body in wrappers):
        raise RuntimeError(f"{name}: generated LLVM wrapper adds work")
    if re.search(r"\bcall\b", llvm_leaf):
        raise RuntimeError(f"{name}: generated LLVM leaf adds a call")
    entry = re.search(rf"(?m)^define [^\n]*@chromereadrowbytes__pruv_abi_{name}\([^\n]*"
                      r"\n.*?^}", optimized, re.S | re.M)
    if not entry or re.search(r"\b(?:alloca|load|store)\b", entry.group()):
        raise RuntimeError(f"{name}: the release LLVM entry has extra memory operations")
    print(entry.group(), flush=True)
    if llvm_leaf.count("add nuw i64") != 2 or "br i1" in llvm_leaf:
        raise RuntimeError(f"{name}: generated LLVM differs from hand addition")
    return executables


def cpu_times():
    proc_stat = Path("/proc/stat")
    if not proc_stat.is_file():
        return None
    ticks = [int(field) for field in proc_stat.read_text().splitlines()[0].split()[1:9]]
    return sum(ticks), ticks[3]


def smoke(executables, rounds, seed):
    rng = random.Random(seed)
    payload = "".join(f"{rng.randrange(257, 8193)} {rng.randrange(4001)}\n" for _ in range(8192))
    # Forward and reverse orders alternate so each generated lane sees both sides of the hand run.
    orders = [("hand", "rust", "llvm"), ("llvm", "rust", "hand"),
              ("rust", "hand", "llvm"), ("llvm", "hand", "rust"),
              ("rust", "llvm", "hand"), ("hand", "llvm", "rust")]
    samples = {lane: [] for lane in executables}
    before = cpu_times()
    for i in range(rounds):
        for lane in orders[i % len(orders)]:
            fields = run(executables[lane], "bench", input=payload).split()
            fields[3] = None if fields[3] == "unavailable" else int(fields[3])
            samples[lane].append((float(fields[0]), int(fields[1]), int(fields[2]), fields[3]))
    after = cpu_times()
    if before and after:
        idle = (after[1] - before[1]) / (after[0] - before[0])
        print(f"WSL CPU idle during samples: {idle:.1%}", flush=True)
    medians = {lane: [statistics.median(column) if None not in column else None for column in zip(*rows)] for lane, rows in samples.items()}
    print(f"SMOKE {sys.platform} charged_bytes seed={seed}, columns ns/call, allocs, peak tracked heap B, VmHWM KiB")
    hand = medians["hand"]
    for lane, median in medians.items():
        ratios = [value / base if value is not None and base else None for value, base in zip(median, hand)]
        print(f"{lane}: {median}; ratio={ratios}; runs={samples[lane]}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    oracle = parser.add_mutually_exclusive_group(required=True)
    oracle.add_argument("--lair", type=Path)
    oracle.add_argument("--lair-copy", type=Path)
    parser.add_argument("--pin-only", action="store_true")
    parser.add_argument("--bench", type=int, default=0, help="time after matching the trusted shape (minimum 5)")
    parser.add_argument("--trusted-only", action="store_true", help="resume after a successful checked judge")
    args = parser.parse_args()
    if args.trusted_only and not args.bench:
        parser.error("--trusted-only requires --bench")
    if args.bench and args.bench < 5:
        parser.error("expected at least five timed runs")
    blobs = {}
    for path, expected in BLOBS.items():
        if args.lair_copy:
            blob = (args.lair_copy / path).read_bytes()
        else:
            blob = subprocess.check_output(["git", "-C", args.lair, "show", f"{PIN}:{path}"], timeout=30)
        actual = hashlib.sha256(blob).hexdigest()
        if actual != expected:
            raise ValueError(f"{path}: expected {expected}, got {actual}")
        print(f"{'copy' if args.lair_copy else 'git'} {PIN} {path} {actual}", flush=True)
        blobs[path] = blob
    if args.pin_only:
        return
    with tempfile.TemporaryDirectory(prefix="pruv-chromereadrowbytes-") as temp:
        directory = Path(temp)
        print(f"TEMP {directory}", flush=True)
        sources = []
        for path, blob in blobs.items():
            source = directory / Path(path).name
            source.write_bytes(blob)
            sources.append(source)
        if not args.trusted_only:
            checked = directory / "checked"
            checked.mkdir()
            executables = build(checked, trusted=False)
            print(run("node", HERE / "judge.mjs", *sources, *executables.values()), end="", flush=True)
        if args.bench:
            trusted = directory / "trusted"
            trusted.mkdir()
            executables = build(trusted, trusted=True)
            print(run("node", HERE / "judge.mjs", *sources, *executables.values()), end="", flush=True)
            smoke(executables, args.bench, 0x414B5601)


if __name__ == "__main__":
    main()
