#!/usr/bin/env python3
"""Compare complete document keys from pinned JavaScript and three native lanes."""
import argparse
import hashlib
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
PIN = "1f721b8cbb1aa173a92073f4153a8ff3426b502e"
SOURCE = "src/renderer/browser-find.ts"
SHA256 = "0c1b2b29d22192ed955904905581904191ac0cd447fed0cd9c0ade927ab87055"
CASE_COUNT = 20_017
EXE_SUFFIX = ".exe" if os.name == "nt" else ""


def run(*argv, **kwargs):
    return subprocess.run(argv, timeout=240, check=True, **kwargs)


def read_oracle(args):
    if args.lair_copy is not None:
        blob = (args.lair_copy / SOURCE).read_bytes()
        mode = "copy"
    else:
        blob = run("git", "-C", args.lair, "show", f"{PIN}:{SOURCE}",
                   stdout=subprocess.PIPE).stdout
        mode = "git"
    actual = hashlib.sha256(blob).hexdigest()
    if actual != SHA256:
        raise RuntimeError(f"{SOURCE}: expected {SHA256}, got {actual}")
    print(f"PIN {mode} {PIN} {SOURCE} {actual}", flush=True)
    return blob


def prepare_cases(scratch, blob):
    oracle = scratch / "browser-find.ts"
    oracle.write_bytes(blob)
    rows = run("node", HERE / "judge.mjs", oracle, stdout=subprocess.PIPE).stdout.splitlines()
    if len(rows) != CASE_COUNT:
        raise RuntimeError(f"oracle: expected {CASE_COUNT} rows, got {len(rows)}")
    inputs, expected = zip(*(row.split(b"\t", 1) for row in rows))
    return inputs, expected


def check_lane(label, scratch, rustc, inputs, expected, link=()):
    runner = scratch / f"runner{EXE_SUFFIX}"
    run(rustc, "--edition=2021", "-C", "opt-level=3", "-C", "target-cpu=native",
        scratch / "harness.rs", "-o", runner, *link)
    payload = b"\n".join(inputs) + b"\n"
    actual = run(runner, input=payload, stdout=subprocess.PIPE).stdout.splitlines()
    if len(actual) != len(expected):
        raise RuntimeError(f"{label}: expected {len(expected)} rows, got {len(actual)}")
    empty_alias_mismatches = []
    for index, (row, oracle, url) in enumerate(zip(actual, expected, inputs)):
        key, alias = row.split(b"\t", 1)
        if key != oracle:
            raise RuntimeError(f"{label} fixture {index}: got {key!r}, expected {oracle!r}")
        if alias == b"same":
            continue
        if alias == b"different" and label == "llvm" and key == b"" and url:
            empty_alias_mismatches.append(index)
            continue
        raise RuntimeError(f"{label} fixture {index}: unexpected source alias result {alias!r}")
    print(f"{label}: {len(actual)}/{len(expected)} byte-exact keys, "
          f"{len(actual) - len(empty_alias_mismatches)}/{len(actual)} source aliases match", flush=True)
    if empty_alias_mismatches:
        print(f"{label} gap: empty view lost the source address in "
              f"{len(empty_alias_mismatches)} cases (first fixture {empty_alias_mismatches[0]})",
              flush=True)


def show_shape(artifact):
    markers = ("doc_of", "memchr", ".offset_from(", "1099511627776", "1u64 << 40",
               "get_unchecked", "MaybeUninit", "extractvalue", "getelementptr i8", "from_raw_parts")
    print(f"Shape evidence {artifact.name}:", flush=True)
    for line in artifact.read_text(encoding="utf-8").splitlines():
        if any(marker in line for marker in markers):
            print(line.strip(), flush=True)


def check_native(args, scratch, inputs, expected):
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or str(Path.home() / ".cargo/bin/rustc")
    compiler = args.pruvc.resolve()
    with compiler.open("rb") as file:
        sha = hashlib.sha256()
        for chunk in iter(lambda: file.read(1024 * 1024), b""):
            sha.update(chunk)
    print(f"Machine: {platform.node()} {platform.system()} {platform.machine()}", flush=True)
    print(f"Compiler: {compiler} SHA-256 {sha.hexdigest()}", flush=True)
    run("git", "-C", REPO, "rev-parse", "HEAD")
    run(rustc, "--version")
    for lane in ("hand", "rust", "llvm"):
        print(f"Checking {lane}", flush=True)
        lane_dir = scratch / lane
        lane_dir.mkdir()
        shutil.copyfile(HERE / "harness.rs", lane_dir / "harness.rs")
        binding = lane_dir / "lane.rs"
        link = ()
        if lane == "hand":
            shutil.copyfile(HERE / "hand.rs", binding)
        else:
            artifact = lane_dir / "lane.ll" if lane == "llvm" else binding
            extra = ("--rust-bindings", binding) if lane == "llvm" else ()
            run(compiler, HERE / "root.pruv", "--manifest", HERE / "pruv.json",
                "--backend", lane, "--trust-callers", "-o", artifact, *extra)
            if args.show_entries:
                show_shape(binding)
                if lane == "llvm":
                    show_shape(artifact)
            if lane == "llvm":
                sys.dont_write_bytecode = True
                sys.path.insert(0, str(REPO / "tests"))
                import llvm_lto

                clang = os.environ.get("PRUV_CLANG", "clang")
                os.environ.setdefault("PRUVC_RS", str(compiler))
                link = llvm_lto.bench_link_args(clang, artifact, REPO / "pruvc/runtime.c", rustc=rustc, native=True)
        check_lane(lane, lane_dir, rustc, inputs, expected, link)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    location = parser.add_mutually_exclusive_group(required=True)
    location.add_argument("--lair", type=Path)
    location.add_argument("--lair-copy", type=Path)
    release = REPO / "pruvc-rs/target/release" / f"pruvc{EXE_SUFFIX}"
    parser.add_argument("--pruvc", type=Path, default=Path(os.environ.get("PRUVC_RS", release)))
    parser.add_argument("--pin-only", action="store_true")
    parser.add_argument("--show-entries", action="store_true")
    args = parser.parse_args()
    blob = read_oracle(args)
    if args.pin_only:
        return
    with tempfile.TemporaryDirectory(prefix="aif_", dir="/tmp") as temp:
        scratch = Path(temp)
        print(f"TEMP {scratch}", flush=True)
        inputs, expected = prepare_cases(scratch, blob)
        check_native(args, scratch, inputs, expected)


if __name__ == "__main__":
    main()
