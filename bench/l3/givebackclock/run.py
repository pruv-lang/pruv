#!/usr/bin/env python3
"""Judge AHR with the pinned Lair function and native Rust hosts."""

import argparse
import hashlib
import json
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

PIN = "1f721b8cbb1aa173a92073f4153a8ff3426b502e"
SOURCE = "src/renderer/browser-give-back.ts"
SHA256 = "56090fce2e5d7a9e15338c26b9ccaa8be4ddcf1a88790dab38ef812c23cb2766"
COUNT = 20017
ENTRY = "remain"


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


def encode(cases):
    return "".join(f"{'-' if at is None else at} {now}\n"
                   for _, at, now, _ in cases).encode("ascii")


def decode(row):
    # Host-only localization adapter: emit exactly the translation call trace and
    # deterministic returned text used by the JS stub.
    key = "browser.giveBack."
    fields = row.split()
    if fields == ["missing"]:
        return [None, []]
    if fields == ["soon"]:
        return [key + "soon", [[key + "soon"]]]
    if len(fields) == 2 and fields[0] == "sec":
        params = {"s": int(fields[1])}
    elif len(fields) == 3 and fields[0] == "minSec":
        params = {"m": int(fields[1]), "s": int(fields[2])}
    else:
        raise ValueError(f"Unexpected countdown output: {row!r}")
    inner = key + fields[0]
    time = inner + ":" + json.dumps(params, separators=(",", ":"))
    outer = key + "in"
    args = {"time": time}
    text = outer + ":" + json.dumps(args, separators=(",", ":"))
    return [text, [[inner, params], [outer, args]]]


def compare(args, temp, lane, module, link, cases, payload):
    harness = temp / f"{lane}_harness.rs"
    harness.write_text((HERE / "harness.rs").read_text().replace("@MODULE@", str(module)))
    executable = temp / f"{lane}_runner"
    capture([args.rustc, "--edition=2021", "-O", harness, "-o", executable, *link])
    rows = capture([executable], payload).decode("ascii").splitlines()
    if len(rows) != len(cases):
        raise ValueError(f"{lane}: expected {len(cases)} results, got {len(rows)}")
    for (name, *_, expected), row in zip(cases, rows):
        actual = decode(row)
        if actual != expected:
            raise ValueError(f"{lane}: {name}: expected {expected!r}, got {actual!r}")
    print(f"{lane}: {len(cases)} complete results agree", flush=True)


def show_entries(backend, bindings, artifact):
    if backend == "rust":
        lines = bindings.read_text().splitlines()
        for i, line in enumerate(lines):
            if re.search(rf"\bfn {ENTRY}(?:__pruv_body)?\(", line):
                print("\n".join(lines[i:i + 25]), flush=True)
    else:
        for line in bindings.read_text().splitlines():
            if ENTRY in line or "MaybeUninit" in line or "as_ptr()" in line:
                print(line, flush=True)
        for body in re.findall(r"^define .*?^}", artifact.read_text(), re.M | re.S):
            if ENTRY in body.splitlines()[0]:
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

    with tempfile.TemporaryDirectory(prefix="ahr_", dir="/tmp") as scratch:
        temp = Path(scratch)
        print(f"TEMP {temp}", flush=True)
        blob = pin(args, temp)
        if args.pin_only:
            return
        cases = [json.loads(row) for row in capture([args.node, HERE / "judge.mjs", blob]).splitlines()]
        if len(cases) != COUNT or len({case[0] for case in cases}) != COUNT:
            raise ValueError(f"Expected {COUNT} unique case names")
        payload = encode(cases)
        compare(args, temp, "hand", HERE / "hand.rs", [], cases, payload)
        if args.hand_only:
            return

        failed = []
        for backend in ("rust", "llvm"):
            bindings = temp / f"{backend}.rs"
            artifact = temp / "llvm.ll" if backend == "llvm" else bindings
            options = ["--rust-bindings", bindings] if backend == "llvm" else []
            # The synthetic judge supplies exactly the requires domain. Keep verification on
            # and omit its host-side replay so entry shape can be compared to the hand kernel.
            compiler = [args.pruvc, HERE / "root.pruv", "--manifest", HERE / "pruv.json",
                        "--backend", backend, "--trust-callers", "-o", artifact, *options]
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
