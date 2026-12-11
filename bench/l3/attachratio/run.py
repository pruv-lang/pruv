#!/usr/bin/env python3
"""Judge LMAP-AGZ against the pinned Lair function and optionally run a smoke benchmark."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import random
import re
import shlex
import shutil
import statistics
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
COMMIT = "7fa158399edf42f48dcb5cccaa22a0f38df8323d"
SOURCE = Path("src/renderer/attach-upload.ts")
SHA256 = "0f2c0247795d54db5681292494d1a700f7d1385eca619890dc68e38f7303838e"
MAX_BYTES = (1 << 53) - 1
SEED = 0xA77AC4
BACKENDS = ("rust", "llvm")
ZERO = "0000000000000000"
ONE = "3ff0000000000000"
FIXED = (
    ("empty_pending", (0, 0, False), ZERO),
    ("empty_complete", (0, 0, True), ONE),
    ("empty_pending_nonzero", (0, 5, False), ZERO),
    ("empty_complete_nonzero", (0, 5, True), ONE),
    ("no_bytes", (5, 0, False), ZERO),
    ("no_bytes_done", (5, 0, True), ZERO),
    ("half", (2, 1, False), "3fe0000000000000"),
    ("one_third", (3, 1, False), "3fd5555555555555"),
    ("complete_by_count", (3, 3, False), ONE),
    ("overrun", (3, 5, False), ONE),
    ("done_with_partial_bytes", (4, 1, True), "3fd0000000000000"),
    ("adjacent_below_max", (MAX_BYTES, MAX_BYTES - 1, False), "3fefffffffffffff"),
    ("next_adjacent_below_max", (MAX_BYTES - 1, MAX_BYTES - 2, True), "3fefffffffffffff"),
    ("maximum_exact", (MAX_BYTES, MAX_BYTES, False), ONE),
    ("adjacent_above_size", (MAX_BYTES - 1, MAX_BYTES, False), ONE),
    ("max_over_one", (1, MAX_BYTES, True), ONE),
)
MUTANTS = {
    "empty": (
        "} else if done {\n        return 1.0;",
        "} else if done {\n        return 0.0;",
        "empty_complete",
    ),
    "saturation": (
        "return f64_min(1.0, f64(sent) / f64(size));",
        "return f64(sent) / f64(size);",
        "overrun",
    ),
    "integer_quotient": (
        "return f64_min(1.0, f64(sent) / f64(size));",
        "return f64_min(1.0, f64(sent / size));",
        "half",
    ),
}


def run(argv, *, data=None, binary=False):
    command = list(map(str, argv))
    proc = subprocess.run(command, cwd=HERE, input=data, text=not binary,
                          capture_output=True, timeout=300)
    if proc.returncode:
        stdout = proc.stdout.decode(errors="replace") if binary else proc.stdout
        stderr = proc.stderr.decode(errors="replace") if binary else proc.stderr
        raise RuntimeError(f"exit {proc.returncode}: {shlex.join(command)}\n{stdout}{stderr}")
    return proc.stdout


def pinned_source(args):
    if args.lair_git is not None:
        blob = run(["git", "-C", args.lair_git, "show", f"{COMMIT}:{SOURCE.as_posix()}"], binary=True)
    else:
        path = args.lair_copy
        blob = (path / SOURCE if path.is_dir() else path).read_bytes()
    digest = hashlib.sha256(blob).hexdigest()
    if digest != SHA256:
        raise RuntimeError(f"{SOURCE}: full blob SHA-256 {digest}; expected {SHA256} at {COMMIT}")
    line = blob.decode("utf-8").splitlines()[57]
    declaration = "export function uploadRatio(item: UploadItem): number"
    if not line.startswith(declaration + " {"):
        raise RuntimeError("expected the pinned uploadRatio declaration at line 58")
    # Erase only the TypeScript declaration syntax and retain the original body.
    return "function uploadRatio(item)" + line[len(declaration):]


def seeded_cases(seed, count):
    rng = random.Random(seed)
    for index in range(count):
        size = rng.getrandbits(53)
        sent = rng.getrandbits(53)
        done = bool(rng.getrandbits(1))
        kind = index % 8
        if kind == 1:
            size = 0
        elif kind == 2:
            size = max(1, size)
            sent = size - 1
        elif kind == 3:
            sent = size
        elif kind == 4:
            size = min(size, MAX_BYTES - 1)
            sent = size + 1
        elif kind == 5:
            size = rng.randrange(2, 1025)
            sent = rng.randrange(size)
        elif kind == 6:
            size = MAX_BYTES - rng.randrange(1024)
            sent = MAX_BYTES - rng.randrange(1024)
        elif kind == 7:
            sent = 0
        yield size, sent, done


def payload(cases):
    return "".join(f"{size} {sent} {str(done).lower()}\n" for size, sent, done in cases)


def evaluate_oracle(source, cases):
    results = run(["node", HERE / "oracle.mjs"],
                  data=json.dumps({"source": source, "cases": cases})).splitlines()
    if len(results) != len(cases) or any(not re.fullmatch(r"[0-9a-f]{16}", bits) for bits in results):
        raise RuntimeError("invalid JS oracle output")
    for (name, _, expected), actual in zip(FIXED, results):
        if actual != expected:
            raise RuntimeError(f"JS fixed witness {name}: expected {expected}, got {actual}")
    return results


def build(work, backend, compiler, rustc, mutant=None):
    output = work / (backend if mutant is None else f"{backend}-{mutant}")
    output.mkdir()
    root = HERE / "root.pruv"
    manifest = HERE / "pruv.json"
    if mutant is not None:
        original, replacement, _ = MUTANTS[mutant]
        source = root.read_text(encoding="utf-8")
        if source.count(original) != 1:
            raise RuntimeError(f"{mutant}: expected one mutation site")
        root = output / "root.pruv"
        root.write_text(source.replace(original, replacement), encoding="utf-8")
        manifest = Path(shutil.copyfile(manifest, output / "pruv.json"))
    llvm = backend == "llvm"
    bindings = output / "solution.rs"
    artifact = output / "solution.ll" if llvm else bindings
    command = [compiler, root, "--manifest", manifest, "--backend", backend,
               "--proof-cache", work / "proof", "--module-cache", work / "modules",
               "--emit", "ll" if llvm else "rs", "-o", artifact]
    if llvm:
        command += ["--rust-bindings", bindings]
    if mutant is not None:
        # Deliberately wrong bodies are executed to require an observable mutant kill.
        command += ["--no-verify"]
    run(command)
    link = []
    if llvm:
        sys.path.insert(0, str(REPO / "tests"))
        from llvm_lto import bench_link_args, plan

        clang = shutil.which(os.environ.get("CLANG", "clang"))
        if clang is None:
            raise RuntimeError("clang missing; set CLANG or put clang on PATH")
        mode = plan(rustc, clang)
        if mutant is None:
            label = f"ThinLTO with {mode['clang']}" if "clang" in mode else f"object link ({mode['reason']})"
            print(f"LLVM host: {label}", flush=True)
        link = bench_link_args(clang, artifact, REPO / "pruvc/runtime.c", rustc=rustc)
    harness = shutil.copyfile(HERE / "harness.rs", output / "harness.rs")
    shutil.copyfile(HERE / "hand/attachratio.rs", output / "hand.rs")
    exe = output / "runner"
    run([rustc, "--edition=2021", "-O", harness, "-o", exe, *link])
    return exe


def read_lanes(exe, cases):
    lines = run([exe], data=payload(cases)).splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"{exe}: expected {len(cases)} rows, got {len(lines)}")
    rows = [line.split() for line in lines]
    if any(len(row) != 2 or any(not re.fullmatch(r"[0-9a-f]{16}", value) for value in row) for row in rows):
        raise RuntimeError(f"{exe}: invalid hand/port bit output")
    return rows


def judge(exe, backend, cases, expected):
    differences = 0
    for index, (case, bits, row) in enumerate(zip(cases, expected, read_lanes(exe, cases))):
        for lane, actual in zip(("hand", backend), row):
            if actual != bits:
                if differences < 10:
                    witness = FIXED[index][0] if index < len(FIXED) else f"case {index}"
                    print(f"{lane} {witness} {case}: JS={bits} actual={actual}", file=sys.stderr)
                differences += 1
    print(f"rs/{backend}: {len(cases)} cases per lane, {differences} bit differences", flush=True)
    return differences == 0


def judge_mutants(work, backend, compiler, rustc, expected):
    witnesses = {name: (case, bits) for (name, case, _), bits in zip(FIXED, expected)}
    for mutant, (_, _, witness) in MUTANTS.items():
        exe = build(work, backend, compiler, rustc, mutant)
        case, bits = witnesses[witness]
        (hand, actual), = read_lanes(exe, [case])
        if hand != bits or actual == bits:
            raise RuntimeError(f"rs/{backend} {mutant} at {witness}: JS={bits} hand={hand} mutant={actual}")
        print(f"rs/{backend} {mutant}: killed at {witness} (JS {bits}, mutant {actual})", flush=True)


def time_lane(exe, lane, data, work, repeat):
    rss_file = work / "rss"
    if sys.platform == "linux":
        prefix = ["/usr/bin/time", "-f", "%M", "-o", rss_file]
    elif sys.platform == "darwin":
        prefix = ["/usr/bin/time", "-l"]
    else:
        raise RuntimeError("smoke needs Linux or the authorized macOS fallback")
    command = [*prefix, exe, lane, repeat]
    proc = subprocess.run(list(map(str, command)), input=data, text=True,
                          capture_output=True, timeout=300)
    if proc.returncode:
        raise RuntimeError(f"smoke {exe}/{lane} exit {proc.returncode}\n{proc.stderr}")
    if sys.platform == "linux":
        rss = int(rss_file.read_text(encoding="utf-8"))
    else:
        rss_bytes = re.search(r"^\s*(\d+)\s+maximum resident set size\s*$", proc.stderr, re.M)
        if rss_bytes is None:
            raise RuntimeError("could not read macOS peak RSS")
        rss = int(rss_bytes[1]) / 1024
    ns, allocations, heap, extra_heap, checksum = proc.stdout.split()
    return float(ns), int(allocations), int(heap), int(extra_heap), rss, checksum


def smoke(executables, cases, expected, rounds, work):
    lanes = ("hand", *BACKENDS)
    fixtures = cases[:4096]
    empty = [(0, sent, done) for _, sent, done in fixtures]
    cells = {
        "mixed": (fixtures, expected[:len(fixtures)]),
        "entry_empty": (empty, [ONE if done else ZERO for _, _, done in empty]),
    }
    repeat = 4000
    gaps = []
    for cell, (inputs, bits) in cells.items():
        checksum_value = sum(int(value, 16) for value in bits) * repeat
        checksum = f"{checksum_value & ((1 << 64) - 1):016x}"
        data = payload(inputs)
        samples = {lane: [] for lane in lanes}
        for round_index in range(rounds):
            rotation = round_index // 2 % len(lanes)
            order = lanes[rotation:] + lanes[:rotation]
            if round_index % 2:
                order = order[::-1]
            for lane in order:
                exe = executables["rust" if lane == "hand" else lane]
                measurement = time_lane(exe, "hand" if lane == "hand" else "pruv", data, work, repeat)
                if measurement[-1] != checksum:
                    raise RuntimeError(f"smoke {cell}/{lane}: expected checksum {checksum}, got {measurement[-1]}")
                samples[lane].append(measurement)
        hand_ns = statistics.median(sample[0] for sample in samples["hand"])
        print(f"smoke {cell}: {len(inputs)} predecoded cases x {repeat}, {rounds} alternating runs")
        for lane, measurements in samples.items():
            ns_values, allocations, heap, extra_heap, rss, _ = zip(*measurements)
            ns = statistics.median(ns_values)
            ratio = ns / hand_ns
            delta = f", entry overhead vs hand {ns - hand_ns:+.3f} ns/call" if cell == "entry_empty" else ""
            print(f"  {lane}: median {ns:.3f} ns/call ({ratio:.3f}x hand){delta}, "
                  f"max allocations {max(allocations)}, max peak heap {max(heap)} B "
                  f"(+{max(extra_heap)} B during loop), max RSS {max(rss):.0f} KiB")
            print("    ns/call by round: " + ", ".join(f"{sample:.3f}" for sample in ns_values))
            if lane != "hand" and ratio > 1:
                gaps.append((cell, lane, ratio, ns - hand_ns))
    if gaps:
        print("| Smoke cell | Lane | Over hand | Delta (ns/call) | Follow-up |")
        print("|---|---|---:|---:|---|")
        for cell, lane, ratio, delta in gaps:
            follow_up = "Investigate generated code and entry checks" if ratio >= 1.5 else "Record smoke result"
            print(f"| {cell} | rs/{lane} | {ratio:.3f}x | {delta:+.3f} | {follow_up} |")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sources = parser.add_mutually_exclusive_group(required=True)
    sources.add_argument("--lair-git", type=Path, metavar="REPO", help="read the pinned Git blob")
    sources.add_argument("--lair-copy", type=Path, metavar="PATH", help="use a full file or Lair export")
    parser.add_argument("--seed", type=lambda s: int(s, 0), default=SEED)
    parser.add_argument("--random", type=int, default=20_000, metavar="COUNT")
    parser.add_argument("--oracle-only", action="store_true", help="check the pin, extraction and JS witnesses only")
    parser.add_argument("--smoke", type=int, metavar="ROUNDS", help="time only after both lanes and mutants pass")
    args = parser.parse_args()
    if args.random < 20_000:
        parser.error("--random requires at least 20000 seeded cases")
    if args.smoke is not None and (args.smoke < 5 or args.oracle_only):
        parser.error("--smoke requires at least five rounds and both verified lanes")

    source = pinned_source(args)
    cases = [case for _, case, _ in FIXED]
    cases.extend(seeded_cases(args.seed, args.random))
    expected = evaluate_oracle(source, cases)
    print(f"JS pin {COMMIT}: {len(FIXED)} fixed + {args.random} seeded cases (seed {args.seed:#x})", flush=True)
    if args.oracle_only:
        return 0

    compiler = Path(os.environ.get("PRUVC_RS", REPO / "pruvc-rs/target/release/pruvc")).expanduser().resolve()
    if not compiler.is_file():
        raise RuntimeError(f"release compiler missing: {compiler}; set PRUVC_RS to a built release pruvc")
    rustc = shutil.which(os.environ.get("RUSTC", "rustc"))
    if rustc is None:
        raise RuntimeError("rustc missing; set RUSTC or put rustc on PATH")
    ir_tool = compiler.with_name("pruvc-ir-tool")
    if ir_tool.is_file():
        os.environ.setdefault("PRUV_IR_TOOL", str(ir_tool))
    with tempfile.TemporaryDirectory(prefix="agz_", dir="/tmp") as temp:
        work = Path(temp)
        print(f"Temporary workspace (removed on exit): {work}", flush=True)
        os.environ["TMPDIR"] = temp
        passed = {}
        for backend in BACKENDS:
            try:
                exe = build(work, backend, compiler, rustc)
                if judge(exe, backend, cases, expected):
                    judge_mutants(work, backend, compiler, rustc, expected)
                    passed[backend] = exe
            except (OSError, RuntimeError, ValueError, subprocess.SubprocessError) as error:
                print(f"rs/{backend}: {error}", file=sys.stderr, flush=True)
        if len(passed) != len(BACKENDS):
            return 1
        if args.smoke is not None:
            smoke(passed, cases, expected, args.smoke, work)
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, RuntimeError, ValueError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
