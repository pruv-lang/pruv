#!/usr/bin/env python3
"""Bitwise judge and quiet smoke for the pinned Lair drag rectangle."""

import argparse
import hashlib
import os
from pathlib import Path
import statistics
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto

COMMIT = "7b253c749cf1a0400afc02df698b30c5edcd4914"
SOURCE = "src/renderer/browser-relay-pick.ts"
SHA256 = "c6b235ebe9c020c5c8ba25e0883cf2d2b5cfcce6ce7c9cb18cd305a0ed528bbf"
MUTANTS = {
    "swap-axes": ("x: js_min(start.x, end.x),", "x: js_min(start.y, end.y),"),
    "omit-abs": ("width: f64_abs(end.x - start.x),", "width: end.x - start.x,"),
    "start-x": ("x: js_min(start.x, end.x),", "x: start.x,"),
}


def run(*args, **kwargs):
    completed = subprocess.run(args, capture_output=True, timeout=300, **kwargs)
    completed.check_returncode()
    return completed


def extract(copy, target):
    repo = os.environ.get("LAIR_REPO", Path.home() / "Projects/lair")
    blob = (copy / SOURCE).read_bytes() if copy else run(
        "git", "-C", repo, "show", f"{COMMIT}:{SOURCE}",
    ).stdout
    digest = hashlib.sha256(blob).hexdigest()
    if digest != SHA256:
        raise SystemExit(f"Unexpected full SHA-256 for {SOURCE}: {digest}")
    print(f"Oracle {COMMIT}:{SOURCE} SHA-256 {digest}", flush=True)
    target.write_text("".join(blob.decode().splitlines(keepends=True)[113:115]), encoding="utf-8")


def compile_pruv(args, root, folder, backend, trusted_fixtures=False, mutant=False):
    binding = folder / "solution.rs"
    ir = folder / "solution.ll"
    common = [
        args.compiler, root, "--manifest", root.with_name("pruv.json"),
        "--backend", backend, "--proof-cache", folder / "proof",
        "--module-cache", folder / "modules",
    ]
    if mutant:
        common.append("--no-verify")
    if trusted_fixtures:
        common.append("--trust-callers")
    if backend == "rust":
        run(*common, "--emit", "rs", "-o", binding, text=True)
    else:
        run(*common, "--emit", "ll", "-o", ir, "--rust-bindings", binding, text=True)
    return binding, ir


def build(args, folder, backend, mutant_root=None):
    folder.mkdir()
    binding, ir = compile_pruv(
        args, mutant_root or HERE / "root.pruv", folder, backend,
        trusted_fixtures=args.perf and mutant_root is None, mutant=mutant_root is not None,
    )
    source = folder / "main.rs"
    template = (HERE / "harness.rs").read_text()
    source.write_text(template.replace("@HAND@", str(HERE / "hand.rs")).replace("@SOLUTION@", str(binding)))
    extra = [] if backend == "rust" else llvm_lto.bench_link_args(
        args.clang, ir, REPO / "pruvc/runtime.c", rustc=args.rustc, native=True,
    )
    executable = folder / "runner"
    run(args.rustc, "--edition=2021", "-O", "-C", "target-cpu=native",
        "-C", "panic=abort", source, "-o", executable, *extra, text=True)
    return executable


def compare(backend, executable, cases, payload):
    output = run(executable, input=payload, text=True).stdout.splitlines()
    if len(output) != len(cases):
        raise SystemExit(f"{backend}: got {len(output)} answers for {len(cases)} inputs")
    for index, ((label, data, expected), line) in enumerate(zip(cases, output)):
        hand, port = line.split("\t")
        if expected != hand or expected != port:
            raise SystemExit(
                f"{backend} {label} #{index} ({data}): JS={expected}; hand={hand}; port={port}"
            )
    fixed = sum(label != "seeded" for label, _, _ in cases)
    print(f"PASS JS, hand, Pruv {backend}: {fixed} fixed + {len(cases)-fixed} seeded (0x5f16a8cd)", flush=True)


