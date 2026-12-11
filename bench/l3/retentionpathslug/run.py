#!/usr/bin/env python3
"""Compare the pinned slug oracle with hand Rust and reproduce the proof gap."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]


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
            for source in ("root.pruv", "repro_utf16_append.pruv"):
                cmd = [compiler, HERE / source, "--backend", backend, "-o", work / "unused"]
                if source == "root.pruv":
                    cmd += ["--manifest", HERE / "pruv.json"]
                proc = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8", timeout=180)
                combined = proc.stdout + proc.stderr
                print(f"{backend}/{source}: {combined.strip()}", flush=True)
                diagnostic = next((json.loads(line) for line in combined.splitlines()
                                   if line.startswith("{")), {})
                if (proc.returncode != 1 or diagnostic.get("stage") != "verify"
                        or diagnostic.get("code") != "invariant_preserved"):
                    raise RuntimeError(f"{backend}/{source}: expected the recorded proof gap")
            print(f"{backend}: 0 compared, {len(cases)} excluded (proof gap)", flush=True)


if __name__ == "__main__":
    main()
