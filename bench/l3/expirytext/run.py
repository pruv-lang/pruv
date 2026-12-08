#!/usr/bin/env python3
"""Compare the pinned Lair decisions with hand Rust and the two rs backends."""
import argparse
from collections import Counter
from itertools import product
import json
import os
from pathlib import Path
from random import Random
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto

SOURCE = Path("src/renderer/expiry-ui.ts")
COMMIT = "5f14b25b"
BACKENDS = ("rust", "llvm")
HAND_ONLY = {"rust": frozenset("F"), "llvm": frozenset("FP")}
MUTANTS = (
    ("margin", "return 500;", "return 499;"),
    ("minute", "return 60000;", "return 60001;"),
    ("resync", "return 30000;", "return 30001;"),
    ("ceil_exact", "usize((at - now - 1) / minute() + 1)", "usize((at - now) / minute()) + 1"),
    ("floor", "return usize((at - now - 1) / minute() + 1);",
     "if at - now < minute() { return 1; } return usize((at - now) / minute());"),
    ("past", "if at <= now { return 1; }", "if at <= now { return 2; }"),
    ("minute_edge", "if minutes < 60 { return LeftBucket::Minutes(minutes)", "if minutes <= 60 { return LeftBucket::Minutes(minutes)"),
    ("minute_count", "LeftBucket::Minutes(minutes);", "LeftBucket::Minutes(minutes + 1);"),
    ("hour_count", "LeftBucket::Hours(minutes / 60);", "LeftBucket::Hours(minutes / 61);"),
    ("hour_edge", "if minutes < 180 { return LeftBucket::Hours", "if minutes <= 180 { return LeftBucket::Hours"),
    ("today", "return LeftBucket::Today;", "return LeftBucket::Tomorrow;"),
    ("tomorrow", "return LeftBucket::Tomorrow;", "return LeftBucket::Today;"),
    ("boundary", "179 * minute()", "178 * minute()"),
    ("midnight", "if next_midnight < hour_boundary", "if next_midnight > hour_boundary"),
    ("due_edge", "if at > since { return at; }", "if at >= since { return at; }"),
    ("wake_edge", "return at <= woke", "return at < woke"),
    ("hour_duration", "base + 3600000", "base + 3599999"),
    ("week_duration", "base + 7 * 86400000", "base + 6 * 86400000"),
    ("future_edge", "if at > now {", "if at >= now {"),
)

def run(command, *, payload=None, check=True):
    result = subprocess.run(list(map(str, command)), cwd=HERE, input=payload, text=True,
                            capture_output=True, timeout=240)
    if check and result.returncode:
        raise RuntimeError(f"{command}\n{result.stdout}\n{result.stderr}")
    return result



def generate():
    cases = []

    def add(op, *args):
        cases.append({"op": op, "args": args})

    minute = 60_000
    day = 86_400_000
    midnight = 1_709_251_200_000  # 2024-03-01 00:00Z
    add("L")
    for flag in range(5):
        add("E", flag, 0)
    for flag, expiry in product(range(5), repeat=2):
        add("F", flag, expiry)
        add("T", flag, expiry)
    for now, minutes, edge in product(
        [midnight - 1, midnight, midnight + day - 179 * minute - 1],
        [-1, 0, 1, 58, 59, 60, 61, 119, 120, 178, 179, 180, 1440, 2880],
        [-1, 0, 1],
    ):
        at = now + minutes * minute + edge
        add("B", False, at, now)
        add("N", at, now)
    add("B", True, midnight - 1, midnight)
    for delta in [-1, 0, 1, 29_999, 30_000, 30_001]:
        add("D", midnight + delta, midnight)
        for woke in [-1, 0, 1, 29_999, 30_000, 30_001]:
            add("I", midnight + delta, midnight, midnight + woke)

    customs = [
        ("2024-02-29", "23:59"), ("2023-02-29", "12:00"),
        ("2024-13-01", "00:00"), ("2024-01-32", "00:00"),
        ("2024-00-00", "00:00"), ("2024-03-01", "24:00"),
        ("2024-03-01", "23:60"), ("2024-03-01", "00:00"),
        ("2024-03-01", "00:01"), ("0099-01-01", "00:00"),
        ("", ""), ("2024-3-01", "01:00"), ("2024-03-01", "1:00"),
        ("202x-03-01", "12:00"), ("2024/03-01", "12:00"),
        ("2024-03-01", "12.00"), ("2024-03-01\n", "12:00"),
        ("2024-03-01", "12:00\n"), ("２０２４-03-01", "12:00"),
        ("2024-03-01", "١٢:00"),
    ]
    for date, clock in customs:
        add("P", date, clock)
        add("R", 7, None, midnight - day, date, clock)
        add("R", 7, None, midnight, date, clock)

    for key, picked, now in product(
        range(8),
        [None, 0, midnight - 7 * day, midnight - 60 * minute, midnight - 1, midnight + 1],
        [midnight, midnight + day - minute, midnight + day - 1],
    ):
        add("R", key, picked, now, "2024-03-02", "00:00")
    rng = Random(51425)
    for _ in range(120):
        now = midnight + rng.randrange(-2 * day, 2 * day)
        at = now + rng.randrange(-minute, 4 * day)
        add("B", rng.randrange(8) == 0, at, now)
        add("N", at, now)
        since = at + rng.randrange(-50_000, 50_000)
        add("D", at, since)
        add("I", at, since, since + rng.randrange(-50_000, 50_000))
        picked = rng.choice([None, now + rng.randrange(-8 * day, day)])
        date = f"2024-{rng.randrange(1, 15):02}-{rng.randrange(1, 34):02}"
        clock = f"{rng.randrange(26):02}:{rng.randrange(62):02}"
        add("P", date, clock)
        add("R", rng.randrange(8), picked, now, date, clock)
    return cases


