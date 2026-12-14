#!/usr/bin/env python3
"""Compare the pinned fallback decision with hand Rust and both verified backends."""

import argparse
import hashlib
import itertools
import os
from pathlib import Path
import re
import shutil
from statistics import median
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto

COMMIT = "3ecb85021f435c41d8a8c5bc25848120702037f6"
SOURCE = "src/desktop/theme/remote-file.ts"
SHA256 = "fcbab32c8886719f162610a2d0c7a0a85608038b51caa22df5a1e5086eed12d7"


def run(cmd, **kwargs):
    result = subprocess.run(list(map(str, cmd)), capture_output=True, timeout=240, **kwargs)
    if result.returncode:
        raise SystemExit(f"{cmd[0]} exited {result.returncode}:\n{result.stdout}\n{result.stderr}")
    return result


def pin(copy):
    if copy is None:
        lair = Path(os.environ.get("LAIR_REPO", Path.home() / "Projects/lair"))
        blob = run(["git", "-C", lair, "show", f"{COMMIT}:{SOURCE}"]).stdout
    else:
        blob = (copy / SOURCE).read_bytes()
    digest = hashlib.sha256(blob).hexdigest()
    if digest != SHA256:
        raise SystemExit(f"{SOURCE}: expected {SHA256}, got {digest}")
    print(f"Oracle ({'Git' if copy is None else '--lair-copy'}) {COMMIT}:{SOURCE} SHA-256 {digest}", flush=True)
    return blob


def show_shape(path):
    text = path.read_text(encoding="utf-8")
    pattern = (r"^define [^\n]*discard_theme_fallback[^\n]*\{\n.*?^\}"
               if path.suffix == ".ll" else r"^(?:pub )?fn \w*discard_theme_fallback[^\n]*\{\n.*?^\}")
    definitions = re.findall(pattern, text, re.MULTILINE | re.DOTALL)
    if not definitions:
        raise SystemExit(f"No entry definition found in {path.name}")
    print(f"{path.name}:\n" + "\n".join(definitions), flush=True)


def build(lane, directory, compiler, rustc, inspect):
    rs = directory / f"{lane}.rs"
    link = []
    if lane == "hand":
        rs = HERE / "hand/themefallbackstatus.rs"
    else:
        # All inputs come from a confirmed Response. Verification remains enabled.
        artifact = directory / "llvm.ll" if lane == "llvm" else rs
        options = ["--rust-bindings", rs] if lane == "llvm" else []
        run([compiler, HERE / "root.pruv", "--manifest", HERE / "pruv.json", "--backend", lane,
             "--trust-callers", "--proof-cache", directory / "proof", "--module-cache", directory / "modules",
             "-o", artifact, *options], text=True)
        if lane == "llvm":
            link = llvm_lto.bench_link_args(os.environ.get("CLANG", "clang"), artifact,
                                           REPO / "pruvc/runtime.c", rustc=rustc, native=True)
            print(f"LLVM link: {'ThinLTO' if 'linker-plugin-lto' in link else 'objects'}", flush=True)
            if inspect:
                show_shape(artifact)
    if inspect:
        show_shape(rs)
    source = directory / f"runner_{lane}.rs"
    source.write_text((HERE / "harness.rs").read_text(encoding="utf-8").replace("@LANE@", str(rs)),
                      encoding="utf-8")
    exe = source.with_suffix("")
    run([rustc, "--edition=2021", "-O", "-C", "panic=abort", "-C", "target-cpu=native",
         source, "-o", exe, *link], text=True)
    return exe


def compare(name, exe, rows, payload):
    actual = run([exe], input=payload, text=True).stdout.splitlines()
    if len(actual) != len(rows):
        raise SystemExit(f"{name}: expected {len(rows)} results, got {len(actual)}")
    for index, ((label, status, expected), value) in enumerate(zip(rows, actual), 1):
        if value != expected:
            raise SystemExit(f"{name}: #{index} {label} {status}: expected {expected}, got {value}")
    print(f"{name}: {len(rows)} decisions match, 0 excluded", flush=True)


