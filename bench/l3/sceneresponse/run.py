#!/usr/bin/env python3
"""Compare the pinned Lair cut with hand Rust and both verified Pruv backends."""

import argparse
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto

COMMIT = "fc7754176"
SOURCE = "src/desktop/theme/scene-protocol.ts"
SHA256 = "2b47156f9017e26cbf46154dc4fac6a656a219cddb50251a15a6b808a18fbef9"
CUTS = (((69, 75), (78, 91)),)


def run(args, **kwargs):
    result = subprocess.run(list(map(str, args)), capture_output=True, timeout=240, **kwargs)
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
    chunks = ["\n".join(line for start, end in ranges for line in lines[start - 1:end])
              for ranges in CUTS]
    destination.write_text("\n// --- judge cut ---\n".join(chunks), encoding="utf-8")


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


def compare(backend, exe, cases):
    rows = [line.split("\t") for line in cases]
    outputs = run([exe], text=True, input="".join(row[1] + "\n" for row in rows)).stdout.splitlines()
    if len(outputs) != len(rows):
        raise SystemExit(f"{backend}: expected {len(rows)} outputs, got {len(outputs)}")
    for index, ((label, input_, parser, response), output) in enumerate(zip(rows, outputs), 1):
        if output != "\t".join((parser, parser, response)):
            raise SystemExit(f"{backend} mismatch {index}, {label}, {input_}:\n"
                             f"expected {parser} and {response}\nactual {output}")
    fixed = sum(row[0] != "seeded" for row in rows)
    print(f"{backend}: parser oracle/hand/port {fixed} fixed + {len(rows) - fixed} seeded, 0 excluded; "
          f"response oracle/hand same count, port {len(rows)} excluded (R-6w-5)", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--oracle-only", action="store_true")
    args = parser.parse_args()
    compiler = os.environ.get("PRUVC_RS", str(REPO / "pruvc-rs/target/release/pruvc"))
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or str(Path.home() / ".cargo/bin/rustc")
    with tempfile.TemporaryDirectory(prefix="afiafj_afi_", dir="/tmp") as work:
        out = Path(work)
        print(f"Scratch {out}", flush=True)
        extracted = out / "source.ts"
        extract(args.lair_copy, extracted)
        judged = run([os.environ.get("NODE", "node"), HERE / "judge.mjs", extracted], text=True)
        print(judged.stderr, end="", flush=True)
        if not args.oracle_only:
            cases = judged.stdout.splitlines()
            for backend in ("rust", "llvm"):
                compare(backend, build(backend, out / backend, compiler, rustc), cases)


if __name__ == "__main__":
    main()
