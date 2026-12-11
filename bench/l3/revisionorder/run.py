#!/usr/bin/env python3
"""Judge newest-first revision ordering and reproduce the slice sort gap."""

import argparse
from collections import Counter
import json
import os
from pathlib import Path
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
SEED = 0xA1A0_0052


def run(command, **kwargs):
    return subprocess.run(command, check=True, capture_output=True, text=True, **kwargs).stdout


def check(label, original, result, expected):
    if len(result) != len(original):
        return f"{label}: length changed"
    if Counter(result) != Counter(original):
        return f"{label}: contents are not a permutation"
    if any(a < b for a, b in zip(result, result[1:])):
        return f"{label}: order is not descending"
    if result != expected:
        return f"{label}: full result differs from pinned JS"
    return None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group()
    source.add_argument("--lair", type=Path, default=Path.home() / "Projects/lair")
    source.add_argument("--lair-copy", type=Path)
    parser.add_argument("--hand-only", action="store_true")
    parser.add_argument("--compiler", type=Path, default=REPO / "pruvc-rs/target/release/pruvc")
    parser.add_argument("--generated", type=int, default=20000)
    args = parser.parse_args()
    data = run([os.environ.get("NODE", "node"), HERE / "judge.mjs",
                "copy" if args.lair_copy else "git", args.lair_copy or args.lair,
                str(SEED), str(args.generated)])
    metadata, *records = data.splitlines()
    cases = [json.loads(line) for line in records]
    print(metadata, flush=True)
    for label, original, expected in cases:
        if any(not isinstance(value, int) or not 0 <= value <= 999999999 for value in original):
            raise ValueError(f"{label}: revision outside judged range")
        if failure := check(label, original, expected, expected):
            raise AssertionError(failure)
    payload = "".join(" ".join(map(str, original)) + "\n" for _, original, _ in cases)

    with tempfile.TemporaryDirectory(prefix="revisionorder-") as temp:
        work = Path(temp)
        print(f"temporary directory: {work}", flush=True)
        executable = work / "hand"
        run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "-O",
             HERE / "harness.rs", "-o", executable])
        for variant, witness in [("hand", None), ("lexical", "lexical-witness"),
                                 ("ascending", "lexical-witness"), ("dedup", "duplicate-witness")]:
            output = run([executable, variant], input=payload).splitlines()
            if len(output) != len(cases):
                raise AssertionError(f"{variant}: wrong row count")
            failures = dict(
                (label, failure)
                for (label, original, expected), row in zip(cases, output)
                if (failure := check(label, original, list(map(int, row.split())), expected))
            )
            if witness is None:
                if failures:
                    raise AssertionError(next(iter(failures.values())))
                print(f"hand Rust: {len(cases)} full results match JS", flush=True)
            else:
                if witness not in failures:
                    raise AssertionError(f"{variant}: {witness} survived")
                print(f"{variant} killed by {failures[witness]}", flush=True)

        if args.hand_only:
            return
        control = work / "slice.pruv"
        control.write_text(
            "pub fn borrow_length(inout revisions: [i64]) -> i64 "
            "ensures result == len(revisions) { return len(revisions); }\n"
        )
        for backend in ("rust", "llvm"):
            command = [args.compiler.resolve(), HERE / "root.pruv", "--manifest",
                       HERE / "pruv.json", "--backend", backend, "--trust-callers",
                       "-o", work / f"exact-{backend}"]
            result = subprocess.run(command, capture_output=True, text=True)
            diagnostics = (result.stdout + result.stderr).strip()
            print(f"{backend} exact entry exit {result.returncode}: {diagnostics}", flush=True)
            messages = [json.loads(line) for line in diagnostics.splitlines()
                        if line.startswith("{")]
            if not result.returncode or not any(
                message.get("stage") == "type" and message.get("code") == "unknown_method"
                and "sort_by" in message.get("message", "") for message in messages
            ):
                raise RuntimeError(f"{backend}: slice sort gap changed; recheck native entry")
            print(f"{backend}: {len(cases)} comparisons blocked", flush=True)
            artifact = work / f"slice-{backend}"
            run([args.compiler.resolve(), control, "--backend", backend,
                 "--trust-callers", "-o", artifact])
            marker = "1u64 << 40" if backend == "rust" else "1099511627776"
            guards = [line.strip() for line in artifact.read_text().splitlines() if marker in line]
            if not guards:
                raise RuntimeError(f"{backend}: expected public slice length guard")
            print(f"{backend} mutable slice control: {guards[0]}", flush=True)


if __name__ == "__main__":
    main()