def oracle(scratch, lair_copy):
    cases = generate()
    data = scratch / "cases.json"
    data.write_text(json.dumps(cases), encoding="utf-8")
    source = lair_copy / SOURCE
    result = run(["node", "--experimental-vm-modules", HERE / "judge.mjs", HERE / "lair-lines.json", source, data])
    rows = [json.loads(line) for line in result.stdout.splitlines()]
    if len(rows) != len(cases):
        raise RuntimeError(f"Judge returned {len(rows)} results for {len(cases)} cases")
    return cases, [row[0] for row in rows], "\n".join(row[1] for row in rows) + "\n"

def build(backend, folder, source=None):
    folder.mkdir()
    if backend == "llvm":
        # Keep the parser type-checked but omit its unsupported host ABI.
        source = (HERE / "root.pruv").read_text() if source is None else source
        source = source.replace("pub fn parse_custom(", "fn parse_custom(", 1)
    if source is None:
        root = HERE / "root.pruv"
    else:
        root = folder / "root.pruv"
        root.write_text(source, encoding="utf-8")
        shutil.copyfile(HERE / "pruv.json", folder / "pruv.json")
    compiler = os.environ.get("PRUVC_RS", default_compiler())
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    binding = folder / "solution.rs"
    ir = folder / "solution.ll"
    command = [compiler, root, "--manifest", root.with_name("pruv.json"), "--backend", backend,
               "--emit", "ll" if backend == "llvm" else "rs", "-o", ir if backend == "llvm" else binding]
    if backend == "llvm":
        command.extend(["--rust-bindings", binding])
    result = run(command, check=False)
    if result.returncode:
        return None, result.stdout + result.stderr
    extra = []
    if backend == "llvm":
        extra = llvm_lto.bench_link_args(os.environ.get("CLANG", "clang"), ir,
                                        REPO / "pruvc/runtime.c", rustc=rustc)
    main = folder / "main.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                    .replace("@SOL@", str(binding))
                    .replace("@HAND@", str(HERE / "hand/expirytext.rs")), encoding="utf-8")
    executable = folder / "runner"
    run([rustc, "--edition=2021", "--check-cfg=cfg(pruv_llvm)",
         *(["--cfg", "pruv_llvm"] if backend == "llvm" else []), "-O", main, "-o", executable, *extra])
    return executable, ""


def compare(executable, data, backend, *, mutant=False):
    cases, expected, payload = data
    actual = run([executable, "cases"], payload=payload).stdout.splitlines()
    if len(actual) != len(cases):
        raise RuntimeError(f"Runner returned {len(actual)} results for {len(cases)} cases")
    differences = []
    for case, want, line in zip(cases, expected, actual):
        hand, pruv = line.split("\t")
        if not mutant and hand != want:
            differences.append(("hand", case, want, hand))
        port_expected = "-" if case["op"] in HAND_ONLY[backend] else want
        if pruv != port_expected:
            differences.append(("pruv", case, port_expected, pruv))
    return differences


