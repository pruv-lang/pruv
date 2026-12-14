#!/usr/bin/env python3
"""Compare the pinned Lair cut with hand Rust and both verified Pruv backends."""

import argparse
from collections import Counter
import hashlib
import os
import re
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

COMMIT = "fc7754176"
SOURCE = "src/renderer/image-zoom.ts"
SHA256 = "eefd6b70cba0aade8a45bd12a49de09fff91d4a6d69d539529060100c93020b3"
CUTS = [(7, 7), (16, 16), (94, 104), (118, 125), (128, 139)]
CELLS = {"fit": 15000000, "zoom": 15000000}

MUTANTS = (
    ("center-instead-of-pointer", r"    s.x = cx - \(cx - s.x\) \* ratio;\n    s.y = cy - \(cy - s.y\) \* ratio;",
     "    let center_x: f64 = d.stage_w / 2.0;\n    let center_y: f64 = d.stage_h / 2.0;\n"
     "    s.x = center_x - (center_x - s.x) * ratio;\n    s.y = center_y - (center_y - s.y) * ratio;", 1),
    ("width-only-fit", r"js_min\(js_min\(1.0, d.stage_w / d.nat_w\), d.stage_h / d.nat_h\)",
     "js_min(1.0, d.stage_w / d.nat_w)", 1),
    ("missing-upper-cap", r"js_min\(js_max\(next, s.min\), js_max\(8\.0, s.min\)\)",
     "js_max(next, s.min)", 1),
    ("unconditional-scheduling", r"(if f64_abs\(target - s.scale\) < 0\.000001 \{\n        return outcome\(s, )false",
     r"\g<1>true", 1),
    ("inclusive-epsilon", r"f64_abs\(target - s.scale\) < 0\.000001", "f64_abs(target - s.scale) <= 0.000001", 1),
)


def run(args, **kwargs):
    result = subprocess.run(list(map(str, args)), capture_output=True, timeout=240, **kwargs)
    if result.returncode:
        raise SystemExit(f"{args[0]} failed ({result.returncode}):\n{result.stderr}\n{str(result.stdout)[:1000]}")
    return result


def extract(lair_copy, destination):
    lair = Path(os.environ.get("LAIR_REPO", Path.home() / "Projects/lair"))
    blob = ((lair_copy / SOURCE).read_bytes() if lair_copy
            else run(["git", "-C", lair, "show", f"{COMMIT}:{SOURCE}"]).stdout)
    digest = hashlib.sha256(blob).hexdigest()
    if digest != SHA256:
        raise SystemExit(f"{SOURCE}: expected whole SHA-256 {SHA256}, got {digest}")
    print(f"Oracle {COMMIT}:{SOURCE} SHA-256 {digest}", flush=True)
    lines = blob.decode("utf-8").splitlines()
    destination.write_text("\n".join(line for start, end in CUTS for line in lines[start - 1:end]),
                           encoding="utf-8")


def build(backend, out, compiler, rustc, root=HERE / "root.pruv"):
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
    hand = HERE / "hand" / (HERE.name + ".rs")
    main = out / "main.rs"
    main.write_text(harness.replace("@SOL@", str(binding)).replace("@HAND@", str(hand)),
                    encoding="utf-8")
    exe = out / "runner"
    run([rustc, "--edition=2021", "-O", "-C", "target-cpu=native", "-C", "panic=abort",
         main, "-o", exe, *link], text=True)
    return exe


def compare(backend, exe, cases):
    rows = [case.split("\t") for case in cases]
    payload = "".join(input_ + "\n" for _, input_, _ in rows)
    outputs = run([exe], text=True, input=payload).stdout.splitlines()
    if len(outputs) != len(rows):
        raise SystemExit(f"{backend} expected {len(rows)} outputs, got {len(outputs)}")
    counts = Counter()
    differences = Counter()
    for index, ((label, data, expected), output) in enumerate(zip(rows, outputs), 1):
        operation = data.split(" ", 1)[0]
        counts[(operation, "seeded" if label == "seeded" else "fixed")] += 1
        hand, port = output.split("\t")
        for lane, actual in [("hand", hand), (backend, port)]:
            if actual != expected:
                differences[(lane, operation)] += 1
                if sum(differences.values()) <= 5:
                    print(f"DIFF {lane} {index} {label} {data}\n  {expected}\n  {actual}")
    print(f"{backend} vs oracle: {dict(counts)} per lane, {len(rows)} compared, "
          f"0 excluded, differences={dict(differences)}", flush=True)
    return not differences


