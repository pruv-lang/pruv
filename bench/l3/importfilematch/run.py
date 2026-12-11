#!/usr/bin/env python3
"""Compare the pinned original with independent hand Rust and verified release Pruv."""
import argparse
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto  # noqa: E402

MUTANTS = {
    "target_missing_ino": ("        && expected.target.ino == info.metadata.ino\n", ""),
    "entry_missing_ino": ("        && info.metadata.ino == expected.entry.ino\n", ""),
    "target_wrong_reference": ("expected.target.", "expected.entry."),
    "entry_wrong_reference": ("== expected.entry.", "== expected.target."),
    "target_rounded_mtime": ("expected.target.mtime_ms == info.metadata.mtime_ms",
                             "expected.target.mtime_ms.round() == info.metadata.mtime_ms.round()"),
    "entry_rounded_mtime": ("info.metadata.mtime_ms == expected.entry.mtime_ms",
                            "info.metadata.mtime_ms.round() == expected.entry.mtime_ms.round()"),
}


def rust_binary(source, output, *flags):
    rustc = os.environ.get("RUSTC", "rustc")
    subprocess.run([rustc, "--edition=2021", "-O", source, "-o", output, *flags], check=True)


def show_shape(backend, path):
    lines = path.read_text().splitlines()
    if backend == "llvm":
        pattern = r"^define .*@[^ (]*(matches_file|same_entry)(?:__typed|__pruv_body)?\("
    else:
        pattern = r"^(pub )?fn [^ (]*(matches_file|same_entry)\("
    for index, line in enumerate(lines):
        if re.search(pattern, line):
            print(f"{path.name}:{index + 1} {line}")
            for offset, body in enumerate(lines[index + 1:], index + 2):
                print(f"{offset}: {body}")
                if body == "}":
                    break


def build(compiler, backend, work):
    work.mkdir()
    for name in ("root.pruv", "pruv.json", "harness.rs"):
        shutil.copyfile(HERE / name, work / name)
    bindings = work / "solution.rs"
    llvm = backend == "llvm"
    artifact = work / "gen.ll" if llvm else bindings
    command = [compiler, work / "root.pruv", "--manifest", work / "pruv.json",
               "--backend", backend, "-o", artifact]
    if llvm:
        command += ["--rust-bindings", bindings]
    compiled = subprocess.run(command, capture_output=True, text=True)
    if compiled.returncode:
        print(f"{backend} build exit={compiled.returncode}\n{compiled.stdout}{compiled.stderr}", flush=True)
        return None
    flags = []
    if llvm:
        flags = llvm_lto.bench_link_args(os.environ.get("PRUV_CLANG", "clang"), artifact, REPO / "pruvc/runtime.c")
    exe = work / "runner"
    rust_binary(work / "harness.rs", exe, *flags)
    print(f"{backend} verified and linked", flush=True)
    show_shape("rust", bindings)
    if llvm:
        show_shape("llvm", artifact)
    return exe


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--compiler", type=Path, default=REPO / "pruvc-rs/target/release/pruvc")
    args = parser.parse_args()
    oracle = ["node", HERE / "judge.mjs"]
    if args.lair_copy is not None:
        oracle += ["--lair-copy", args.lair_copy]
    with tempfile.TemporaryDirectory(prefix="agv_", dir="/tmp") as temp:
        print(f"temporary directory: {temp}", flush=True)
        work = Path(temp)
        (work / "hand").mkdir()
        hand = HERE / "hand/importfilematch.rs"
        body = hand.read_text()
        shutil.copyfile(HERE / "harness.rs", work / "harness.rs")
        rust_binary(HERE / "harness.rs", work / "hand_runner", "--cfg", "hand")
        runners = [f"hand={work / 'hand_runner'}"]
        for name, change in MUTANTS.items():
            mutant = body.replace(*change)
            assert mutant != body, name
            (work / "hand/importfilematch.rs").write_text(mutant)
            rust_binary(work / "harness.rs", work / name, "--cfg", "hand")
            runners.append(f"mutant:{name}={work / name}")
        available = 0
        for backend in ("rust", "llvm"):
            exe = build(args.compiler, backend, work / backend)
            if exe is not None:
                runners.append(f"{backend}={exe}")
                available += 1
        subprocess.run([*oracle, "--runners", *runners], check=True)
        return 0 if available == 2 else 1


if __name__ == "__main__":
    sys.exit(main())
