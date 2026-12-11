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
SOURCE = "src/desktop/update/bridge-host.ts"
DIGEST = "5e69ea5591b1ae21a320514eb2e846ba7b0bf16d1574dd2d4c69b6782423ce93"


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

    with tempfile.TemporaryDirectory(prefix="ahm_", dir="/tmp") as temporary:
        out = Path(temporary)
        print(f"TEMP {out}", flush=True)
        source = out / Path(SOURCE).name
        source.write_bytes(blob)
        harness = (HERE / "harness.rs").read_text()
        runners = []
        unavailable = []

        def build_runner(lane, module, link):
            driver = out / f"{lane}_driver.rs"
            driver.write_text(harness.replace("@MODULE@", str(module)))
            runner = out / lane
            subprocess.run([args.rustc, "--edition=2021", "-O", driver,
                            "-o", runner, *link], check=True, timeout=180)
            runners.append(runner)

        build_runner("hand", HERE / "hand.rs", [])
        for lane in ("rust", "llvm"):
            binding = out / f"{lane}.rs"
            artifact = out / "solution.ll" if lane == "llvm" else binding
            flags = ["--rust-bindings", binding] if lane == "llvm" else []
            result = subprocess.run(
                [args.pruvc, HERE / "root.pruv", "--manifest", HERE / "pruv.json",
                 "--backend", lane, "-o", artifact, *flags],
                capture_output=True, text=True, timeout=180,
            )
            if result.returncode:
                unavailable.append(lane)
                print(f"{lane} rejected the requested entry:\n{result.stdout}{result.stderr}", flush=True)
                continue
            if args.show_entries:
                print(f"ENTRY {lane} {binding.name}", flush=True)
                if lane == "llvm":
                    relevant = False
                    for line in artifact.read_text().splitlines():
                        if line.startswith("define "):
                            relevant = any(name in line for name in ('mac_args_run_bridge_host',))
                        if relevant:
                            print(line, flush=True)
                        if line == "}":
                            relevant = False
                    for line in binding.read_text().splitlines():
                        if "pub fn " in line and any(name in line for name in ('mac_args_run_bridge_host',)):
                            print(line, flush=True)
                else:
                    print(binding.read_text().split("#[allow(unused_mut", 1)[1], flush=True)
            link = (llvm_lto.bench_link_args(args.clang, artifact, REPO / "pruvc/runtime.c",
                                            rustc=args.rustc) if lane == "llvm" else [])
            build_runner(lane, binding, link)

        subprocess.run([args.node, HERE / "judge.mjs", source, *runners], check=True, timeout=180)
        if unavailable:
            print(f"UNAVAILABLE: {', '.join(unavailable)}", flush=True)
            return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
