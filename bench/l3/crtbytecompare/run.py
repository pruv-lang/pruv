#!/usr/bin/env python3
"""Check the pinned lsd_memcmp against the hand and verified release backends."""

import argparse
import ctypes
import hashlib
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
SOURCE = "src/native/secure-desktop/common.c"
DIGEST = "eee1d8e68f065ebaaf163d9edf94545ff45030c0158206f5d68291f3ca780aaf"
SEED = 26401

FIXED = [
    ("empty", b"", b"", 0, 0),
    ("zero count", b"a", b"z", 0, 0),
    ("equal prefix", b"abc", b"abcde", 3, 0),
    ("outside prefix", b"abc", b"abz", 2, 0),
    ("early mismatch", b"az", b"cz", 2, -2),
    ("late mismatch", b"abz", b"abc", 3, 23),
    ("minus 255", bytes([0, 255]), bytes([255, 0]), 2, -255),
    ("plus 255", bytes([255, 0]), bytes([0, 255]), 2, 255),
    ("separate equal buffers", b"\x00\xff\x7f", b"\x00\xff\x7f", 3, 0),
]


def run(command, *, payload=None, cwd=None):
    result = subprocess.run(command, input=payload, capture_output=True, text=True,
                            cwd=cwd, timeout=240)
    if result.returncode:
        raise RuntimeError(f"{command}: exit {result.returncode}\n{result.stdout}{result.stderr}")
    return result.stdout


def c_oracle(blob, out, cc):
    match = re.search(rb"(?m)^int lsd_memcmp\(const void \*a, const void \*b, SIZE_T n\) \{\n"
                      rb"(?s:.*?)^\}", blob)
    if not match:
        raise ValueError("pinned lsd_memcmp definition not found")
    source = out / "oracle.c"
    source.write_bytes(b"#include <stddef.h>\n#include <stdint.h>\n"
                       b"typedef uint8_t BYTE;\ntypedef size_t SIZE_T;\n" + match[0] + b"\n")
    library = out / "oracle.so"
    run([cc, "-std=c11", "-Wall", "-Wextra", "-Werror", "-O2", "-fPIC", "-shared", source,
         "-o", library])
    compare = ctypes.CDLL(str(library)).lsd_memcmp
    compare.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_size_t]
    compare.restype = ctypes.c_int

    def call(left, right, count):
        # Separate allocations even when the byte strings have equal contents.
        return compare(ctypes.create_string_buffer(left), ctypes.create_string_buffer(right), count)

    return call


def corpus(seed, size):
    cases = [(name, left, right, count) for name, left, right, count, _ in FIXED]
    rng = random.Random(seed)
    for i in range(size):
        prefix = bytes(rng.randrange(256) for _ in range(rng.randrange(65)))
        left = bytearray(prefix)
        right = bytearray(prefix)
        if prefix and i % 4:
            pos = rng.randrange(len(prefix)) if i % 4 == 1 else (0 if i % 4 == 2 else len(prefix) - 1)
            right[pos] = (left[pos] + rng.randrange(1, 256)) % 256
        left.extend(rng.randrange(256) for _ in range(rng.randrange(9)))
        right.extend(rng.randrange(256) for _ in range(rng.randrange(9)))
        cases.append((f"seeded {i}", bytes(left), bytes(right), len(prefix)))
    return cases


def check_mutants():
    def deltas(left, right, count):
        return [a - b for a, b in zip(left[:count], right[:count]) if a != b]

    def signed(x):
        return x if x < 128 else x - 256

    mutants = {
        "sign normalization": lambda a, b, n: next((1 if d > 0 else -1 for d in deltas(a, b, n)), 0),
        "signed bytes": lambda a, b, n: next((signed(x) - signed(y)
                                              for x, y in zip(a[:n], b[:n]) if x != y), 0),
        "wrong scan limit": lambda a, b, n: next(iter(deltas(a, b, min(len(a), len(b)))), 0),
        "last mismatch": lambda a, b, n: next(iter(reversed(deltas(a, b, n))), 0),
    }
    for name, mutant in mutants.items():
        witness = next((label for label, a, b, n, expected in FIXED
                        if mutant(a, b, n) != expected), None)
        if witness is None:
            raise AssertionError(f"surviving mutant: {name}")
        print(f"mutant killed: {name} ({witness})", flush=True)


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
                pattern = r"(?ms)^(?:pub fn |fn |define )[^\n]*?(?:compare)[^\n]*\{\n.*?^\}"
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
    parser.add_argument("--lane", choices=("c", "hand", "rust", "llvm"), action="append")
    parser.add_argument("--pruvc", default=REPO / "pruvc-rs/target/release/pruvc")
    parser.add_argument("--rustc", default=os.environ.get("RUSTC", "rustc"))
    parser.add_argument("--clang", default=os.environ.get("CLANG", "clang"))
    parser.add_argument("--cc", default=os.environ.get("CC", "cc"))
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
    payload = "".join(f"{a.hex() or '-'} {b.hex() or '-'} {n}\n" for _, a, b, n in cases)
    with tempfile.TemporaryDirectory(prefix="ahs_", dir="/tmp") as temporary:
        print(f"TEMP {temporary}", flush=True)
        out = Path(temporary)
        oracle = c_oracle(blob, out, args.cc)
        expected = [oracle(a, b, n) for _, a, b, n in cases]
        if expected[:len(FIXED)] != [row[-1] for row in FIXED]:
            raise AssertionError("pinned C results do not match fixed expectations")
        corpus_hash = hashlib.sha256((payload + repr(expected)).encode("ascii")).hexdigest()
        print(f"c: {len(FIXED)} fixed + {args.random} seeded, seed {args.seed}, corpus SHA-256 {corpus_hash}",
              flush=True)
        check_mutants()
        failures = []
        for lane in args.lane or ("hand", "rust", "llvm"):
            if lane == "c":
                continue
            try:
                received = [int(line) for line in
                            run([build(lane, out, args)], payload=payload).splitlines()]
                if len(received) != len(expected):
                    raise AssertionError(f"expected {len(expected)} results, got {len(received)}")
                for case, want, got in zip(cases, expected, received):
                    if got != want:
                        raise AssertionError(f"{case}: expected {want}, got {got}")
                print(f"{lane}: {len(expected)} exact signed comparisons, 0 differences", flush=True)
            except (RuntimeError, AssertionError) as error:
                print(f"{lane}: {error}", flush=True)
                failures.append(lane)
        if failures:
            raise SystemExit(f"Failed lanes: {', '.join(failures)}")


if __name__ == "__main__":
    main()
