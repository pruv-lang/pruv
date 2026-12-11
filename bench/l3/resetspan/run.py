#!/usr/bin/env python3
"""Compare complete reset results against the pinned Lair reset method."""
import argparse
import hashlib
import json
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto  # noqa: E402

COMMIT = "351386e5da2f1772219758259002f02ea099e1b4"
SOURCE = "src/renderer/code-view/collab.ts"
SHA256 = "8946a6126765707e4a0acec5c6fde6106e6510cf8a113e544f7fea34c61435ca"


def run(args, **kwargs):
    return subprocess.run(list(map(str, args)), check=True, timeout=300, **kwargs).stdout


def compare(executable, inputs, expected):
    output = run([executable], input=inputs, stdout=subprocess.PIPE, text=True).splitlines()
    if len(output) != len(expected):
        raise ValueError(f"{executable.name}: expected {len(expected)} rows, got {len(output)}")
    for index, (line, reference) in enumerate(zip(output, expected)):
        actual = json.loads(line)
        if actual != reference:
            raise ValueError(f"{executable.name}: row {index}: {actual!r} != {reference!r}")
    print(f"{executable.name}: {len(output)} exact results", flush=True)


def build(work, backend, compiler):
    rustc = shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    work.mkdir()
    shutil.copyfile(HERE / "harness.rs", work / "harness.rs")
    solution = work / "solution.rs"
    link = []
    if backend == "hand":
        shutil.copytree(HERE / "hand", work / "hand")
        link = ["--cfg", "hand"]
    else:
        artifact = work / "port.ll" if backend == "llvm" else solution
        command = [
            compiler, HERE / "root.pruv", "--manifest", HERE / "pruv.json",
            "--backend", backend, "-o", artifact,
        ]
        if backend == "llvm":
            command += ["--rust-bindings", solution]
        run(command)
        if backend == "llvm":
            link, error = llvm_lto.host_objects(
                rustc, shutil.which("clang") or "clang", artifact,
                REPO / "pruvc/runtime.c", work, "port",
            )
            if error:
                raise RuntimeError(error)
    exe = work.parent / backend
    run([rustc, "--edition=2021", "-O", work / "harness.rs", "-o", exe, *link])
    return exe


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--lair", type=Path)
    source.add_argument("--lair-copy", type=Path)
    parser.add_argument("--compiler", type=Path, default=REPO / "pruvc-rs/target/release/pruvc")
    parser.add_argument("--hand-only", action="store_true")
    args = parser.parse_args()
    blob = ((args.lair_copy / SOURCE).read_bytes() if args.lair_copy else
            run(["git", "-C", args.lair, "show", f"{COMMIT}:{SOURCE}"], stdout=subprocess.PIPE))
    if hashlib.sha256(blob).hexdigest() != SHA256:
        raise ValueError("Full Lair source SHA-256 mismatch")
    print(f"{platform.platform()} oracle {COMMIT} {SHA256}", flush=True)
    with tempfile.TemporaryDirectory(prefix="resetspan-") as directory:
        work = Path(directory)
        extracted = work / "collab.ts"
        extracted.write_bytes(blob)
        fixture = json.loads(run(["node", HERE / "judge.mjs", extracted], stdout=subprocess.PIPE))
        inputs = "\n".join(fixture["cases"]) + "\n"
        print(f"seed={fixture['seed']:#x}, oracle mutants={fixture['killed']}", flush=True)
        lanes = ("hand",) if args.hand_only else ("hand", "rust", "llvm")
        for backend in lanes:
            compare(build(work / f"{backend}-build", backend, args.compiler.resolve()), inputs, fixture["results"])


if __name__ == "__main__":
    main()
