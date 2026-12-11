#!/usr/bin/env python3
"""Build the checked release lanes and drive the pinned Lair oracle."""

import argparse
import hashlib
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

SEED = 0xA55B6BDA


def build(work, compiler, rustc, clang, backend, show_entries):
    out = work / backend
    out.mkdir()
    binding = out / "port.rs"
    artifact = binding if backend == "rust" else out / "port.ll"
    command = [
        compiler, HERE / "root.pruv", "--manifest", HERE / "pruv.json",
        "--backend", backend, "-o", artifact,
    ]
    if backend == "llvm":
        command += ["--rust-bindings", binding]
    subprocess.run(command, check=True)
    if show_entries:
        print(f"=== {backend} generated entry ===", flush=True)
        sources = [binding] if backend == "rust" else [binding, artifact]
        for source in sources:
            for line in source.read_text().splitlines():
                if (line.strip().startswith(("define ", "if ", "else ", "ret ", "br "))
                        or any(token in line for token in (
                            "tail_want", "tail_length", "clamped", "icmp ", "select ", "panic_requires"
                        ))):
                    print(line)
        sys.stdout.flush()

    link = []
    if backend == "llvm":
        runtime = REPO / "pruvc/runtime.c"
        link = llvm_lto.bench_link_args(clang, artifact, runtime, rustc=rustc)
    driver = out / "driver.rs"
    driver.write_text((HERE / "harness.rs").read_text()
                      .replace("@HAND@", str(HERE / "hand.rs"))
                      .replace("@PORT@", str(binding)))
    runner = out / "runner"
    subprocess.run([rustc, "--edition=2021", "-O", driver, "-o", runner, *link], check=True)
    return runner


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", type=lambda value: int(value, 0), default=SEED)
    parser.add_argument("--generated", type=int, default=20000)
    parser.add_argument("--oracle-only", action="store_true")
    parser.add_argument("--show-entries", action="store_true")
    args = parser.parse_args()
    if not 0 < args.seed < 2**32 or args.generated < 0:
        parser.error("expected a nonzero u32 seed and nonnegative generated count")

    mode = "copy" if args.lair_copy else "git"
    root = args.lair_copy or Path(os.environ.get("LAIR_REPO", Path.home() / "Projects/lair"))
    node = os.environ.get("NODE", "node")
    command = [node, HERE / "judge.mjs", mode, root, str(args.generated), str(args.seed)]
    if args.oracle_only:
        subprocess.run(command, check=True)
        return

    compiler = Path(os.environ.get("PRUVC_RS", REPO / "pruvc-rs/target/release/pruvc")).resolve()
    rustc = os.environ.get("RUSTC", shutil.which("rustc") or "rustc")
    clang = os.environ.get("PRUV_CLANG", shutil.which("clang") or "clang")
    print(f"release pruvc SHA-256 {hashlib.sha256(compiler.read_bytes()).hexdigest()}", flush=True)
    subprocess.run([rustc, "--version"], check=True)
    subprocess.run([node, "--version"], check=True)
    with tempfile.TemporaryDirectory(prefix="lmap_ajo_") as directory:
        print(f"temporary build {directory} (removed on exit)", flush=True)
        for backend in ("rust", "llvm"):
            command.append(build(Path(directory), compiler, rustc, clang, backend, args.show_entries))
        subprocess.run(command, check=True)


if __name__ == "__main__":
    main()
