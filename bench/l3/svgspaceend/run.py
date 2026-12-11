#!/usr/bin/env python3
"""Compare native cursor calls with the pinned SVG parser and regex."""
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
    "src/desktop/theme/icon-import.ts": "b14d16c235a2919e68611b8352f21276001ab7e5f9aac20996038ee16b9dcb71",
    "src/logic/icon-pack.ts": "59c1c4f53e22d39ac7422d2a501f9d684c9e3fea012db46c003f2712e1109d60",
    "src/shared/theme-catalog.ts": "60dc9b6b3fa87ece0e2ec1b1c0d0ed7e88b15deb81a42894e2649e35a7e5afcc",
    "src/shared/conversation-color.ts": "ae542a8aa8a2c6d506db5acc18bb1bfe92426cbb40b7d67b57002af3bd5048d4",
    "src/shared/icon-names.ts": "34fd2830cc2630b582646cfd1976ed6e68aaeaae0eed99e7daa15418c422488d",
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
    pattern = (r"^define[^\n]*(?:space_end|is_svg_space)[^\n]*\{\n.*?^}"
               if lane == "llvm" else
               r"^(?:pub )?fn (?:space_end|is_svg_space)\w*\([^\n]*\n.*?^}")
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

    with tempfile.TemporaryDirectory(prefix="lmap_aji_") as temp:
        out = Path(temp)
        print(f"TEMP {out}", flush=True)
        pin(args, out)
        judge = [args.node, HERE / "judge.mjs", out]
        cases = json.loads(capture([*judge, "cases"]))
        rows = cases.pop("rows")
        trace_count = cases["traceCount"]
        print(f"Fixtures: {cases}", flush=True)
        if args.oracle_only:
            return
        payload = "".join(f"{input_row}\n" for input_row, _ in rows).encode("ascii")
        expected = [answer for _, answer in rows]
        replay = out / "replay.json"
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
            got = capture([runner], input=payload).decode("ascii").splitlines()
            if len(got) != len(expected):
                raise ValueError(f"{lane}: expected {len(expected)} answers, got {len(got)}")
            for index, (actual, want) in enumerate(zip(got, expected)):
                if actual != want:
                    raise ValueError(f"{lane}: row {index}: expected {want}, got {actual}")
            replay.write_text(json.dumps([(row[0], answer)
                                          for row, answer in zip(rows[-trace_count:], got[-trace_count:])]))
            print(f"{lane}: {len(got)} cursor and spacing results, "
                  + capture([*judge, "replay", replay]).decode().strip(), flush=True)


if __name__ == "__main__":
    main()
