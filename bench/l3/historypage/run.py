#!/usr/bin/env python3
"""Compare complete pinned JavaScript traces with the independent Rust implementation."""
import argparse
import hashlib
from pathlib import Path
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
PIN = "1f721b8cbb1aa173a92073f4153a8ff3426b502e"
SOURCE = "src/renderer/release-notes-view.ts"
SHA256 = "8b839e35b326e3ac1d63b59b1f21d4b4530f9320617c532b648fcc1b787e8536"
CASES = 20009


def run(*argv, **kwargs):
    return subprocess.run(argv, check=True, timeout=240, stdout=subprocess.PIPE, **kwargs).stdout


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--lair", type=Path)
    source.add_argument("--lair-copy", type=Path)
    parser.add_argument("--pin-only", action="store_true")
    args = parser.parse_args()
    if args.lair_copy:
        blob = (args.lair_copy / SOURCE).read_bytes()
    else:
        blob = run("git", "-C", args.lair, "show", f"{PIN}:{SOURCE}")
    digest = hashlib.sha256(blob).hexdigest()
    if digest != SHA256:
        raise ValueError(f"{SOURCE} SHA-256 mismatch: {digest} (expected {SHA256})")
    print(f"PIN {'copy' if args.lair_copy else 'git'} {PIN} {SOURCE} {digest}", flush=True)
    if args.pin_only:
        return

    with tempfile.TemporaryDirectory(prefix="aib_judge_", dir="/tmp") as directory:
        scratch = Path(directory)
        print(f"TEMP {scratch}", flush=True)
        oracle = scratch / "oracle.ts"
        oracle.write_bytes(blob)
        rows = run("node", HERE / "judge.mjs", oracle).splitlines()
        if len(rows) != CASES:
            raise ValueError(f"expected {CASES} cases, got {len(rows)}")
        inputs, expected = zip(*(row.split(b"\t", 1) for row in rows))
        runner = scratch / "runner"
        run("rustc", "--edition=2021", "-O", HERE / "harness.rs", "-o", runner)
        results = run(runner, input=b"\n".join(inputs) + b"\n").splitlines()
        if len(results) != len(expected):
            raise ValueError(f"hand returned {len(results)} results for {len(expected)} cases")
        for index, (actual, want) in enumerate(zip(results, expected)):
            if actual != want:
                raise ValueError(f"case {index}: {inputs[index]!r}: hand {actual!r}, JS {want!r}")
        print(f"JS and hand Rust: {len(results)} complete traces agree", flush=True)


if __name__ == "__main__":
    main()