def mutants(args, directory, cases):
    source = (HERE / "root.pruv").read_text()
    fixed = [(label, data, expected) for label, data, expected in cases if label != "seeded"]
    payload = "".join(data + "\n" for _, data, _ in fixed)
    for name, (old, new) in MUTANTS.items():
        if source.count(old) != 1:
            raise SystemExit(f"Ambiguous mutant {name}")
        folder = directory / name
        folder.mkdir()
        root = folder / "root.pruv"
        root.write_text(source.replace(old, new))
        root.with_name("pruv.json").write_bytes((HERE / "pruv.json").read_bytes())
        # An incorrect program must execute to produce a witness. The original
        # lanes are always verified; a solver timeout never counts as a kill.
        executable = build(args, folder / "build", "rust", mutant_root=root)
        output = run(executable, input=payload, text=True).stdout.splitlines()
        if len(output) != len(fixed):
            raise SystemExit(f"{name}: expected {len(fixed)} complete outputs, got {len(output)}")
        witness = None
        for (label, _, expected), line in zip(fixed, output):
            hand, changed = line.split("\t")
            if hand != expected:
                raise SystemExit(f"Hand reference changed on {label}")
            if changed != expected and witness is None:
                witness = label
        if witness is None:
            raise SystemExit(f"Mutant {name} survived the fixed witnesses")
        print(f"KILLED {name}: {witness}", flush=True)


def smoke_sample(executable, lane, inputs, passes, calls):
    command = ("/usr/bin/time", "-l") if sys.platform == "darwin" else ("/usr/bin/time", "-f", "%M")
    sample = run(*command, executable, lane, inputs, str(passes), text=True)
    elapsed, allocs, heap = map(int, sample.stdout.split())
    if sys.platform == "darwin":
        rss = int(next(line.split()[0] for line in sample.stderr.splitlines()
                       if line.endswith("maximum resident set size"))) // 1024
    else:
        rss = int(sample.stderr.strip())
    return elapsed / calls, allocs, heap, rss


def smoke(executable, backend, inputs, total, rounds):
    passes = 400
    calls = passes * total
    samples = {lane: [] for lane in ("hand", "port", "entry-control")}
    for round_number in range(rounds):
        order = ("hand", "port") if round_number % 2 == 0 else ("port", "hand")
        for lane in (*order, "entry-control"):
            samples[lane].append(smoke_sample(executable, lane, inputs, passes, calls))
    medians = {}
    for lane, rows in samples.items():
        medians[lane] = tuple(map(statistics.median, zip(*rows)))
        print(f"smoke {backend} {lane}: ns/call, allocs, peak_bytes, rss_KiB {rows}", flush=True)
    hand, port = (medians[lane] for lane in ("hand", "port"))
    print(f"smoke {backend} calls={calls} K={rounds} medians={medians} "
          f"time_ratio={port[0]/hand[0]:.6f} rss_ratio={port[3]/hand[3]:.6f}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--node", default=os.environ.get("CODEX_NODE", "node"))
    parser.add_argument("--compiler", default=os.environ.get("PRUVC_RS", str(REPO / "pruvc-rs/target/release/pruvc")))
    parser.add_argument("--rustc", default=os.environ.get("RUSTC", "rustc"))
    parser.add_argument("--clang", default=os.environ.get("CLANG", "clang"))
    parser.add_argument("--perf", action="store_true", help="run only after checking the emitted function shapes")
    parser.add_argument("--rounds", type=int, default=5)
    args = parser.parse_args()
    if args.perf and (args.rounds < 5 or "fast-release" in Path(args.compiler).parts):
        parser.error("--perf requires at least five rounds and the release compiler")
    with tempfile.TemporaryDirectory(prefix="agx_relaydragrect_", dir="/tmp") as tmp:
        directory = Path(tmp)
        print(f"Temporary directory: {directory}", flush=True)
        cut = directory / "cut.mjs"
        extract(args.lair_copy, cut)
        cases = [line.split("\t") for line in run(args.node, HERE / "judge.mjs", cut, text=True).stdout.splitlines()]
        payload = "".join(data + "\n" for _, data, _ in cases)
        executables = {}
        for backend in ("rust", "llvm"):
            folder = directory / backend
            executable = build(args, folder, backend)
            compare(backend, executable, cases, payload)
            executables[backend] = executable
            if not args.perf:
                output = folder / ("solution.rs" if backend == "rust" else "solution.ll")
                lines = output.read_text().splitlines()
                for index, line in enumerate(lines):
                    if line.startswith(("pub fn ", "fn ", "define ")) and ("drag_rect" in line or "js_min" in line):
                        end = next(i for i in range(index + 1, len(lines)) if lines[i] == "}")
                        print("\n".join(lines[index:end + 1]), flush=True)
        mutants(args, directory, cases)
        if args.perf:
            path = directory / "predecoded-input.txt"
            path.write_text(payload)
            for backend, executable in executables.items():
                smoke(executable, backend, path, len(cases), args.rounds)


if __name__ == "__main__":
    try:
        main()
    except subprocess.CalledProcessError as error:
        print(error.stdout, file=sys.stderr)
        print(error.stderr, file=sys.stderr)
        raise SystemExit(error.returncode)
