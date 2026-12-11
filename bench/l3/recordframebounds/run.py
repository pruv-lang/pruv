#!/usr/bin/env python3
"""Compare the full pinned oracle with the hand and verified release lanes."""
import argparse
import hashlib
import os
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto  # noqa: E402

PIN = "1f721b8cbb1aa173a92073f4153a8ff3426b502e"
SOURCE = "src/desktop/record-window-frame.ts"
DIGEST = "a26567446fac82f2d212e03b13f324e4d95ebf34c4b81682d1a6d691a1bff7fd"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    oracle = parser.add_mutually_exclusive_group(required=True)
    oracle.add_argument("--lair", type=Path)
    oracle.add_argument("--lair-copy", type=Path)
    parser.add_argument("--show-entries", action="store_true")
    parser.add_argument("--pin-only", action="store_true")
    parser.add_argument("--pruvc", default=REPO / "pruvc-rs/target/release/pruvc")
    parser.add_argument("--rustc", default="rustc")
    parser.add_argument("--clang", default="clang")
    parser.add_argument("--node", default=os.environ.get("NODE", "node"))
    args = parser.parse_args()

    if args.lair_copy:
        blob = (args.lair_copy / SOURCE).read_bytes()
    else:
        blob = subprocess.check_output(["git", "-C", args.lair, "show", f"{PIN}:{SOURCE}"])
    digest = hashlib.sha256(blob).hexdigest()
    if digest != DIGEST:
        parser.error(f"{SOURCE}: expected {DIGEST}, got {digest}")
    print(f"PIN {'copy' if args.lair_copy else 'git'} {PIN} {SOURCE} {digest}", flush=True)
    if args.pin_only:
        return 0

    with tempfile.TemporaryDirectory(prefix="ahn_", dir="/tmp") as temporary:
        out = Path(temporary)
        print(f"TEMP {out}", flush=True)
        source = out / Path(SOURCE).name
        source.write_bytes(blob)
        harness = (HERE / "harness.rs").read_text()
        runners = []
        unavailable = []

        def build_runner(lane, module, link, intersection_only=False):
            driver = out / f"{lane}_driver.rs"
            driver.write_text(harness.replace("@MODULE@", str(module)))
            runner = out / lane
            cfg = ["--cfg", "intersection_only"] if intersection_only else []
            subprocess.run([args.rustc, "--edition=2021", "-O", *cfg, driver,
                            "-o", runner, *link], check=True, timeout=180)
            runners.append(f"intersection:{runner}" if intersection_only else runner)

        build_runner("hand", HERE / "hand.rs", [])
        def generate(lane, pruv_source, intersection_only=False):
            name = f"{lane}_intersection" if intersection_only else lane
            binding = out / f"{name}.rs"
            artifact = out / f"{name}.ll" if lane == "llvm" else binding
            flags = ["--rust-bindings", binding] if lane == "llvm" else []
            manifest = pruv_source.with_name("pruv.json")
            result = subprocess.run(
                [args.pruvc, pruv_source, "--manifest", manifest,
                 "--backend", lane, "-o", artifact, *flags],
                capture_output=True, text=True, timeout=180,
            )
            if result.returncode:
                print(f"{name} rejected the requested entry:\n{result.stdout}{result.stderr}", flush=True)
                return False
            if args.show_entries:
                print(f"ENTRY {lane} {binding.name}", flush=True)
                if lane == "llvm":
                    relevant = False
                    for line in artifact.read_text().splitlines():
                        if line.startswith("define "):
                            relevant = any(name in line for name in ('same_rect', 'intersects'))
                        if relevant:
                            print(line, flush=True)
                        if line == "}":
                            relevant = False
                    for line in binding.read_text().splitlines():
                        if "pub fn " in line and any(name in line for name in ('same_rect', 'intersects')):
                            print(line, flush=True)
                else:
                    print(binding.read_text(), flush=True)
            link = (llvm_lto.bench_link_args(args.clang, artifact, REPO / "pruvc/runtime.c",
                                            rustc=args.rustc) if lane == "llvm" else [])
            build_runner(name, binding, link, intersection_only)
            return True

        root = HERE / "root.pruv"
        if not generate("rust", root):
            unavailable.append("rust")
        if not generate("llvm", root):
            unavailable.append("llvm")
            # Diagnose the independent plain-record entry without changing either function.
            rect, same_entry = root.read_text().split("pub fn same_rect", 1)
            _, intersection = same_entry.split("pub fn intersects", 1)
            isolated = out / "intersection.pruv"
            isolated.write_text(rect + "pub fn intersects" + intersection)
            manifest = out / "pruv.json"
            manifest.write_text((HERE / "pruv.json").read_text().replace('"root.pruv"', '"intersection.pruv"'))
            generate("llvm", isolated, intersection_only=True)

        subprocess.run([args.node, HERE / "judge.mjs", source, *runners], check=True, timeout=180)
        if unavailable:
            print(f"UNAVAILABLE: {', '.join(unavailable)}", flush=True)
            return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
