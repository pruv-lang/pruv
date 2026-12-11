#!/usr/bin/env python3
"""Judge a pinned Lair fragment against native Rust hosts."""

import argparse
import hashlib
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto  # noqa: E402

PIN = "a72d4253d93aaa32c1b320870041bf4ed9f6e91c"
SOURCE = "src/desktop/browser/agent-annotate.ts"
SHA256 = "d44b90590cdf3a007c5b1e0dc2cbdd4a70722747e902b6536b28d8a03037c199"
COUNT = 40016
ENTRIES = ("poll_deadline", "poll_delay", "min_i64", "max_i64")


def capture(argv, payload=None):
    return subprocess.run(argv, input=payload, stdout=subprocess.PIPE,
                          check=True, timeout=300).stdout


def pin(args, temp):
    if args.lair_copy:
        source = (args.lair_copy / SOURCE).read_bytes()
    else:
        source = capture(["git", "-C", args.lair, "show", f"{PIN}:{SOURCE}"])
    actual = hashlib.sha256(source).hexdigest()
    if actual != SHA256:
        raise ValueError(f"{SOURCE}: expected {SHA256}, got {actual}")
    print(f"PIN {'copy' if args.lair_copy else 'git'} {PIN} {SOURCE} {actual}", flush=True)
    blob = temp / Path(SOURCE).name
    blob.write_bytes(source)
    return blob


def compare(args, temp, lane, module, link, cases, payload):
    harness = temp / f"{lane}_harness.rs"
    harness.write_text((HERE / "harness.rs").read_text().replace("@MODULE@", str(module)))
    executable = temp / f"{lane}_runner"
    capture([args.rustc, "--edition=2021", "-O", harness, "-o", executable, *link])
    rows = capture([executable], payload).decode("ascii").splitlines()
    if len(rows) != len(cases):
        raise ValueError(f"{lane}: expected {len(cases)} results, got {len(rows)}")
    for index, (actual, expected) in enumerate(zip(rows, cases)):
        if actual != expected:
            raise ValueError(f"{lane}: case {index}: expected {expected!r}, got {actual!r}")
    for entry in ("deadline", "delay"):
        count = sum(row.startswith(entry + " ") for row in rows)
        if count != COUNT // 2:
            raise ValueError(f"{lane}: {entry} returned {count} results")
        print(f"{lane}: {entry}: {count} complete results agree", flush=True)


def show_entries(backend, bindings, artifact):
    for block in re.split(r"(?m)(?=^(?:pub )?(?:unsafe )?fn |^define )",
                          bindings.read_text()):
        if block and any(re.search(rf"\bfn {entry}(?:__pruv_body)?\(", block.splitlines()[0])
                         for entry in ENTRIES):
            print(block.rstrip(), flush=True)
    if backend == "llvm":
        for body in re.findall(r"^define .*?^}", artifact.read_text(), re.M | re.S):
            if any(entry in body.splitlines()[0] for entry in ENTRIES):
                print(body, flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    origin = parser.add_mutually_exclusive_group(required=True)
    origin.add_argument("--lair", type=Path)
    origin.add_argument("--lair-copy", type=Path)
    parser.add_argument("--pin-only", action="store_true")
    parser.add_argument("--hand-only", action="store_true")
    parser.add_argument("--show-entries", action="store_true")
    parser.add_argument("--pruvc", default=REPO / "pruvc-rs/target/release/pruvc")
    parser.add_argument("--rustc", default="rustc")
    parser.add_argument("--clang", default="clang")
    parser.add_argument("--node", default=os.environ.get("NODE", "node"))
    args = parser.parse_args()

    with tempfile.TemporaryDirectory(prefix="pruv_lmapajl_", dir="/tmp") as scratch:
        temp = Path(scratch)
        print(f"TEMP {temp}", flush=True)
        blob = pin(args, temp)
        if args.pin_only:
            return
        pairs = [row.split(b"\t") for row in capture(
            [args.node, HERE / "judge.mjs", blob]).splitlines()]
        if len(pairs) != COUNT or any(len(pair) != 2 for pair in pairs):
            raise ValueError(f"Expected {COUNT} input/result pairs")
        inputs, expected = zip(*pairs)
        payload = b"\n".join(inputs) + b"\n"
        cases = [row.decode("ascii") for row in expected]
        compare(args, temp, "hand", HERE / "hand.rs", [], cases, payload)
        if args.hand_only:
            return

        failed = []
        for backend in ("rust", "llvm"):
            bindings = temp / f"{backend}.rs"
            artifact = temp / "llvm.ll" if backend == "llvm" else bindings
            options = ["--rust-bindings", bindings] if backend == "llvm" else []
            compiler = [args.pruvc, HERE / "root.pruv", "--manifest", HERE / "pruv.json",
                        "--backend", backend, "-o", artifact, *options]
            try:
                capture(compiler)
                if args.show_entries:
                    show_entries(backend, bindings, artifact)
                link = (llvm_lto.bench_link_args(args.clang, artifact, REPO / "pruvc/runtime.c",
                                                rustc=args.rustc)
                        if backend == "llvm" else [])
                compare(args, temp, backend, bindings, link, cases, payload)
            except (subprocess.CalledProcessError, ValueError) as error:
                print(f"{backend}: {error}", file=sys.stderr, flush=True)
                failed.append(backend)
        if failed:
            sys.exit(2)


if __name__ == "__main__":
    main()
