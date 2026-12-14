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
SOURCE = "src/renderer/context-menu-quote.ts"
SHA256 = "1f1df6b60e97d3af4c709c5f21a04791616ed70f0005fb240d2e1fbcc931975e"
CUT = (15, 17)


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


def compare(backend, exe, expected_whitespace, rows):
    payload = "".join(data + "\n" for _, data, _ in rows)
    lines = run([exe], text=True, input=payload).stdout.splitlines()
    if len(lines) != len(rows) + 1:
        raise SystemExit(f"{backend}: expected {len(rows) + 1} outputs, got {len(lines)}")
    hand, port = lines[0].split("\t")
    for lane, actual in (("hand", hand), (backend, port)):
        if actual != expected_whitespace:
            raise SystemExit(f"{lane}: unexpected whitespace set {actual}")
    for index, ((label, data, expected), output) in enumerate(zip(rows, lines[1:]), 1):
        if output != expected:
            raise SystemExit(f"hand mismatch on #{index} {label} {data}: {output} != {expected}")
    print(f"hand quoted: {len(rows)} compared, 0 differences; {backend} quoted: {len(rows)} excluded", flush=True)
    print(f"hand and {backend} whitespace predicate: 1112064 Unicode scalar values compared each, 0 differences", flush=True)


def reproduce(backend, compiler, out):
    repro = HERE / "replace_gap.pruv"
    result = subprocess.run([compiler, repro, "--backend", backend, "--emit",
                             "rs" if backend == "rust" else "ll", "-o", out / f"gap-{backend}"],
                            text=True, capture_output=True, timeout=60)
    if not result.returncode:
        raise SystemExit(f"{backend}: replace gap resolved, reassess the port")
    diagnostic = result.stdout + result.stderr
    if "unknown_method" not in diagnostic or "str' has no method 'replace'" not in diagnostic:
        raise SystemExit(f"{backend}: unexpected replacement diagnostic\n{diagnostic}")
    print(f"{backend} replace repro: {diagnostic.strip()}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--oracle-only", action="store_true")
    args = parser.parse_args()
    compiler = os.environ.get("PRUVC_RS", str(REPO / "pruvc-rs/target/release/pruvc"))
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or str(Path.home() / ".cargo/bin/rustc")
    with tempfile.TemporaryDirectory(prefix="lmap_draftquote_", dir="/tmp") as work:
        out = Path(work)
        extracted = out / "source.ts"
        extract(args.lair_copy, extracted)
        judged = run([os.environ.get("NODE", "node"), HERE / "judge.mjs", extracted], text=True)
        print(judged.stderr, end="", flush=True)
        whitespace, *cases = judged.stdout.splitlines()
        rows = [line.split("\t") for line in cases]
        if sum(label == "seeded" for label, _, _ in rows) != 20000:
            raise SystemExit("wrong seeded case count")
        if args.oracle_only:
            return
        for backend in ("rust", "llvm"):
            exe = build(backend, out / backend, compiler, rustc)
            compare(backend, exe, whitespace, rows)
            reproduce(backend, compiler, out)


if __name__ == "__main__":
    main()
