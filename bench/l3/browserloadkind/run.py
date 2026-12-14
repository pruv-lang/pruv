#!/usr/bin/env python3
"""Judge a pinned Lair decision against hand Rust and both proof-checked backends."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto

LAIR_COMMIT = "fc7754176"
SOURCE = "src/renderer/browser-error.ts"
SHA256 = "140d21d4298044c1b7b04968cf090a7cf1d12bf71e1e2825e492739cefb26909"
CUT = (18, 25)
FIXED_COUNT = 377

TIMEOUT_GUARD = """  if code == -118.0 || code == -7.0 {
    return TIMEOUT;
  }
"""
MUTANTS = (
    ("open-lower-cert-endpoint", (("code >= -299.0", "code > -299.0"),)),
    ("open-upper-cert-endpoint", (("code <= -200.0", "code < -200.0"),)),
    ("omit-refused-102", (("code == -102.0 || ", ""),)),
    *((f"omit-refused-{code}", ((f" || code == -{code}.0", ""),))
      for code in (101, 100, 104, 109)),
    ("truncate-fraction", (
        ("load_error_kind(code: f64)", "load_error_kind(raw: f64)"),
        ("  if code == -105.0", "  let code: f64 = raw - f64_fract(raw);\n  if code == -105.0"),
    )),
    ("generic-before-timeout", ((TIMEOUT_GUARD, ""),)),
)


def run(args, **kwargs):
    result = subprocess.run(list(map(str, args)), capture_output=True, timeout=240, **kwargs)
    if result.returncode:
        raise SystemExit(f"{args[0]} exited {result.returncode}:\n{result.stderr}\n{result.stdout}")
    return result


def oracle(copy, out):
    lair = Path(os.environ.get("LAIR_REPO", Path.home() / "Projects/lair"))
    blob = ((copy / SOURCE).read_bytes() if copy is not None
            else run(["git", "-C", lair, "show", f"{LAIR_COMMIT}:{SOURCE}"]).stdout)
    digest = hashlib.sha256(blob).hexdigest()
    if digest != SHA256:
        raise SystemExit(f"{SOURCE}: whole SHA-256 expected {SHA256}, got {digest}")
    print(f"Oracle {'copy' if copy is not None else 'Git'} {LAIR_COMMIT}:{SOURCE} SHA-256 {digest}",
          flush=True)
    extracted = out / "oracle.ts"
    start, end = CUT
    extracted.write_bytes(b"".join(blob.splitlines(keepends=True)[start - 1:end]))
    judged = run([os.environ.get("NODE", "node"), HERE / "judge.mjs", extracted], text=True)
    print(judged.stderr, end="", flush=True)
    rows = [tuple(line.split("\t")) for line in judged.stdout.splitlines()]
    fixed = rows[:FIXED_COUNT]
    seeded = rows[FIXED_COUNT:]
    if (len(fixed) != FIXED_COUNT or any(label == "seeded" for label, _, _ in fixed) or
            len(seeded) != 20000 or any(label != "seeded" for label, _, _ in seeded)):
        raise SystemExit("unexpected fixed/seeded fixture partition")
    print(f"JS: {len(fixed)} fixed + {len(seeded)} seeded, 0 excluded", flush=True)
    return fixed, seeded


def build(backend, out, compiler, rustc, root):
    out.mkdir()
    binding, ir = out / "solution.rs", out / "solution.ll"
    cmd = [compiler, root, "--manifest", root.with_name("pruv.json"),
           "--backend", backend, "--proof-cache", out / "proof", "--module-cache", out / "modules"]
    if backend == "rust":
        cmd += ["--emit", "rs", "-o", binding]
    else:
        cmd += ["--emit", "ll", "-o", ir, "--rust-bindings", binding]
    run(cmd, text=True)
    link = []
    if backend == "llvm":
        link = llvm_lto.bench_link_args(os.environ.get("CLANG", "clang"), ir,
                                       REPO / "pruvc/runtime.c", rustc=rustc, native=True)
    harness = (HERE / "harness.rs").read_text(encoding="utf-8")
    hand = HERE / "hand" / f"{HERE.name}.rs"
    main = out / "main.rs"
    main.write_text(harness.replace("@SOL@", str(binding)).replace("@HAND@", str(hand)),
                    encoding="utf-8")
    exe = out / "runner"
    run([rustc, "--edition=2021", "-O", "-C", "target-cpu=native", "-C", "panic=abort",
         main, "-o", exe, *link], text=True)
    return exe


def check(exe, cases, backend, partition, mutant=False):
    inputs = "".join(wire + "\n" for _, wire, _ in cases)
    outputs = run([exe], text=True, input=inputs).stdout.splitlines()
    if len(outputs) != len(cases):
        raise SystemExit(f"{backend} {partition}: expected {len(cases)} rows, got {len(outputs)}")
    witness = None
    for (label, wire, expected), output in zip(cases, outputs):
        hand, port = output.split("\t")
        if hand != expected:
            raise SystemExit(f"hand {label} ({wire}): expected {expected}, got {hand}")
        if port != expected:
            if not mutant:
                raise SystemExit(f"{backend} {label} ({wire}): expected {expected}, got {port}")
            if witness is None:
                witness = f"{label}: {expected} -> {port}"
    if mutant:
        if witness is None:
            raise SystemExit(f"mutant {backend} survived all fixed cases")
        print(f"mutant {backend}: killed by {witness}", flush=True)
    else:
        print(f"hand and {backend}: {len(cases)} {partition}, 0 excluded, 0 differences", flush=True)


def check_mutants(fixed, out, compiler, rustc):
    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    for name, edits in MUTANTS:
        changed = source
        for old, new in edits:
            if changed.count(old) != 1:
                raise SystemExit(f"{name}: expected one occurrence of {old!r}")
            changed = changed.replace(old, new)
        folder = out / name
        folder.mkdir()
        root = folder / "root.pruv"
        root.write_text(changed, encoding="utf-8")
        shutil.copyfile(HERE / "pruv.json", folder / "pruv.json")
        exe = build("rust", folder / "build", compiler, rustc, root)
        check(exe, fixed, name, "fixed", mutant=True)


def memory_time(exe, lane, data, passes, calls):
    options = ["-l"] if sys.platform == "darwin" else ["-f", "%M"]
    # Keep fixture decoding outside the timed region. Launch time without forking
    # a large copy of the judge into the measured program's initial address space.
    with data.open("rb") as inputs:
        timed = run(["/usr/bin/time", *options, exe, lane, passes], text=True,
                    stdin=inputs, close_fds=False)
    ns, allocs, heap = map(int, timed.stdout.split())
    if sys.platform == "darwin":
        rss = int(next(line.split()[0] for line in timed.stderr.splitlines()
                       if line.endswith("maximum resident set size"))) // 1024
    else:
        rss = int(timed.stderr.strip())
    return ns / calls, allocs, heap, rss


def perf(backend, exe, data, size, rounds):
    passes = (16000000 + size - 1) // size
    calls = size * passes
    samples = {"hand": [], "port": []}
    # Stabilize the CPU before collecting alternating short samples.
    for lane in samples:
        memory_time(exe, lane, data, passes * 4, calls * 4)
    for index in range(rounds):
        order = ("hand", "port") if index % 2 == 0 else ("port", "hand")
        for lane in order:
            samples[lane].append(memory_time(exe, lane, data, passes, calls))
    hand, port = (tuple(map(statistics.median, zip(*samples[lane]))) for lane in ("hand", "port"))
    print(f"perf {backend} K={rounds} calls/round={calls}: "
          f"ns/call={hand[0]:.3f}/{port[0]:.3f} ratio={port[0] / hand[0]:.3f} "
          f"allocs={hand[1]}/{port[1]} heap_B={hand[2]}/{port[2]} RSS_KiB={hand[3]}/{port[3]}", flush=True)
    print(f"perf {backend} samples (ns/call, allocs, peak B, RSS KiB): {json.dumps(samples)}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, help="directory containing the whole pinned source")
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--oracle-only", action="store_true", help="verify the pin and evaluate JS fixtures")
    modes.add_argument("--perf", action="store_true", help="measure on a quiet machine after checking correctness")
    parser.add_argument("--rounds", type=int, default=9)
    args = parser.parse_args()
    compiler = os.environ.get("PRUVC_RS", str(REPO / "pruvc-rs/target/release/pruvc"))
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or str(Path.home() / ".cargo/bin/rustc")
    if args.perf and (args.rounds < 5 or "fast-release" in Path(compiler).parts):
        parser.error("--perf requires at least five rounds and a release compiler")

    with tempfile.TemporaryDirectory(prefix=f"{HERE.name}_") as work:
        print(f"Transient build: {work}", flush=True)
        out = Path(work)
        fixed, seeded = oracle(args.lair_copy, out)
        if args.oracle_only:
            return
        runners = {}
        for backend in ("rust", "llvm"):
            exe = build(backend, out / backend, compiler, rustc, HERE / "root.pruv")
            runners[backend] = exe
            check(exe, fixed, backend, "fixed")
            check(exe, seeded, backend, "seeded")
        check_mutants(fixed, out, compiler, rustc)
        if args.perf:
            data = out / "decoded-input-source.txt"
            timed_cases = seeded[:1024]
            data.write_text("".join(wire + "\n" for _, wire, _ in timed_cases), encoding="utf-8")
            for backend, exe in runners.items():
                perf(backend, exe, data, len(timed_cases), args.rounds)


if __name__ == "__main__":
    main()
