#!/usr/bin/env python3
"""Judge relay cadence against the pinned successful relayTick expression."""

import argparse
import hashlib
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
SOURCE = "src/renderer/browser-panel.ts"
SHA256 = "2226b10f63b35ba5badced09d53bba136e3ae816622769869493161701d329a5"
SEED = 0x41494401
DATE_LIMIT = 8_640_000_000_000_000
MAX_COUNT = 2**53 - 1
LANES = ("hand", "rust", "llvm")


def run(command, *, payload=None, cwd=None):
    result = subprocess.run(command, input=payload, text=True, capture_output=True, cwd=cwd, timeout=240)
    if result.returncode:
        raise RuntimeError(f"{command}: {result.stdout}{result.stderr}")
    return result.stdout


def fixed_cases():
    cases = [
        (f"age {age}", 0, 0, 50_000 + age, 50_000, expected)
        for age, expected in ((-1, 40), (1999, 40), (2000, 150), (2001, 150))
    ]
    cases += [
        (f"count {same}", 0, same, 50_000, 0, expected)
        for same, expected in enumerate((100, 200, 400, 800, 1000, 1000), 1)
    ]
    cases += [
        ("large count 1025", 0, 1025, 0, 0, 1000),
        ("max safe count", 0, MAX_COUNT, 0, 0, 1000),
        ("positive age across Date endpoints", 0, 0, DATE_LIMIT, -DATE_LIMIT, 150),
        ("negative age across Date endpoints", 0, 0, -DATE_LIMIT, DATE_LIMIT, 40),
    ]
    return cases + [(f"fast over {label}", 1, same, now, start, 30)
                    for label, _, same, now, start, _ in cases]


def seeded_cases():
    rng = random.Random(SEED)
    for index in range(20_000):
        input_at = rng.randrange(-DATE_LIMIT, DATE_LIMIT + 1)
        age = rng.choice((-1, 1999, 2000, 2001, rng.randrange(-10_000, 10_001)))
        now = min(DATE_LIMIT, max(-DATE_LIMIT, input_at + age))
        if index % 17 == 0:
            now = rng.randrange(-DATE_LIMIT, DATE_LIMIT + 1)
        same = rng.choice((0, 0, rng.randrange(1, 7), 1025, rng.randrange(1, MAX_COUNT + 1)))
        yield rng.randrange(2), same, now, input_at


def encode(rows):
    return "".join(" ".join(map(str, row)) + "\n" for row in rows)


def build(args, out, lane):
    flags = []
    module = HERE / "hand.rs"
    if lane != "hand":
        module = out / f"{lane}.rs"
        artifact = out / "solution.ll" if lane == "llvm" else module
        cmd = [args.pruvc, HERE / "root.pruv", "--manifest", HERE / "pruv.json",
               "--backend", lane, "--trust-callers", "-o", artifact]
        if lane == "llvm":
            cmd += ["--rust-bindings", module]
        run(cmd, cwd=out)
        if args.show_shape:
            for path in (artifact, module) if lane == "llvm" else (module,):
                entries = re.findall(
                    r"(?m)^(?:pub fn |fn |define )[^\n]*relay_delay[^\n]*\n(?:[^\n]*\n)*?^}",
                    path.read_text(),
                )
                print(f"shape {path.name}:\n" + "\n".join(entries), flush=True)
        if lane == "llvm":
            flags = bench_link_args("clang", artifact, REPO / "pruvc/runtime.c", rustc="rustc")
    driver = out / f"{lane}_driver.rs"
    driver.write_text((HERE / "harness.rs").read_text().replace("@MODULE@", str(module)))
    exe = out / lane
    run(["rustc", "--edition=2021", "-O", driver, "-o", exe, *flags], cwd=out)
    return exe


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    oracle = parser.add_mutually_exclusive_group(required=True)
    oracle.add_argument("--lair", type=Path)
    oracle.add_argument("--lair-copy", type=Path)
    parser.add_argument("--pin-only", action="store_true")
    parser.add_argument("--show-shape", action="store_true")
    parser.add_argument("--pruvc", type=Path, default=REPO / "pruvc-rs/target/release/pruvc")
    args = parser.parse_args()

    blob = ((args.lair_copy / SOURCE).read_bytes() if args.lair_copy else
            subprocess.check_output(["git", "-C", args.lair, "show", f"{PIN}:{SOURCE}"]))
    digest = hashlib.sha256(blob).hexdigest()
    if digest != SHA256:
        parser.error(f"{SOURCE}: expected {SHA256}, got {digest}")
    print(f"PIN {'copy' if args.lair_copy else 'git'} {PIN} {SOURCE} {digest}", flush=True)
    if args.pin_only:
        return

    with tempfile.TemporaryDirectory(dir="/tmp", prefix="aid_") as path:
        print(f"TEMP {path}", flush=True)
        out = Path(path)
        source = out / "oracle.js"
        lines = blob.splitlines(keepends=True)
        source.write_bytes(b"".join(lines[2208:2214] + lines[2348:2349]))
        fixed = fixed_cases()
        fixed_payload = encode(case[1:-1] for case in fixed)
        payload = fixed_payload + encode(seeded_cases())
        js = ["node", HERE / "judge.mjs", source]
        expected = run(js, payload=payload).splitlines()
        if len(expected) != len(fixed) + 20_000:
            raise AssertionError(f"unexpected oracle count: {len(expected)}")
        for (label, *_, want), got in zip(fixed, expected):
            if str(want) != got:
                raise AssertionError(f"{label}: expected {want}, oracle returned {got}")
        print(f"JS: {len(fixed)} fixed + 20000 seeded, seed {SEED:#x}, corpus SHA-256 "
              f"{hashlib.sha256((payload + chr(10).join(expected)).encode()).hexdigest()}", flush=True)
        for mutant in ("priority", "boundary", "doubled", "uncapped"):
            actual = run([*js, mutant], payload=fixed_payload).splitlines()
            witness = next((case[0] for case, want, got in zip(fixed, expected, actual) if want != got), None)
            if witness is None:
                raise AssertionError(f"surviving mutant: {mutant}")
            print(f"mutant killed: {mutant} ({witness})", flush=True)
        for lane in LANES:
            exe = build(args, out, lane)
            actual = run([exe], payload=payload).splitlines()
            if len(actual) != len(expected):
                raise AssertionError(f"{lane}: expected {len(expected)} results, got {len(actual)}")
            for number, (want, got) in enumerate(zip(expected, actual)):
                if want != got:
                    raise AssertionError(f"{lane} case {number}: expected {want}, got {got}")
            print(f"{lane}: {len(actual)} complete delays, 0 differences", flush=True)


if __name__ == "__main__":
    main()
