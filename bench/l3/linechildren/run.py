#!/usr/bin/env python3
"""Judge live child reconciliation against the pinned paintLineRows statements."""

import argparse
import hashlib
import json
from pathlib import Path
import random
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
PIN = "1f721b8cbb1aa173a92073f4153a8ff3426b502e"
SOURCE = "src/renderer/browser-line-rows.ts"
SHA256 = "43266b860b2366b0a69fdd047046b1de6b47fdd78d9daa3204e6c72b6d468599"
SEED = 0x41494301

# Expected complete results anchor the independent model as well as the two hosts.
FIXED = [
    ("empty", "|-|0|", "|-|1|H1"),
    ("unchanged", "0 1|1|1|0 1", "0 1|1|0|H0"),
    ("append", "0 1|1|0|0 1 2", "0 1 2|1|0|M2 >-;H0"),
    ("prepend", "0 1|0|0|2 0 1", "2 0 1|0|0|M2 >0;H0"),
    ("middle move", "0 1 2 3|3|0|0 2 1 3", "0 2 1 3|3|0|M2 >1;H0"),
    ("reverse", "0 1 2|2|0|2 1 0", "2 1 0|-|0|M2 >0;M1 >0;H0"),
    ("shorter", "0 1 2 3|0|0|0 2", "0 2|0|0|M2 >1;C;R3;R1;H0"),
    ("disjoint", "0 1|0|0|2 3", "2 3|-|0|M2 >0;M3 >0;C;R1;R0;H0"),
    ("all removed", "0 1|1|0|", "|-|1|C;R1;R0;H1"),
]


def run(command, payload=None):
    return subprocess.run(command, input=payload, text=True, capture_output=True, timeout=120)


def checked(command, payload=None):
    result = run(command, payload)
    if result.returncode:
        raise RuntimeError(f"{command}: {result.stdout}{result.stderr}")
    return result.stdout


def corpus():
    rng = random.Random(SEED)
    rows = [row for _, row, _ in FIXED]
    for _ in range(20_000):
        old = rng.sample(range(32), rng.randrange(21))
        shared = rng.sample(old, rng.randrange(len(old) + 1))
        new = set(range(32)) - set(old)
        desired = shared + rng.sample(sorted(new), rng.randrange(min(len(new), 10) + 1))
        rng.shuffle(desired)
        focus = rng.choice([*old, "-"])
        rows.append("|".join((" ".join(map(str, old)), str(focus), str(rng.randrange(2)),
                              " ".join(map(str, desired)))))
    return rows


def repros(compiler, temporary):
    probes = {
        "desired_slice": "type_argument",
        "live_lookup": "foreign_signature",
        "live_mutation": "foreign_signature",
    }
    for name, code in probes.items():
        for backend in ("rust", "llvm"):
            output = temporary / f"{name}.{backend}"
            result = run([compiler, HERE / "repro" / f"{name}.pruv", "--backend", backend,
                          "-o", output])
            diagnostics = [json.loads(line) for line in (result.stdout + result.stderr).splitlines()
                           if line.startswith("{")]
            matching = [entry for entry in diagnostics
                        if entry["stage"] == "type" and entry["code"] == code]
            if result.returncode == 0 or not matching:
                raise AssertionError(f"{backend} {name}: expected {code}\n{result.stdout}{result.stderr}")
            entry = matching[0]
            print(f"repro {backend} {name}: type/{entry['code']} — {entry['message']}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    oracle = parser.add_mutually_exclusive_group(required=True)
    oracle.add_argument("--lair", type=Path)
    oracle.add_argument("--lair-copy", type=Path)
    parser.add_argument("--pin-only", action="store_true")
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

    with tempfile.TemporaryDirectory(dir="/tmp", prefix="aic_") as path:
        print(f"TEMP {path}", flush=True)
        temporary = Path(path)
        source = temporary / "oracle.js"
        source.write_bytes(b"".join(blob.splitlines(keepends=True)[334:338]))
        hand = temporary / "hand"
        checked(["rustc", "--edition=2021", "-D", "warnings", "-O", HERE / "harness.rs", "-o", hand])
        js = ["node", HERE / "judge.mjs", source]
        rows = corpus()
        payload = "\n".join(rows) + "\n"
        expected = checked(js, payload).splitlines()
        if len(expected) != len(rows):
            raise AssertionError(f"JS produced {len(expected)} of {len(rows)} results")
        for (label, _, explicit), original in zip(FIXED, expected):
            if explicit != original:
                raise AssertionError(f"{label}: expected {explicit}, oracle returned {original}")
        actual = checked([hand], payload).splitlines()
        if len(actual) != len(expected):
            raise AssertionError(f"hand produced {len(actual)} of {len(expected)} results")
        for index, (want, got) in enumerate(zip(expected, actual)):
            if want != got:
                raise AssertionError(f"case {index} ({rows[index]}): expected {want}, got {got}")
        print(f"hand vs JS: {len(FIXED)} fixed + 20000 seeded, seed {SEED:#x}, 0 differences", flush=True)
        print("corpus SHA-256", hashlib.sha256((payload + "\n".join(expected)).encode()).hexdigest(), flush=True)
        fixed_input = "\n".join(rows[:len(FIXED)]) + "\n"
        for mutant in ("unconditional", "snapshot", "closeEach", "trimFront", "wrongHidden"):
            actual = checked([*js, mutant], fixed_input).splitlines()
            witness = next((label for (label, _, want), got in zip(FIXED, actual) if want != got), None)
            if witness is None:
                raise AssertionError(f"surviving mutant: {mutant}")
            print(f"mutant killed: {mutant} ({witness})", flush=True)
        repros(args.pruvc, temporary)


if __name__ == "__main__":
    main()
