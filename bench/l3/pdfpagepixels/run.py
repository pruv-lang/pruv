#!/usr/bin/env python3
"""Compare the pinned Lair cut with hand Rust and both verified Pruv backends."""

import argparse
from collections import Counter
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
SOURCE = "src/desktop/pdf-first-page.ts"
SHA256 = "8aab9b61bf7a31b03982bd128d4607b436d9bd420024caaa9cb1a73b4c580c52"
CUT = (24, 65)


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
    start, end = CUT
    destination.write_text("\n".join(lines[start - 1:end]) + "\n", encoding="utf-8")


def build(backend, out, compiler, rustc):
    out.mkdir()
    root = HERE / "root.pruv"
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



def cut_name(data):
    return "painted" if data.startswith("p ") else "trim"


def compare(backend, exe, rows):
    payload = "".join(data + "\n" for _, data, _ in rows)
    outputs = run([exe], text=True, input=payload).stdout.splitlines()
    if len(outputs) != len(rows):
        raise SystemExit(f"{backend}: expected {len(rows)} rows, got {len(outputs)}")
    counts = Counter()
    differences = Counter()
    for (label, data, expected), output in zip(rows, outputs):
        cut = cut_name(data)
        group = "seeded" if label == "seeded" else "fixed"
        hand, port = output.split("\t")
        for lane, actual in [("hand", hand), (backend, port)]:
            if actual == "unported" and lane == backend and cut == "trim":
                counts[(lane, cut, group, "excluded")] += 1
                continue
            counts[(lane, cut, group, "compared")] += 1
            if actual != expected:
                differences[(lane, cut)] += 1
                if sum(differences.values()) <= 5:
                    print(f"DIFF {lane} {label} {data[:140]}\n  {expected}\n  {actual}", flush=True)
    print(f"{backend} rows: {dict(counts)}; differences={dict(differences)}", flush=True)
    return not differences

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--oracle-only", action="store_true", help="verify the full pin and run JS witnesses")
    args = parser.parse_args()
    compiler = os.environ.get("PRUVC_RS", str(REPO / "pruvc-rs/target/release/pruvc"))
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or str(Path.home() / ".cargo/bin/rustc")
    with tempfile.TemporaryDirectory(prefix="lmap_pdfpagepixels_") as work:
        out = Path(work)
        extracted = out / "source.ts"
        extract(args.lair_copy, extracted)
        judged = run([os.environ.get("NODE", "node"), HERE / "judge.mjs", extracted], text=True)
        print(judged.stderr, end="", flush=True)
        rows = [line.split("\t") for line in judged.stdout.splitlines()]
        counts = Counter((cut_name(data), "seeded" if label == "seeded" else "fixed")
                         for label, data, _ in rows)
        print(f"Oracle rows: {dict(counts)}", flush=True)
        expected_seeded = {("painted", "seeded"): 10000, ("trim", "seeded"): 10000}
        if any(counts[key] != count for key, count in expected_seeded.items()):
            raise SystemExit("wrong seeded case count")
        if args.oracle_only:
            return
        passed = []
        for backend in ("rust", "llvm"):
            exe = build(backend, out / backend, compiler, rustc)
            passed.append(compare(backend, exe, rows))
        if not all(passed):
            raise SystemExit("correctness comparison failed")


if __name__ == "__main__":
    main()
