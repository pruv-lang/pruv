#!/usr/bin/env python3
"""Judge the pinned Lair overlay decision against independent hand Rust."""

import argparse
import hashlib
import os
from pathlib import Path
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
COMMIT = "7b253c749cf1a0400afc02df698b30c5edcd4914"
SOURCE = "src/renderer/browser-cover.ts"
SHA256 = "aa302b48e7dd94832c903eec0c3ea3496d6d12614420f86f3cfad719f8b3eba8"


def run(*args, **kwargs):
    return subprocess.run(args, stdout=subprocess.PIPE, check=True, **kwargs).stdout


def extract(copy, output):
    repo = os.environ.get("LAIR_REPO", Path.home() / "Projects/lair")
    blob = (copy / SOURCE).read_bytes() if copy else run(
        "git", "-C", repo, "show", f"{COMMIT}:{SOURCE}",
    )
    digest = hashlib.sha256(blob).hexdigest()
    if digest != SHA256:
        raise SystemExit(f"Unexpected SHA-256 for {SOURCE}: {digest}")
    print(f"Oracle {COMMIT}:{SOURCE} SHA-256 {digest}", flush=True)
    lines = blob.decode().splitlines(keepends=True)
    output.write_text("".join(lines[9:16] + lines[19:25] + lines[32:40]), encoding="utf-8")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--node", default=os.environ.get("CODEX_NODE", "node"))
    parser.add_argument("--rustc", default="rustc")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="agw_overlaycover_", dir="/tmp") as tmp:
        root = Path(tmp)
        print(f"Temporary directory: {root}", flush=True)
        source = root / "cut.mjs"
        extract(args.lair_copy, source)
        hand = root / "hand"
        run(args.rustc, "--edition=2021", "-O", HERE / "harness.rs", "-o", hand)
        judge = (args.node, HERE / "judge.mjs", source)
        cases = [line.split("\t", 2) for line in run(*judge, text=True).splitlines()]
        actual = run(hand, text=True, input="".join(data + "\n" for _, data, _ in cases)).splitlines()
        if len(cases) != len(actual):
            raise SystemExit(f"Expected {len(cases)} hand results, got {len(actual)}")
        for index, ((label, _, expected), observed) in enumerate(zip(cases, actual)):
            if expected != observed:
                raise SystemExit(f"{label} #{index}: {observed!r} != {expected!r}")
        fixed = {label: expected for label, _, expected in cases if label != "seeded"}
        print(f"PASS JS vs hand: {len(fixed)} fixed + {len(cases) - len(fixed)} seeded (0xa67c0e11)")
        for mutant in ("strict", "axis", "eager"):
            for line in run(*judge, mutant, text=True).splitlines():
                label, _, answer = line.split("\t", 2)
                if answer != fixed[label]:
                    print(f"KILLED {mutant} at {label}")
                    break
            else:
                raise SystemExit(f"Mutant survived: {mutant}")


if __name__ == "__main__":
    main()
