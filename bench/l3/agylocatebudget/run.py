#!/usr/bin/env python3
"""Compare the scalar deadline budget and pinned worker-prefix outcomes."""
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

PIN = "a72d4253d93aaa32c1b320870041bf4ed9f6e91c"
SOURCES = {
    "src/backend/agy-worker.ts": "00c609413924144e719c2bfc8c4b79e3a9aec2fc1da0b68fe5686a78bd32732d",
    "src/backend/engine-locate.ts": "822c3818f677927d96a1b9b6e4c1da063311ec3950f7699e5edfec0757c3645d",
    "src/backend/engine-contract.ts": "4eab5548e7875ef6942227f0f9af3b5432580e453691a96b65c76ab20de9bf37",
}


def capture(command, **kwargs):
    return subprocess.run(command, check=True, timeout=240, stdout=subprocess.PIPE, **kwargs).stdout


def pin(args, out):
    for name, expected in SOURCES.items():
        if args.lair_copy:
            blob = (args.lair_copy / name).read_bytes()
        else:
            blob = capture(["git", "-C", args.lair, "show", f"{PIN}:{name}"])
        found = hashlib.sha256(blob).hexdigest()
        if found != expected:
            raise ValueError(f"{name}: expected {expected}, got {found}")
        target = out / name
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(blob)
        print(f"PIN {'copy' if args.lair_copy else 'git'} {PIN} {name} {found}", flush=True)


def show_entries(lane, artifact):
    pattern = (r"^define[^\n]*locate_budget[^\n]*\{\n.*?^}"
               if lane == "llvm" else
               r"^(?:pub )?fn locate_budget\w*\([^\n]*\n.*?^}")
    matches = re.findall(pattern, artifact.read_text(), re.M | re.S)
    if not matches:
        raise ValueError(f"Missing {lane} shape evidence")
    print("\n".join(matches), flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--lair", type=Path)
    source.add_argument("--lair-copy", type=Path)
    parser.add_argument("--node", default=os.environ.get("NODE", "node"))
    parser.add_argument("--rustc", default=os.environ.get("RUSTC", "rustc"))
    parser.add_argument("--clang", default=os.environ.get("PRUV_CLANG", "clang"))
    parser.add_argument("--pruvc", default=REPO / "pruvc-rs/target/release/pruvc")
    parser.add_argument("--oracle-only", action="store_true")
    parser.add_argument("--show-entries", action="store_true")
    args = parser.parse_args()

    with tempfile.TemporaryDirectory(prefix="lmap_ajj_") as temp:
        out = Path(temp)
        print(f"TEMP {out}", flush=True)
        pin(args, out)
        judge = [args.node, HERE / "judge.mjs", out]
        cases = json.loads(capture([*judge, "cases"]))
        rows = cases.pop("rows")
        print(f"Fixtures: {cases}", flush=True)
        if args.oracle_only:
            return
        payload = "".join(f"{input_row}\n" for input_row, _ in rows).encode("ascii")
        expected = [str(answer) for _, answer in rows]
        replay = out / "replay.txt"
        for lane in ("hand", "rust", "llvm"):
            binding = out / f"{lane}.rs"
            flags = []
            link = []
            if lane != "hand":
                flags = ["--cfg", "generated"]
                artifact = out / "solution.ll" if lane == "llvm" else binding
                options = ["--rust-bindings", binding] if lane == "llvm" else []
                subprocess.run([args.pruvc, HERE / "root.pruv", "--manifest", HERE / "pruv.json",
                                "--backend", lane, "-o", artifact, *options], check=True, timeout=240)
                if args.show_entries:
                    show_entries(lane, artifact)
                if lane == "llvm":
                    link = llvm_lto.bench_link_args(args.clang, artifact, REPO / "pruvc/runtime.c",
                                                   rustc=args.rustc)
            runner = out / f"{lane}_runner"
            subprocess.run([args.rustc, "--edition=2021", "-O", *flags, HERE / "harness.rs",
                            "-o", runner, *link], check=True, timeout=240,
                           env={**os.environ, "PIECE_BINDING": str(binding)})
            replay.write_bytes(capture([runner], input=payload))
            got = replay.read_text().splitlines()
            if len(got) != len(expected):
                raise ValueError(f"{lane}: expected {len(expected)} answers, got {len(got)}")
            for index, (actual, want) in enumerate(zip(got, expected)):
                if actual != want:
                    raise ValueError(f"{lane}: row {index}: expected {want}, got {actual}")
            print(f"{lane}: {len(got)} signed budgets, "
                  + capture([*judge, "replay", replay]).decode().strip(), flush=True)


if __name__ == "__main__":
    main()
