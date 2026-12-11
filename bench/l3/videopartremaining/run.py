#!/usr/bin/env python3
"""Compare pinned video I/O using hand Rust and both verified release lanes."""
import argparse
import hashlib
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto

PIN = "a72d4253d93aaa32c1b320870041bf4ed9f6e91c"
SOURCE = "src/desktop/theme/video.ts"
SHA = "8352dca886aa671e27272aafcbf7cd0bfc7ee0d89509a7c3fdcd3d0796a05c98"


def run(command, **options):
    return subprocess.run(command, check=True, timeout=180, **options)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    oracle = parser.add_mutually_exclusive_group(required=True)
    oracle.add_argument("--lair", type=Path)
    oracle.add_argument("--lair-copy", type=Path)
    parser.add_argument("--pin-only", action="store_true")
    parser.add_argument("--show-shape", action="store_true")
    parser.add_argument("--pruvc", type=Path, default=REPO / "pruvc-rs/target/release/pruvc")
    args = parser.parse_args()
    blob = ((args.lair_copy / SOURCE).read_bytes() if args.lair_copy else
            run(["git", "-C", args.lair, "show", f"{PIN}:{SOURCE}"], capture_output=True).stdout)
    actual = hashlib.sha256(blob).hexdigest()
    if actual != SHA:
        raise ValueError(f"{SOURCE}: expected {SHA}, got {actual}")
    print(f"{'copy' if args.lair_copy else 'git'} {PIN} {SOURCE} {actual}", flush=True)
    if args.pin_only:
        return

    rustc = os.environ.get("RUSTC", "rustc")
    clang = os.environ.get("PRUV_CLANG", "clang")
    with TemporaryDirectory(prefix="lmap-akc-") as temporary:
        work = Path(temporary)
        print(f"TEMP {work}", flush=True)
        (work / "video.ts").write_bytes(blob)
        runners = []
        compiler = args.pruvc.resolve()
        for lane in ("hand", "rust", "llvm"):
            directory = work / lane
            directory.mkdir()
            binding = directory / "solution.rs"
            link = []
            if lane == "hand":
                shutil.copyfile(HERE / "hand.rs", binding)
            else:
                artifact = binding if lane == "rust" else directory / "solution.ll"
                flags = ["--rust-bindings", binding] if lane == "llvm" else []
                run([compiler, HERE / "root.pruv", "--manifest", HERE / "pruv.json",
                     "--backend", lane, "-o", artifact, *flags])
                if args.show_shape and lane == "llvm":
                    for function in re.findall(r"^define [^\n]*remaining[^\n]*\n.*?^}",
                                               artifact.read_text(), re.M | re.S):
                        print(function, flush=True)
                if lane == "llvm":
                    link = llvm_lto.bench_link_args(clang, artifact, REPO / "pruvc/runtime.c", rustc=rustc)
            if args.show_shape:
                functions = re.findall(r"^(?:pub )?fn remaining[^\n]*\n.*?^}", binding.read_text(), re.M | re.S)
                print(f"{lane} binding:\n" + "\n".join(functions), flush=True)
            harness = directory / "harness.rs"
            shutil.copyfile(HERE / "harness.rs", harness)
            runner = directory / lane
            run([rustc, "--edition=2021", "-O", harness, "-o", runner, *link])
            runners.append(runner)
        run([os.environ.get("NODE", "node"), HERE / "judge.mjs", work / "video.ts", *runners])


if __name__ == "__main__":
    main()
