#!/usr/bin/env python3
"""Judge the hand assignment recognizer and reproduce the blocked shapes."""
import argparse
import hashlib
import json
from pathlib import Path
import platform
import shutil
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
COMMIT = "351386e5da2f1772219758259002f02ea099e1b4"
SOURCE = "src/backend/confirm-commands.ts"
SHA256 = "1cb5e9784fe72a83dbeb1b12480e49a301a8f5e58fa237f7e9c489b222293680"


def run(args, **kwargs):
    return subprocess.run(list(map(str, args)), check=True, timeout=300, **kwargs).stdout


def check_gaps(compiler, work):
    sources = [HERE / "root.pruv", *sorted((HERE / "repro").glob("*.pruv"))]
    for backend in ("rust", "llvm"):
        for source in sources:
            command = [compiler, source, "--backend", backend, "-o", work / "blocked"]
            if source == HERE / "root.pruv":
                command += ["--manifest", HERE / "pruv.json"]
            result = subprocess.run(list(map(str, command)), capture_output=True, text=True, timeout=60)
            if result.returncode == 0:
                raise RuntimeError(f"{backend} now accepts {source.name}; revisit the structural gate")
            try:
                diagnostic = json.loads(result.stderr.strip() or result.stdout.strip())
            except json.JSONDecodeError as error:
                raise RuntimeError(result.stderr + result.stdout) from error
            if diagnostic.get("stage") != "type" or diagnostic.get("code") != "unknown_method":
                raise RuntimeError(f"Unexpected {backend} result for {source.name}: {diagnostic}")
            print(f"{backend} {source.name}: {diagnostic['stage']}/{diagnostic['code']} "
                  f"{diagnostic.get('message', diagnostic)}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--lair", type=Path)
    source.add_argument("--lair-copy", type=Path)
    parser.add_argument("--check-gaps", action="store_true")
    parser.add_argument("--compiler", type=Path, default=REPO / "pruvc-rs/target/release/pruvc")
    args = parser.parse_args()
    blob = ((args.lair_copy / SOURCE).read_bytes() if args.lair_copy else
            run(["git", "-C", args.lair, "show", f"{COMMIT}:{SOURCE}"], stdout=subprocess.PIPE))
    if hashlib.sha256(blob).hexdigest() != SHA256:
        raise ValueError("Full Lair source SHA-256 mismatch")
    print(f"{platform.platform()} oracle {COMMIT} {SHA256}", flush=True)
    with tempfile.TemporaryDirectory(prefix="assignmentword-") as directory:
        work = Path(directory)
        extracted = work / "confirm-commands.ts"
        extracted.write_bytes(blob)
        fixture = json.loads(run(["node", HERE / "judge.mjs", extracted], stdout=subprocess.PIPE))
        inputs = "\n".join(fixture["cases"]) + "\n"
        print(f"seed={fixture['seed']:#x}, oracle mutants={fixture['killed']}", flush=True)
        hand = work / "hand"
        rustc = shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
        run([rustc, "--edition=2021", "-O", HERE / "harness.rs", "-o", hand])
        rows = run([hand], input=inputs, stdout=subprocess.PIPE, text=True).splitlines()
        if len(rows) != len(fixture["results"]):
            raise ValueError(f"Unexpected hand row count: {len(rows)}")
        for index, (line, expected) in enumerate(zip(rows, fixture["results"])):
            if line != ("true" if expected else "false"):
                raise ValueError(f"Hand mismatch in row {index}: {line!r} != {expected!r}")
        print(f"hand: {len(rows)} exact results", flush=True)
        if args.check_gaps:
            check_gaps(args.compiler.resolve(), work)


if __name__ == "__main__":
    main()
