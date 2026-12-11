#!/usr/bin/env python3
"""Compare the pinned Lair declaration and release Rust host lanes."""
import argparse
import hashlib
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto

PIN = "1f721b8cbb1aa173a92073f4153a8ff3426b502e"
SOURCE = "src/renderer/guest-request.ts"
SHA256 = "446d2fe89c332f1990d872c8db4b81aad3f70a088e4ea6bd4d7c19aa69806bfa"
CASES = 20022


def run(*argv, **kwargs):
    return subprocess.run(argv, check=True, timeout=240, **kwargs)


def compare(scratch, lane, payload, expected, link=()):
    exe = scratch / "runner"
    run("rustc", "--edition=2021", "-O", scratch / "harness.rs", "-o", exe, *link)
    rows = run(exe, input=payload, stdout=subprocess.PIPE).stdout.splitlines()
    if len(rows) != len(expected):
        raise RuntimeError(f"{lane}: expected {len(expected)} outputs, got {len(rows)}")
    for index, (actual, want) in enumerate(zip(rows, expected)):
        if actual != want:
            raise RuntimeError(f"{lane} row {index}: expected {want!r}, got {actual!r}")
    print(f"{lane}: {len(rows)} complete results agree", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--lair", type=Path)
    source.add_argument("--lair-copy", type=Path)
    parser.add_argument("--pruvc", default=REPO / "pruvc-rs/target/release/pruvc")
    parser.add_argument("--pin-only", action="store_true")
    args = parser.parse_args()
    blob = ((args.lair_copy / SOURCE).read_bytes() if args.lair_copy else
            run("git", "-C", args.lair, "show", f"{PIN}:{SOURCE}", stdout=subprocess.PIPE).stdout)
    actual = hashlib.sha256(blob).hexdigest()
    if actual != SHA256:
        raise RuntimeError(f"{SOURCE}: expected {SHA256}, got {actual}")
    print(f"PIN {'copy' if args.lair_copy else 'git'} {PIN} {SOURCE} {actual}", flush=True)
    if args.pin_only:
        return 0
    failed = False
    with tempfile.TemporaryDirectory(prefix="ahx_", dir="/tmp") as temp:
        scratch = Path(temp)
        print(f"TEMP {scratch}", flush=True)
        oracle = scratch / "oracle.ts"
        oracle.write_bytes(blob)
        rows = run("node", HERE / "judge.mjs", oracle, stdout=subprocess.PIPE).stdout.splitlines()
        if len(rows) != CASES:
            raise RuntimeError(f"expected {CASES} judge cases, got {len(rows)}")
        inputs, expected = zip(*(row.split(b"\t", 1) for row in rows))
        payload = b"\n".join(inputs) + b"\n"
        shutil.copyfile(HERE / "harness.rs", scratch / "harness.rs")
        binding = scratch / "lane.rs"
        shutil.copyfile(HERE / "hand.rs", binding)
        compare(scratch, "hand", payload, expected)
        for backend in ("rust", "llvm"):
            artifact = scratch / "lane.ll" if backend == "llvm" else binding
            extra = ("--rust-bindings", binding) if backend == "llvm" else ()
            result = subprocess.run(
                [args.pruvc, HERE / "root.pruv", "--manifest", HERE / "pruv.json",
                 "--trust-callers", "--backend", backend, "-o", artifact, *extra],
                capture_output=True, text=True, timeout=240,
            )
            if result.returncode:
                print(f"{backend} rejected:\n{result.stdout}{result.stderr}", flush=True)
                failed = True
                continue
            print(f"{backend} generated shape:", flush=True)
            shape = binding.read_text()
            if backend == "llvm":
                shape += "\n" + artifact.read_text()
            for line in shape.splitlines():
                if any(word in line for word in (
                    "fn guest_local_channel", "1099511627776", "1u64 << 40",
                    "memcmp", "b\"door:device.\"","remote:pick", "icmp eq i64",
                    "icmp uge i64", "eqr.", "str_eq", "||",
                )):
                    print(line.strip(), flush=True)
            link = (llvm_lto.bench_link_args("clang", artifact, REPO / "pruvc/runtime.c",
                                            rustc="rustc") if backend == "llvm" else ())
            compare(scratch, backend, payload, expected, link)
    return 2 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
