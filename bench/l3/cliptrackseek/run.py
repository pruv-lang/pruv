#!/usr/bin/env python3
"""Judge pointer seek arithmetic against the pinned JS callback."""

import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto

SEED = 0xA1B0_0340
MUTANTS = {
    "missing-origin": ("(client_x - left) / width", "client_x / width", "interior"),
    "missing-lower-clamp": ("} else {\n            0.0", "} else {\n            position", "before-track"),
    "missing-upper-clamp": ("if position < 1.0 { position } else { 1.0 }", "position", "after-track"),
    "milliseconds-as-seconds": (" * duration_ms / 1000.0", " * duration_ms", "interior"),
    "division-first": (" * duration_ms / 1000.0", " * (duration_ms / 1000.0)", "operation-order"),
}


def run(command, *, payload=None):
    result = subprocess.run(command, input=payload, capture_output=True, text=True)
    if result.returncode:
        raise RuntimeError(f"{command[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result.stdout


def build(work, rustc, hand, binding=None, link=()):
    work.mkdir()
    harness = (HERE / "harness.rs").read_text()
    (work / "main.rs").write_text(harness.replace("hand/cliptrackseek.rs", "hand.rs"))
    (work / "hand.rs").write_text(hand)
    flags = []
    if binding:
        shutil.copyfile(binding, work / "port.rs")
        flags = ["--cfg", "port"]
    executable = work / "runner"
    run([rustc, "--edition=2021", "-O", work / "main.rs", "-o", executable, *flags, *link])
    return executable


def differences(executable, lane, cases, payload):
    output = run([executable, lane], payload=payload).splitlines()
    if len(output) != len(cases):
        raise RuntimeError(f"{lane}: expected {len(cases)} results, got {len(output)}")
    return {name: (actual, expected) for (name, _, expected), actual in zip(cases, output)
            if actual != expected}


def compare(label, executable, lane, cases, payload):
    failures = differences(executable, lane, cases, payload)
    if failures:
        raise AssertionError(f"{label}: {len(failures)} mismatches, first {next(iter(failures.items()))}")
    print(f"{label}: {len(cases)} bitwise matches", flush=True)


def show_shape(executable, backend):
    """Show the linked native entries, after optimizer and link-time inlining."""
    objdump = os.environ.get("OBJDUMP", "llvm-objdump")
    for symbol in ("clip_seek_hand", "clip_seek_port"):
        assembly = run([objdump, "--disassemble-symbols=" + symbol, executable])
        if f"<{symbol}>:" not in assembly:
            raise RuntimeError(f"{backend}: {symbol} unavailable in the linked executable")
        print(f"{backend} {symbol}:\n{assembly.strip()}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group()
    source.add_argument("--lair", type=Path, default=Path.home() / "Projects/lair")
    source.add_argument("--lair-copy", type=Path)
    parser.add_argument("--generated", type=int, default=20000)
    parser.add_argument("--hand-only", action="store_true")
    parser.add_argument("--show-entries", action="store_true")
    parser.add_argument("--compiler", type=Path, default=REPO / "pruvc-rs/target/release/pruvc")
    args = parser.parse_args()
    rustc = os.environ.get("RUSTC", "rustc")
    data = run([os.environ.get("NODE", "node"), HERE / "judge.mjs",
                "copy" if args.lair_copy else "git", args.lair_copy or args.lair,
                str(SEED), str(args.generated)])
    metadata, *records = data.splitlines()
    cases = [json.loads(record) for record in records]
    payload = "".join(row[1] + "\n" for row in cases)
    print(metadata, flush=True)
    print(run([rustc, "--version"]).strip(), flush=True)

    with tempfile.TemporaryDirectory(prefix="cliptrackseek-") as temp:
        work = Path(temp)
        print(f"temporary directory: {work}", flush=True)
        hand_path = HERE / "hand/cliptrackseek.rs"
        hand = hand_path.read_text()
        compare("hand Rust", build(work / "hand", rustc, hand), "hand", cases, payload)
        for name, (before, after, witness) in MUTANTS.items():
            if hand.count(before) != 1:
                raise RuntimeError(f"{name}: missing or ambiguous mutation site")
            executable = build(work / name, rustc, hand.replace(before, after))
            failures = differences(executable, "hand", cases, payload)
            if witness not in failures:
                raise AssertionError(f"{name}: {witness} survived")
            print(f"{name}: killed by {witness} (actual, expected) {failures[witness]}", flush=True)

        if args.hand_only:
            return
        errors = []
        for backend in ("rust", "llvm"):
            directory = work / backend
            directory.mkdir()
            binding = directory / "binding.rs"
            artifact = directory / "port.ll" if backend == "llvm" else binding
            command = [args.compiler.resolve(), HERE / "root.pruv", "--manifest", HERE / "pruv.json",
                       "--backend", backend, "--trust-callers", "-o", artifact]
            if backend == "llvm":
                command.extend(["--rust-bindings", binding])
            try:
                run(command)
            except RuntimeError as error:
                print(f"{backend}: {len(cases)} comparisons blocked\n{error}", flush=True)
                errors.append(backend)
                continue
            link = []
            if backend == "llvm":
                clang = os.environ.get("CLANG", "clang")
                link = llvm_lto.bench_link_args(clang, str(artifact), str(REPO / "pruvc/runtime.c"),
                                                rustc=rustc)
                print("LLVM link: " + ("ThinLTO" if "linker-plugin-lto" in link else "objects"), flush=True)
            executable = build(directory / "host", rustc, hand, binding, link)
            compare(f"verified release {backend}", executable, "port", cases, payload)
            if args.show_entries:
                show_shape(executable, backend)
        if errors:
            raise RuntimeError(f"exact entry unavailable in {', '.join(errors)}")


if __name__ == "__main__":
    main()
