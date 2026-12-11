#!/usr/bin/env python3
"""Judge the pinned announcement on the hand and verified release lanes."""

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
SOURCE = "src/renderer/panes.ts"
DIGEST = "c7604c13da187af39f4c0b2dad44d08fabacd0cb0a4ee64d7f7230afbea48c09"


def run(command, **kwargs):
    return subprocess.run(command, check=True, timeout=180, **kwargs)


def pinned(args):
    blob = ((args.lair_copy / SOURCE).read_bytes() if args.lair_copy else
            run(["git", "-C", args.lair, "show", f"{PIN}:{SOURCE}"], capture_output=True).stdout)
    actual = hashlib.sha256(blob).hexdigest()
    if actual != DIGEST:
        raise ValueError(f"{SOURCE}: expected {DIGEST}, got {actual}")
    print(f"PIN {'copy' if args.lair_copy else 'git'} {PIN} {SOURCE} {actual}", flush=True)
    return blob


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    oracle = parser.add_mutually_exclusive_group(required=True)
    oracle.add_argument("--lair", type=Path)
    oracle.add_argument("--lair-copy", type=Path)
    parser.add_argument("--pin-only", action="store_true")
    parser.add_argument("--show-shape", action="store_true")
    parser.add_argument("--pruvc", default=REPO / "pruvc-rs/target/release/pruvc")
    parser.add_argument("--clang", default="clang")
    parser.add_argument("--rustc", default="rustc")
    parser.add_argument("--node", default=os.environ.get("NODE", "node"))
    args = parser.parse_args()
    blob = pinned(args)
    if args.pin_only:
        return
    with tempfile.TemporaryDirectory(prefix="lmap-ajf-") as directory:
        out = Path(directory)
        print(f"TEMP {out}", flush=True)
        source = out / "panes.ts"
        source.write_bytes(blob)
        run([args.node, HERE / "judge.mjs", source, out])
        payload = (out / "input.txt").read_bytes()
        expected = (out / "expected.txt").read_bytes().splitlines()
        harness = (HERE / "harness.rs").read_text()
        hand = HERE / "hand.rs"

        def judge(lane, module, link=(), mutant=False):
            driver = out / (lane + "_driver.rs")
            driver.write_text(harness.replace("@MODULE@", str(module)))
            runner = out / lane
            run([args.rustc, "--edition=2021", "-O", driver, "-o", runner, *link])
            result = run([runner], input=payload, capture_output=True).stdout
            actual = result.splitlines()
            assert len(actual) == len(expected), (lane, len(actual), len(expected))
            differences = [index for index, (a, b) in enumerate(zip(actual, expected)) if a != b]
            if mutant:
                assert differences, f"{lane} survived"
                print(f"MUTANT {lane} killed: {len(differences)} differences, first row {differences[0] + 1}",
                      flush=True)
            else:
                assert not differences, (lane, differences[:10])
                print(f"PASS {lane}: {len(expected)} complete results", flush=True)
                result_path = out / f"{lane}.txt"
                result_path.write_bytes(result)
                run([args.node, HERE / "judge.mjs", source, out, result_path])

        judge("hand", hand)
        for lane, before, after in [
            ("inner-max", "quiet < burst", "quiet > burst"),
            ("omit-floor", "if candidate > write { candidate } else { write }", "candidate"),
        ]:
            module = out / f"{lane}.rs"
            module.write_text(hand.read_text().replace(before, after))
            judge(lane, module, mutant=True)

        for lane in ("rust", "llvm"):
            module = out / f"{lane}.rs"
            artifact = out / "solution.ll" if lane == "llvm" else module
            flags = ["--rust-bindings", module] if lane == "llvm" else []
            run([args.pruvc, HERE / "root.pruv", "--manifest", HERE / "pruv.json",
                 "--trust-callers", "--backend", lane, "-o", artifact, *flags])
            if args.show_shape:
                pattern = r"^(?:pub fn |fn |define )[^\n]*announcement_delay[^\n]*\n.*?^}"
                for body in re.finditer(pattern, artifact.read_text(), re.MULTILINE | re.DOTALL):
                    print(body.group(), flush=True)
            link = []
            if lane == "llvm":
                print(f"LLVM link: {llvm_lto.plan(args.rustc, args.clang)}", flush=True)
                link = llvm_lto.bench_link_args(args.clang, artifact, REPO / "pruvc/runtime.c",
                                               rustc=args.rustc)
            judge(lane, module, link=link)


if __name__ == "__main__":
    main()
