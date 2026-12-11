#!/usr/bin/env python3
"""Judge attention-panel arrow navigation against the pinned JS handler."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import random
import re
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / "tests"))
from llvm_lto import bench_link_args  # noqa: E402

PIN = "1f721b8cbb1aa173a92073f4153a8ff3426b502e"
SOURCE = "src/renderer/attention.ts"
DIGEST = "1b6a78dabe9e255f256687b99f66e59dd6c4c1b9d54081fa5376e0817b053c0b"
SEED = 26402
QUERIED = "body active query"

FIXED = [
    ("down from body", "down 0 body 3 -", QUERIED + " prevent focus:row-0"),
    ("up from body", "up 0 body 3 -", QUERIED + " prevent focus:row-2"),
    ("down interior", "down 0 row 3 1", QUERIED + " prevent focus:row-2"),
    ("up interior", "up 0 row 3 1", QUERIED + " prevent focus:row-0"),
    ("down endpoint", "down 0 row 3 2", QUERIED + " prevent focus:row-2"),
    ("up endpoint", "up 0 row 3 0", QUERIED + " prevent focus:row-0"),
    ("single row", "down 0 row 1 0", QUERIED + " prevent focus:row-0"),
    ("empty", "up 0 body 0 -", QUERIED),
    ("alt", "down 1 body 3 -", ""),
    ("ctrl", "down 2 body 3 -", ""),
    ("meta", "down 4 body 3 -", ""),
    ("shift", "up 8 body 3 -", ""),
    ("unrelated key", "other 0 body 3 -", ""),
    ("non-element", "down 0 alien 3 -", "body active"),
    ("contained non-row", "down 0 plain 3 -", "body active"),
    ("detached attention-open", "up 0 detached 3 -", "body active"),
]


def run(command, *, payload=None, cwd=None):
    result = subprocess.run(command, input=payload, capture_output=True, text=True,
                            cwd=cwd, timeout=240)
    if result.returncode:
        raise RuntimeError(f"{command}: exit {result.returncode}\n{result.stdout}{result.stderr}")
    return result.stdout


def corpus(seed, size):
    fixtures = [{"label": label, "input": case, "expected": expected}
                for label, case, expected in FIXED]
    rng = random.Random(seed)
    for i in range(size):
        count = rng.randrange(65)
        key = rng.choice(("down", "up", "other"))
        modifiers = 0 if i % 3 else rng.randrange(16)
        active = rng.choice(("body", "row", "alien", "plain", "detached"))
        if not count and active == "row":
            active = "body"
        position = str(rng.randrange(count)) if active == "row" else "-"
        fixtures.append({"label": f"seeded {i}", "input": f"{key} {modifiers} {active} {count} {position}"})
    return fixtures


def build(lane, out, args):
    flags = []
    if lane == "hand":
        module = HERE / "hand.rs"
    else:
        module = out / f"{lane}.rs"
        artifact = out / "solution.ll" if lane == "llvm" else module
        command = [args.pruvc, HERE / "root.pruv", "--manifest", HERE / "pruv.json",
                   "--backend", lane, "--trust-callers", "-o", artifact]
        if lane == "llvm":
            command += ["--rust-bindings", module]
        run(command, cwd=out)
        if args.show_shape:
            for path in ([module, artifact] if lane == "llvm" else [module]):
                pattern = r"(?ms)^(?:pub fn |fn |define )[^\n]*?(?:should_observe|destination)[^\n]*\{\n.*?^\}"
                for function in re.findall(pattern, path.read_text()):
                    print(f"{path.name}:\n{function}", flush=True)
        if lane == "llvm":
            flags = bench_link_args(args.clang, artifact, REPO / "pruvc/runtime.c", rustc=args.rustc)
    driver = out / f"{lane}_driver.rs"
    driver.write_text((HERE / "harness.rs").read_text().replace("@MODULE@", str(module)))
    exe = out / lane
    run([args.rustc, "--edition=2021", "-O", driver, "-o", exe, *flags], cwd=out)
    return exe


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    oracle = parser.add_mutually_exclusive_group(required=True)
    oracle.add_argument("--lair", type=Path)
    oracle.add_argument("--lair-copy", type=Path)
    parser.add_argument("--pin-only", action="store_true")
    parser.add_argument("--show-shape", action="store_true")
    parser.add_argument("--seed", type=int, default=SEED)
    parser.add_argument("--random", type=int, default=20_000)
    parser.add_argument("--lane", choices=("js", "hand", "rust", "llvm"), action="append")
    parser.add_argument("--pruvc", default=REPO / "pruvc-rs/target/release/pruvc")
    parser.add_argument("--rustc", default=os.environ.get("RUSTC", "rustc"))
    parser.add_argument("--clang", default=os.environ.get("CLANG", "clang"))
    parser.add_argument("--node", default=os.environ.get("NODE", "node"))
    args = parser.parse_args()

    blob = ((args.lair_copy / SOURCE).read_bytes() if args.lair_copy else
            subprocess.check_output(["git", "-C", args.lair, "show", f"{PIN}:{SOURCE}"]))
    digest = hashlib.sha256(blob).hexdigest()
    if digest != DIGEST:
        parser.error(f"{SOURCE}: expected {DIGEST}, got {digest}")
    print(f"PIN {'copy' if args.lair_copy else 'git'} {PIN} {SOURCE} {digest}", flush=True)
    if args.pin_only:
        return
    if args.random < 0:
        parser.error("--random cannot be negative")

    cases = corpus(args.seed, args.random)
    payload = "".join(case["input"] + "\n" for case in cases)
    with tempfile.TemporaryDirectory(prefix="aht_", dir="/tmp") as temporary:
        print(f"TEMP {temporary}", flush=True)
        out = Path(temporary)
        source = out / "attention.ts"
        source.write_bytes(blob)
        result = json.loads(run([args.node, HERE / "judge.mjs", source], payload=json.dumps(cases)))
        expected = result["traces"]
        if len(expected) != len(cases):
            raise AssertionError("JS oracle omitted cases")
        digest = hashlib.sha256((payload + repr(expected)).encode("ascii")).hexdigest()
        print(f"js: {len(FIXED)} fixed + {args.random} seeded, seed {args.seed}, corpus SHA-256 {digest}",
              flush=True)
        for name, witness in result["killed"]:
            print(f"mutant killed: {name} ({witness})", flush=True)
        failures = []
        for lane in args.lane or ("hand", "rust", "llvm"):
            if lane == "js":
                continue
            try:
                received = run([build(lane, out, args)], payload=payload).splitlines()
                if len(received) != len(expected):
                    raise AssertionError(f"expected {len(expected)} traces, got {len(received)}")
                for case, want, got in zip(cases, expected, received):
                    if got != want:
                        raise AssertionError(f"{case}: expected {want!r}, got {got!r}")
                print(f"{lane}: {len(expected)} exact observation/effect traces, 0 differences", flush=True)
            except (RuntimeError, AssertionError) as error:
                print(f"{lane}: {error}", flush=True)
                failures.append(lane)
        if failures:
            raise SystemExit(f"Failed lanes: {', '.join(failures)}")


if __name__ == "__main__":
    main()