def measure(exe, payload, rounds, checksum):
    if sys.platform == "darwin":
        result = run(["/usr/bin/time", "-l", exe, rounds], input=payload, text=True)
        rss_bytes = int(re.search(r"(\d+)\s+maximum resident set size", result.stderr)[1])
    else:
        result = run(["/usr/bin/time", "-f", "%M", exe, rounds], input=payload, text=True)
        rss_bytes = 1024 * int(result.stderr.strip())
    elapsed, allocations, peak_heap, count = map(int, result.stdout.split())
    if count != checksum:
        raise SystemExit(f"{exe.name}: expected batch checksum {checksum}, got {count}")
    return elapsed, allocations, peak_heap, rss_bytes


def smoke(exes, rows, payload):
    rounds = 1024
    checksum = sum(result == "1" for _, _, result in rows) * rounds
    print(f"Smoke fixture: {len(rows)} statuses × {rounds} batches, checksum={checksum}", flush=True)
    samples = {lane: [] for lane in exes}
    for index, order in enumerate(itertools.permutations(exes), 1):
        for lane in order:
            result = measure(exes[lane], payload, rounds, checksum)
            samples[lane].append(result)
            elapsed, allocations, peak_heap, rss = result
            print(f"Smoke {index} {lane}: {elapsed} ns, {allocations} allocations, "
                  f"{peak_heap} extra heap bytes, {rss} max RSS bytes", flush=True)
    times = {lane: median(row[0] for row in runs) for lane, runs in samples.items()}
    for lane, elapsed in times.items():
        print(f"Smoke median {lane}: {elapsed:g} ns, {elapsed / times['hand']:.4f}x hand", flush=True)
    return times


def show_assembly(exe):
    text = run(["objdump", "-Cd", exe], text=True).stdout
    for section in text.split("\n\n"):
        head = section.splitlines()[0] if section else ""
        if "::benchmark" in head or "<pruv_abi_discard_theme_fallback" in head:
            print(section, flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--pin-only", action="store_true")
    parser.add_argument("--show-shape", action="store_true")
    parser.add_argument("--smoke", action="store_true",
                        help="measure only after comparing the emitted shape with hand Rust")
    args = parser.parse_args()

    blob = pin(args.lair_copy)
    if args.pin_only:
        return
    compiler = os.environ.get("PRUVC_RS", str(REPO / "pruvc-rs/target/release/pruvc"))
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or str(Path.home() / ".cargo/bin/rustc")
    with tempfile.TemporaryDirectory(prefix="lmapail_") as tmp:
        directory = Path(tmp)
        print(f"Scratch {directory}", flush=True)
        oracle = directory / "remote-file.ts"
        oracle.write_bytes(blob)
        judged = run([os.environ.get("NODE", "node"), HERE / "judge.mjs", oracle], text=True)
        print(judged.stderr, end="", flush=True)
        rows = [row.split("\t") for row in judged.stdout.splitlines()]
        payload = "".join(status + "\n" for _, status, _ in rows)
        exes = {}
        for lane in ("hand", "rust", "llvm"):
            exes[lane] = build(lane, directory, compiler, rustc, args.show_shape)
            compare(lane, exes[lane], rows, payload)
        if args.smoke:
            binding = (directory / "llvm.rs").read_text(encoding="utf-8")
            if re.search(r"pruv_abi_discard_theme_fallback__typed\([^\n]*\) -> i64;", binding):
                raise SystemExit("Smoke blocked: the LLVM typed entry widens the bool result (LMAPAIL-G1)")
            times = smoke(exes, rows, payload)
            if sys.platform == "linux" and max(times.values()) >= 1.5 * times["hand"]:
                show_assembly(exes["hand"])
                for lane in ("rust", "llvm"):
                    if times[lane] >= 1.5 * times["hand"]:
                        show_assembly(exes[lane])


if __name__ == "__main__":
    main()
