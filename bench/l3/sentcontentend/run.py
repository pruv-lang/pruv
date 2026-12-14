#!/usr/bin/env python3
"""Judge the pinned contentEnd arithmetic across all three Rust and LLVM lanes."""

import argparse
import hashlib
import os
from pathlib import Path
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto

COMMIT = "351386e5da2f1772219758259002f02ea099e1b4"
SOURCE = "src/renderer/sent-pin.ts"
SHA256 = "4cc6a2608619ebd3374f4461ef9ebbc39f1a81ae624c8969788a221d14cd265d"


def pin(lair_copy):
    if lair_copy:
        blob = (lair_copy / SOURCE).read_bytes()
    else:
        lair = os.environ.get("LAIR_REPO", Path.home() / "Projects/lair")
        blob = subprocess.check_output(["git", "-C", lair, "show", f"{COMMIT}:{SOURCE}"])
    digest = hashlib.sha256(blob).hexdigest()
    if digest != SHA256:
        raise SystemExit(f"{SOURCE}: expected full SHA-256 {SHA256}, got {digest}")
    print(f"Pin {'copy' if lair_copy else 'git'} {COMMIT}:{SOURCE} SHA-256={digest}", flush=True)
    return blob


def build(lane, folder, compiler, rustc, emit_dir):
    folder.mkdir()
    binding = folder / "binding.rs"
    ir = folder / "core.ll"
    rust_flags = [rustc, "--edition=2021", "-O", "-C", "target-cpu=native",
                  "-C", "panic=abort"]
    link = []
    if lane != "hand":
        args = [compiler, HERE / "root.pruv", "--manifest", HERE / "pruv.json",
                "--backend", lane, "--proof-cache", folder / "proof",
                "--module-cache", folder / "modules"]
        if lane == "rust":
            args += ["--emit", "rs", "-o", binding]
        else:
            args += ["--emit", "ll", "-o", ir, "--rust-bindings", binding]
        subprocess.run(args, check=True)
        rust_flags += ["--cfg", "generated"]
        if lane == "llvm":
            link = llvm_lto.bench_link_args(os.environ.get("CLANG", "clang"), ir,
                                           REPO / "pruvc/runtime.c", rustc=rustc, native=True)
        if emit_dir:
            # Record the exact core and boundary that the performance comparison would use.
            (emit_dir / f"{lane}.rs").write_bytes(binding.read_bytes())
            if lane == "llvm":
                (emit_dir / "llvm.ll").write_bytes(ir.read_bytes())
    exe = folder / "runner"
    subprocess.run([*rust_flags, HERE / "harness.rs", "-o", exe, *link],
                   env=dict(os.environ, PRUV_BINDING=str(binding)), check=True)
    return exe


def compare(lane, exe, cases):
    payload = "".join(data + "\n" for _, data, _ in cases)
    output = subprocess.check_output([exe], input=payload, text=True).splitlines()
    if len(output) != len(cases):
        raise SystemExit(f"{lane}: expected {len(cases)} results, got {len(output)}")
    for index, ((label, data, expected), actual) in enumerate(zip(cases, output)):
        if actual != expected:
            raise SystemExit(f"{lane} mismatch {index} {label}: {data}, expected {expected}, got {actual}")
    print(f"JS/{lane}: {len(cases)} full binary64 results agree", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--pin-only", action="store_true")
    parser.add_argument("--emit-dir", type=Path)
    args = parser.parse_args()
    blob = pin(args.lair_copy)
    if args.pin_only:
        return
    compiler = os.environ.get("PRUVC_RS", str(REPO / "pruvc-rs/target/release/pruvc"))
    rustc = os.environ.get("RUSTC", "rustc")
    if args.emit_dir:
        args.emit_dir.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="sentcontentend-") as directory:
        out = Path(directory)
        extracted = out / "contentEnd.ts"
        extracted.write_bytes(b"\n".join(blob.splitlines()[27:34]) + b"\n")
        judged = subprocess.check_output([os.environ.get("NODE", "node"), HERE / "judge.mjs", extracted], text=True)
        cases = [line.split("\t") for line in judged.splitlines()]
        for lane in ("hand", "rust", "llvm"):
            exe = build(lane, out / lane, compiler, rustc, args.emit_dir)
            compare(lane, exe, cases)


if __name__ == "__main__":
    main()