def cases_mode(scratch, data):
    counts = Counter(case["op"] for case in data[0])
    failed = False
    for backend in BACKENDS:
        executable, error = build(backend, scratch / backend)
        if error:
            print(f"rs/{backend}: {error}", flush=True)
            failed = True
            continue
        off = sum(counts[op] for op in HAND_ONLY[backend])
        differences = compare(executable, data, backend)
        print(f"rs/{backend}: {len(data[0])} hand, {len(data[0]) - off} port, "
              f"{off} hand-only, {len(differences)} unexplained differences, 0 KD", flush=True)
        print(dict(sorted(counts.items())), flush=True)
        for difference in differences[:8]:
            print(difference, flush=True)
        failed |= bool(differences)
    return failed


def proof_rejected(error):
    for line in error.splitlines():
        try:
            diagnostic = json.loads(line)
        except ValueError:
            continue
        if diagnostic.get("stage") == "verify" and diagnostic.get("code") == "ensures":
            return True
    return False


def mutants_mode(scratch, data):
    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    killed = 0
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise RuntimeError(f"Stale mutant {name}")
        executable, error = build("rust", scratch / name, source.replace(old, new, 1))
        if proof_rejected(error):
            status = "killed by postcondition"
            killed += 1
        elif error:
            status = f"build failure, not counted: {error}"
        else:
            differences = compare(executable, data, "rust", mutant=True)
            status = f"killed by {len(differences)} cases" if differences else "SURVIVED"
            killed += bool(differences)
        print(f"{name}: {status}", flush=True)
    print(f"Mutants killed: {killed}/{len(MUTANTS)}", flush=True)
    return killed != len(MUTANTS)



def default_compiler():
    local = HERE / ".build/target/release/pruvc"
    return local if local.is_file() else REPO / "pruvc-rs/target/release/pruvc"


def smoke_sample(executable, cell, lane, rounds):
    result = run([executable, "perf", cell, lane, rounds])
    ns, alloc, checksum = map(int, result.stdout.split())
    return ns, alloc, checksum


def ratio(hand, pruv):
    return f"{pruv / hand:.6f}x" if hand else "1.000000x" if not pruv else "∞"


def perf_mode(scratch, rounds):
    failed = False
    for backend in BACKENDS:
        executable, error = build(backend, scratch / backend)
        if error:
            print(f"rs/{backend}: {error}", flush=True)
            failed = True
            continue
        if backend == "llvm":
            rustc = os.environ.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
            plan = llvm_lto.plan(str(rustc), os.environ.get("CLANG", "clang"))
            print(f"smoke rs/llvm link: {plan.get('reason', 'ThinLTO')}", flush=True)
        for cell in ("left_bucket", "next_text_change", "is_due", "resolve_expiry"):
            ht, ha, hc = smoke_sample(executable, cell, "hand", rounds)
            pt, pa, pc = smoke_sample(executable, cell, "pruv", rounds)
            if hc != pc:
                raise RuntimeError(f"Smoke checksum mismatch rs/{backend}/{cell}: {hc} != {pc}")
            print(f"smoke rs/{backend} {cell}: time {ratio(ht, pt)} ({ht}/{pt} ns hand/pruv), "
                  f"memory alloc {ratio(ha, pa)} ({ha}/{pa})", flush=True)
    return failed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["cases", "mutants", "perf"])
    parser.add_argument("--lair-copy", type=lambda path: Path(path).resolve(), default=HERE / "_lair")
    parser.add_argument("--rounds", type=int, default=7)
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    with tempfile.TemporaryDirectory(prefix=".expirytext-", dir=HERE) as temp:
        os.environ.update(TMPDIR=temp, LC_ALL="C", TZ="UTC")
        tempfile.tempdir = temp
        scratch = Path(temp)
        if args.mode == "perf":
            return perf_mode(scratch, args.rounds)
        data = oracle(scratch, args.lair_copy)
        return cases_mode(scratch, data) if args.mode == "cases" else mutants_mode(scratch, data)


if __name__ == "__main__":
    sys.exit(main())