def check_mutants(cases, out, compiler, rustc):
    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    fixed = [tuple(row.split("\t")) for row in cases if not row.startswith("seeded\t")]
    inputs = "".join(input_ + "\n" for _, input_, _ in fixed)
    for name, pattern, replacement, matches in MUTANTS:
        changed, count = re.subn(pattern, replacement, source)
        if count != matches:
            raise SystemExit(f"{name}: expected {matches} edits, got {count}")
        folder = out / name
        folder.mkdir()
        root = folder / "root.pruv"
        root.write_text(changed, encoding="utf-8")
        shutil.copyfile(HERE / "pruv.json", folder / "pruv.json")
        exe = build("rust", folder / "build", compiler, rustc, root)
        actual = run([exe], text=True, input=inputs).stdout.splitlines()
        if len(actual) != len(fixed):
            raise SystemExit(f"Pruv mutant {name}: wrong output count")
        witness = None
        for (label, _, expected), line in zip(fixed, actual):
            hand, port = line.split("\t")
            if hand != expected:
                raise SystemExit(f"Pruv mutant {name}: hand differs from oracle on {label}")
            if port != expected and witness is None:
                witness = label
        if witness is None:
            raise SystemExit(f"Pruv mutant {name} survived all fixed cases")
        print(f"Pruv mutant {name}: killed by {witness}", flush=True)


def memory_time(exe, lane, cell, count):
    # Launch time separately so the benchmark child starts without the judge's large case buffers.
    time_options = ["-l"] if sys.platform == "darwin" else ["-f", "%M"]
    timed = run(["/usr/bin/time", *time_options, exe, lane, cell, count], text=True)
    ns, allocs, heap = map(int, timed.stdout.split())
    if sys.platform == "darwin":
        rss = int(next(line.split()[0] for line in timed.stderr.splitlines()
                       if line.endswith("maximum resident set size"))) // 1024
    else:
        rss = int(timed.stderr.strip())
    return ns / count, allocs, heap, rss

def perf(backend, exe, rounds):
    for cell, count in CELLS.items():
        samples = {"hand": [], "port": []}
        for index in range(rounds):
            order = ("hand", "port") if index % 2 == 0 else ("port", "hand")
            for lane in order:
                samples[lane].append(memory_time(exe, lane, cell, count))
        hand, port = (tuple(map(statistics.median, zip(*samples[lane]))) for lane in ("hand", "port"))
        ratio = port[0] / hand[0]
        print(f"perf {backend} {cell} K={rounds} calls/round={count}: "
              f"ns/call={hand[0]:.2f}/{port[0]:.2f} ratio={ratio:.3f} "
              f"allocs={hand[1]}/{port[1]} heap_B={hand[2]}/{port[2]} "
              f"RSS_KiB={hand[3]}/{port[3]}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--oracle-only", action="store_true", help="validate the pin and JS witnesses")
    parser.add_argument("--perf", action="store_true",
                        help="after correctness, measure on a quiet machine with the release compiler")
    parser.add_argument("--rounds", type=int, default=9)
    args = parser.parse_args()
    if args.perf and args.oracle_only:
        parser.error("--perf requires both compiled backends")
    compiler = os.environ.get("PRUVC_RS", str(REPO / "pruvc-rs/target/release/pruvc"))
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or str(Path.home() / ".cargo/bin/rustc")
    if args.perf and (args.rounds < 5 or "fast-release" in Path(compiler).parts):
        parser.error("--perf requires at least five rounds and a release compiler")
    with tempfile.TemporaryDirectory(prefix="lmap_viewerzoom_", dir="/tmp") as work:
        out = Path(work)
        extracted = out / "source.ts"
        extract(args.lair_copy, extracted)
        judged = run([os.environ.get("NODE", "node"), HERE / "judge.mjs", extracted], text=True)
        print(judged.stderr, end="", flush=True)
        cases = judged.stdout.splitlines()
        if args.oracle_only:
            return
        executables = {}
        passed = []
        for backend in ("rust", "llvm"):
            exe = build(backend, out / backend, compiler, rustc)
            executables[backend] = exe
            passed.append(compare(backend, exe, cases))
        if not all(passed):
            raise SystemExit("correctness comparison failed")
        check_mutants(cases, out, compiler, rustc)
        if args.perf:
            for backend, exe in executables.items():
                perf(backend, exe, args.rounds)


if __name__ == "__main__":
    main()
