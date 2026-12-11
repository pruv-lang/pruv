#!/usr/bin/env python3
"""Compare the pinned JS cleanup callback with the hand and proof-checked native leaves."""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import statistics
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
HAND = HERE / "hand" / f"{HERE.name}.rs"
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto  # noqa: E402


def run(*command, input=None):
    return subprocess.run(command, input=input, capture_output=True, text=True, check=True, timeout=180).stdout


def build(compiler, rustc, clang, work):
    root = HERE / "root.pruv"
    rust = work / "generated.rs"
    ir = work / "generated.ll"
    binding = work / "binding.rs"
    # The JS adapter admits both integers and the increment before calling native.
    # --trust-callers removes duplicate entry checks while still proving the body.
    entry = (compiler, root, "--manifest", HERE / "pruv.json", "--trust-callers", "--backend")
    run(*entry, "rust", "-o", rust)
    run(*entry, "llvm", "--rust-bindings", binding, "-o", ir)
    link = llvm_lto.bench_link_args(clang, ir, REPO / "pruvc/runtime.c", rustc=rustc)
    print(f"LLVM link: {'ThinLTO' if 'linker-plugin-lto' in link else 'native objects'}", flush=True)
    runners = {}
    for lane, source, args in (("hand", HAND, []), ("rust", rust, []), ("llvm", binding, link)):
        lib = work / f"libleaf_{lane}.rlib"
        bin_path = work / lane
        opt = ["--edition=2021", "-O"]
        plugin = ["-C", "linker-plugin-lto"] if "linker-plugin-lto" in args else []
        run(rustc, *opt, *plugin, "--crate-type=rlib", "--crate-name=leaf", source, "-o", lib)
        # All three lanes call an external leaf via the same function pointer.
        run(rustc, *opt, HERE / "harness.rs", "--extern", f"leaf={lib}", "-o", bin_path, *args)
        runners[lane] = bin_path
    return runners, (HAND, rust, binding, ir)


def smoke(runners, rows, rounds):
    repetitions = 1024
    payload = "".join(f"{a} {b}\n" for a, b, _ in rows)
    expected = (sum(result for _, _, result in rows) * repetitions) % (1 << 64)
    names = tuple(runners)
    samples = {name: [] for name in names}
    for i in range(rounds):
        order = names if i % 2 == 0 else tuple(reversed(names))
        for name in order:
            ns, allocs, heap, rss, checksum = run(runners[name], str(repetitions), input=payload).split()
            if int(checksum) != expected:
                raise RuntimeError(f"{name}: smoke checksum {checksum} != {expected}")
            sample = (int(ns) / (len(rows) * repetitions), int(allocs), int(heap), None if rss == "-" else int(rss))
            samples[name].append(sample)
            print(f"smoke round {i + 1} {name}: {sample} (ns/call, allocations, peak bytes, max RSS KiB)", flush=True)
    for name, values in samples.items():
        medians, ratios = [], []
        for cell, baseline in zip(zip(*values), zip(*samples["hand"])):
            medians.append(statistics.median(cell) if None not in cell else None)
            ratios.append(None if None in cell or None in baseline else
                          statistics.median(x / y for x, y in zip(cell, baseline)) if all(baseline) else
                          "above zero baseline" if any(cell) else "equal at zero")
        print(f"smoke {name}: medians {medians}; paired ratios {ratios}")


def show_shape(paths, clang):
    symbol = re.search(r"pub fn (\w+)", (HERE / "root.pruv").read_text())[1]
    for path in paths:
        if path.suffix == ".ll":
            bodies = re.findall(r"^define [^\n]+\{\n.*?^}", path.read_text(), re.M | re.S)
            selected = [body for body in bodies if symbol in body.splitlines()[0]]
        else:
            selected = re.findall(rf"^(?:pub )?fn {symbol}(?:__pruv_body)?\([^\n]+\n.*?^}}",
                                  path.read_text(), re.M | re.S)
        if not selected:
            raise RuntimeError(f"{path.name}: leaf missing from shape output")
        print(path.name + ":\n" + "\n".join(selected), flush=True)
    ir = run(clang, "-O3", "-S", "-emit-llvm", "-x", "ir", paths[-1], "-o", "-")
    bodies = re.findall(r"^define [^\n]+\{\n.*?^}", ir, re.M | re.S)
    optimized = [body for body in bodies if f"pruv_abi_{symbol}__typed" in body.splitlines()[0]]
    if not optimized:
        raise RuntimeError("optimized LLVM typed entry missing")
    print("optimized LLVM typed entry:\n" + optimized[0], flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    oracle = parser.add_mutually_exclusive_group(required=True)
    oracle.add_argument("--lair", type=Path)
    oracle.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", default="0x414a5601")
    parser.add_argument("--random", type=int, default=20000)
    parser.add_argument("--smoke", type=int, metavar="ROUNDS",
                        help="run on a quiet PC only after reviewing the shape output")
    args = parser.parse_args()
    if args.smoke is not None and args.smoke < 5:
        parser.error("--smoke requires at least five rounds")
    mode, directory = ("--lair", args.lair) if args.lair else ("--lair-copy", args.lair_copy)
    rustc = os.environ.get("RUSTC") or shutil.which("rustc")
    clang = os.environ.get("PRUV_CLANG") or shutil.which("clang")
    compiler = Path(os.environ.get("PRUVC_RS", REPO / "pruvc-rs/target/release/pruvc")).resolve()
    print(f"compiler: {compiler}; {run(rustc, '--version').strip()}", flush=True)
    with tempfile.TemporaryDirectory(prefix=f"pruv-{HERE.name}-") as tmp:
        runners, paths = build(compiler, rustc, clang, Path(tmp))
        if args.smoke is None:
            show_shape(paths, clang)
        judged = subprocess.run(
            ["node", HERE / "judge.mjs", mode, directory, args.seed, str(args.random), *runners.values()],
            stdout=subprocess.PIPE, text=True, check=True, timeout=180,
        )
        if args.smoke is not None:
            smoke(runners, json.loads(judged.stdout), args.smoke)


if __name__ == "__main__":
    try:
        main()
    except subprocess.CalledProcessError as error:
        sys.exit(f"{error}\n{error.stdout or ''}{error.stderr or ''}")
