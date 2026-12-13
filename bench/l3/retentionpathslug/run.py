#!/usr/bin/env python3
"""Compare the pinned slug oracle with hand Rust and both generated ports."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]

sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto


def run(argv, *, payload=None, check=True):
    return subprocess.run(argv, input=payload, stdout=subprocess.PIPE, text=True,
                          encoding="utf-8", timeout=180, check=check)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--lair", type=Path, default=Path.home() / "Projects" / "lair")
    mode.add_argument("--lair-copy", type=Path)
    parser.add_argument("--oracle-only", action="store_true")
    args = parser.parse_args()
    raw = run([os.environ.get("NODE", "node"), HERE / "judge.mjs",
               "copy" if args.lair_copy else "git", args.lair_copy or args.lair]).stdout
    print(f"Fixture SHA-256 {hashlib.sha256(raw.encode()).hexdigest()}", flush=True)
    if args.oracle_only:
        return

    cases = json.loads(raw)
    payload = "".join(case["wire"] + "\n" for case in cases)
    compiler = os.environ.get("PRUVC_RS", REPO / "pruvc-rs/target/release/pruvc")
    with tempfile.TemporaryDirectory(prefix="lmapaga_") as temp:
        work = Path(temp)
        print(f"Temporary build: {work}", flush=True)
        exe = work / ("hand.exe" if os.name == "nt" else "hand")
        subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "-O",
                        HERE / "harness.rs", "-o", exe], check=True, timeout=180)
        actual = run([exe], payload=payload).stdout.splitlines()
        if len(actual) != len(cases):
            raise RuntimeError(f"Hand runner returned {len(actual)} of {len(cases)} rows")
        for case, result in zip(cases, actual):
            if result != case["expected"]:
                raise RuntimeError(f"Hand output differs on {case['name']}")
        print(f"hand: {len(cases)} compared, 0 excluded, 0 differences", flush=True)

        for backend in ("rust", "llvm"):
            negative = run([compiler, HERE / "repro_utf16_append.pruv", "--backend", backend,
                            "-o", work / "unused"], check=False)
            diagnostics = [json.loads(line) for line in negative.stdout.splitlines() if line.startswith("{")]
            if negative.returncode != 1 or not diagnostics or (
                    diagnostics[0].get("stage"), diagnostics[0].get("code")) != ("verify", "invariant_preserved"):
                raise RuntimeError(f"{backend}: insufficient invariant was not rejected")
            binding = work / "solution.rs"
            cmd = [compiler, HERE / "root.pruv", "--manifest", HERE / "pruv.json", "--backend", backend]
            link = []
            rustc = os.environ.get("RUSTC", "rustc")
            if backend == "llvm":
                ir = work / "solution.ll"
                run([*cmd, "-o", ir, "--rust-bindings", binding])
                link = llvm_lto.bench_link_args(os.environ.get("CLANG", "clang"), ir,
                                               REPO / "pruvc/runtime.c", "retentionpathslug", rustc)
            else:
                run([*cmd, "-o", binding])
            harness = work / "harness.rs"
            harness.write_bytes((HERE / "harness.rs").read_bytes())
            run([rustc, "--edition=2021", "-O", "--cfg", "generated", harness, "-o", exe, *link])
            if run([exe], payload=payload).stdout.splitlines() != actual:
                raise RuntimeError(f"{backend}: generated output differs from hand Rust")
            print(f"{backend}: {len(cases)} compared, 0 excluded, 0 differences", flush=True)


if __name__ == "__main__":
    main()
