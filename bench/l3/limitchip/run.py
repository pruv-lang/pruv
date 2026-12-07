#!/usr/bin/env python3
"""Check Lair status-bar decisions, source mutants and perf smoke."""
import argparse
from collections import Counter
from itertools import product
import json
import os
from pathlib import Path
from random import Random
import shutil
import struct
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto

CELLS = ("chip_view", "context_view", "running_rows", "limit_level")
MUTANTS = (
    ("warn_edge", "used_pct >= 80", "used_pct > 80"),
    ("danger_edge", "used_pct >= 100", "used_pct > 100"),
    ("chip_scope", "if !win.has_scope {", "if true {"),
    ("chip_passed", "if !win.passed {", "if true {"),
    ("chip_min", "level_rank(level) > level_rank(worst)", "level_rank(level) < level_rank(worst)"),
    ("chip_extra", "if !base { return EmptyKind::Extra; }", "if !base { return EmptyKind::Unknown; }"),
    ("chip_checking", "if checking { return EmptyKind::Checking; }", "if checking && !error { return EmptyKind::Checking; }"),
    ("acct_login", "if f.logging_in {", "if f.logging_in && !f.needs_login {"),
    ("acct_stale_window", "if f.top_found {", "if f.top_found && !f.error {"),
    ("acct_reset", "return AcctCode::EmptyWindows;", "return AcctCode::NoValue;"),
    ("top_scopes", "(scoped && !win.has_scope)", "(false && !win.has_scope)"),
    ("top_ties", "win.pct_order > pct", "win.pct_order >= pct"),
    ("rows_order", ".at_ms < vec_get", ".at_ms > vec_get"),
    ("rows_ties", ".at_ms < vec_get", ".at_ms <= vec_get"),
    ("rows_active", "if row.active {", "if !row.active {"),
    ("status_stop", "f.status == SessionStatus::Stopping", "f.status == SessionStatus::Stopping && !f.summarizing"),
    ("status_asking", "if f.asking {", "if !f.asking {"),
    ("context_cap", "tokens >= 250000", "tokens > 250000"),
    ("context_warn", "limit_known && tokens >= limit", "limit_known && tokens > limit"),
    ("context_compact", "if can_compact {", "if !can_compact {"),
)


def run(command, *, payload=None, check=True):
    result = subprocess.run(list(map(str, command)), cwd=HERE, input=payload,
                            text=True, capture_output=True, timeout=240)
    if check and result.returncode:
        raise RuntimeError(f"{command}\n{result.stdout}\n{result.stderr}")
    return result


def generate():
    rng = Random(514252)
    cases = []
    flags = (False, True)
    percentages = (0, 79, 79.5, 79.999, 80, 80.2, 80.9, 99.99, 100, 100.9, 130, 2**32 - 1)
    states = ("idle", "running", "stopping", "waiting-approval")
    win_sets = [
        [], [(120, True, False)], [(120, False, True)], [(100, False, False)],
        [(80, False, False), (100, False, False)],
        [(120, False, True), (79.5, False, False)],
        [(100, True, False), (80, False, True)],
        [(80, False, True), (80, False, True)],
        [(80.2, False, False), (80.9, False, False)],
        [(80, False, False)] * 63 + [(100, False, False)],
    ]

    def add(op, *args):
        cases.append({"op": op, "args": args})

    for pct in percentages:
        add("level", pct)
    for items in win_sets:
        add("top", items)
    for items, (base, checking, error) in product(win_sets, product(flags, repeat=3)):
        add("chip", items, base, checking, error, False, None)
    add("chip", [], False, False, False, True, None)
    add("chip", [], True, False, False, False, [[(120, False, True)], False])
    add("chip", [], True, False, False, False, [[], True])
    for login, (required, available, checking, error), items in product(
        ("absent", "failed", "pending"), product(flags, repeat=4), win_sets
    ):
        add("acct", login, required, available, items, checking, error)
    for state, facts in product(states, product(flags, repeat=3)):
        add("status", state, *facts)
    for tokens, limit, can_compact in product(
        (0, 1, 119999, 120000, 120001, 249999, 250000, 250001, 2**53 - 1),
        (None, 0, 120000, 250000, 300000), flags
    ):
        add("context", tokens, limit, can_compact)
    add("rows", [])
    add("rows", [(0, 2000, "running", False, False, 0), (1, 2000, "stopping", False, False, 0),
                 (2, 3000, "idle", False, False, 1), (3, 4000, "waiting-approval", False, False, 0),
                 (4, 1000, "idle", True, False, 0), (5, 0, "idle", False, True, 0)])
    add("rows", [(0, 0, "idle", False, False, 0)] * 64)
    add("rows", [(i, i, "running", False, False, 0) for i in range(64)])
    for _ in range(150):
        items = [(rng.choice(percentages), rng.choice(flags), rng.choice(flags))
                 for _ in range(rng.randrange(11))]
        add("top", items)
        add("chip", items, *rng.choices(flags, k=4), None)
        add("level", rng.randrange(150) + rng.random())
        add("context", rng.randrange(350000), rng.choice((None, rng.randrange(350000))), rng.choice(flags))
        add("rows", [(i, rng.randrange(12) * 1000, rng.choice(states),
                      rng.randrange(5) == 0, rng.randrange(5) == 0, rng.randrange(3) - 1)
                     for i in range(rng.randrange(65))])
    return cases


def packet(case):
    op, args = case["op"], case["args"]
    if op == "level":
        fields = [int(args[0])]
    elif op in ("chip", "top"):
        items = args[0]
        fields = [len(items)]
        for pct, passed, scoped in items:
            order = int.from_bytes(struct.pack(">d", max(0.0, pct)), "big")
            fields.extend((int(pct), passed, scoped, order))
        if op == "chip":
            fields.extend(args[1:4])
    elif op == "acct":
        login, required, available, items, checking, error = args
        top = max((w for w in items if not w[1]), key=lambda w: (not w[2], w[0]), default=None)
        fields = [login not in ("absent", "failed"), required or not available,
                  top is not None, int(top[0]) if top else 0, checking, error, bool(items)]
    elif op == "rows":
        fields = [len(args[0])]
        for id_, at, status, summarizing, compacting, delegating in args[0]:
            active = status in ("running", "stopping") or summarizing or compacting or delegating > 0
            fields.extend((id_, at, active))
    elif op == "context":
        tokens, limit, can_compact = args
        fields = [tokens, limit is not None, 0 if limit is None else limit, can_compact]
    elif op == "status":
        fields = args
    else:
        raise ValueError(op)
    return " ".join([op, *(str(value).lower() for value in fields)])


def oracle(scratch, lair_copy):
    cases = generate()
    path = scratch / "cases.json"
    path.write_text(json.dumps(cases, allow_nan=False), encoding="utf-8")
    lines = run(["node", HERE / "judge.mjs", HERE / "lair-lines.json", lair_copy, path]).stdout.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"Judge returned {len(lines)} results for {len(cases)} cases")
    expected = [json.loads(line) for line in lines]
    return cases, expected, "\n".join(map(packet, cases)) + "\n"


def build(backend, folder, source=None):
    folder.mkdir()
    root = HERE / "root.pruv"
    if source is not None:
        root = folder / "root.pruv"
        root.write_text(source, encoding="utf-8")
        shutil.copyfile(HERE / "pruv.json", root.with_name("pruv.json"))
    compiler = os.environ.get("PRUVC_RS") or REPO / "pruvc-rs/target/release/pruvc"
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    clang = os.environ.get("CLANG", "clang")
    binding = folder / "solution.rs"
    ir = folder / "solution.ll"
    command = [compiler, root, "--manifest", root.with_name("pruv.json"), "--backend", backend]
    if backend == "llvm":
        command.extend(["--emit", "ll", "-o", ir, "--rust-bindings", binding])
    else:
        command.extend(["--emit", "rs", "-o", binding])
    result = run(command, check=False)
    if result.returncode:
        return None, result.stdout + result.stderr
    extra, cfg = [], []
    if backend == "llvm":
        plan = llvm_lto.plan(rustc, clang)
        print("rs/llvm link: " + (f"ThinLTO ({plan['clang']})" if "clang" in plan
                                 else f"objects ({plan['reason']})"), flush=True)
        extra = llvm_lto.bench_link_args(clang, ir, REPO / "pruvc/runtime.c", rustc=rustc)
        cfg = ["--cfg", "pruv_llvm"]
    main = folder / "main.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                    .replace("@SOL@", str(binding))
                    .replace("@HAND@", str(HERE / "hand/limitchip.rs")), encoding="utf-8")
    executable = folder / "runner"
    run([rustc, "--edition=2021", "-O", *cfg, main, "-o", executable, *extra])
    return executable, ""


def compare(executable, data, *, mutant=False):
    cases, expected, payload = data
    actual = run([executable, "cases"], payload=payload).stdout.splitlines()
    if len(actual) != len(cases):
        raise RuntimeError(f"Runner returned {len(actual)} results for {len(cases)} cases")
    differences = []
    for case, (_, want), line in zip(cases, expected, actual):
        hand, pruv = line.split("\t")
        if not mutant and hand != want:
            differences.append(("hand", case, want, hand))
        if pruv != want:
            differences.append(("pruv", case, want, pruv))
    return differences


def cases_mode(scratch, data):
    cases, expected, _ = data
    known = Counter(case["op"] for case, (pin, spec) in zip(cases, expected) if pin != spec)
    failed = False
    for backend in ("rust", "llvm"):
        executable, error = build(backend, scratch / backend)
        if error:
            raise RuntimeError(error)
        diff = compare(executable, data)
        print(f"rs/{backend}: {len(cases)} hand, {len(cases)} Pruv, {len(diff)} unexplained differences", flush=True)
        for item in diff[:8]:
            print(item)
        failed |= bool(diff)
    print("Cases by entry:", dict(sorted(Counter(case["op"] for case in cases).items())))
    print("Known pinned/spec differences:", dict(sorted(known.items())))
    return failed


def verification_failure(error):
    for line in error.splitlines():
        try:
            diagnostic = json.loads(line)
        except ValueError:
            continue
        if isinstance(diagnostic, dict) and diagnostic.get("stage") == "verify":
            return True
    return False


def mutants_mode(scratch, data):
    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    killed = 0
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise RuntimeError(f"Stale mutant {name}")
        executable, error = build("rust", scratch / name, source.replace(old, new, 1))
        if verification_failure(error):
            status = "killed by verification"
            killed += 1
        elif error:
            status = f"build failure (uncounted): {error}"
        else:
            diff = compare(executable, data, mutant=True)
            status = f"killed by {len(diff)} cases" if diff else "SURVIVED"
            killed += bool(diff)
        print(f"{name}: {status}", flush=True)
    print(f"Mutants killed: {killed}/{len(MUTANTS)}")
    return killed != len(MUTANTS)


def ratio(hand, pruv):
    return f"{pruv / hand:.6f}x" if hand else "1.000000x (0/0)" if not pruv else "inf"


def perf_mode(scratch, args):
    print(f"Perf smoke: {args.rounds} rounds; ns and Rust allocation count; ratios Pruv/hand")
    for backend in (("rust", "llvm") if args.backend is None else (args.backend,)):
        executable, error = build(backend, scratch / backend)
        if error:
            raise RuntimeError(error)
        for cell in (CELLS if args.cell is None else (args.cell,)):
            samples = {}
            for lane in (("hand", "pruv") if args.lane is None else (args.lane,)):
                command = [executable, "perf", cell, lane, args.rounds]
                if args.rss:
                    command = ["/usr/bin/time", "-v", *command]
                result = run(command)
                if args.rss:
                    rss = [l.split()[-1] for l in result.stderr.splitlines() if "Maximum resident" in l]
                    print(f"rs/{backend} {cell} {lane}: max RSS {rss[0]} KB", flush=True)
                ns, allocations, checksum = map(int, result.stdout.split())
                samples[lane] = ns, allocations, checksum
                print(f"rs/{backend} {cell} {lane}: {ns} ns, {allocations} allocs", flush=True)
            if len(samples) == 2:
                h_ns, h_alloc, h_check = samples["hand"]
                p_ns, p_alloc, p_check = samples["pruv"]
                if h_check != p_check:
                    raise RuntimeError(f"Smoke checksum mismatch: {backend}/{cell}: {h_check} != {p_check}")
                print(f"rs/{backend} {cell}: time={ratio(h_ns, p_ns)} memory={ratio(h_alloc, p_alloc)}", flush=True)
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("cases", "mutants", "perf"))
    parser.add_argument("--lair-copy", type=lambda value: Path(value).resolve(), default=HERE / "_lair")
    parser.add_argument("--rounds", type=int, default=7)
    parser.add_argument("--backend", choices=("rust", "llvm"))
    parser.add_argument("--cell", choices=CELLS)
    parser.add_argument("--lane", choices=("hand", "pruv"))
    parser.add_argument("--rss", action="store_true", help="measure the harness with GNU /usr/bin/time -v")
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    if args.mode != "perf" and any((args.backend, args.cell, args.lane, args.rss)):
        parser.error("--backend, --cell, --lane and --rss require perf")
    with tempfile.TemporaryDirectory(prefix=".limitchip-", dir=HERE) as temp:
        scratch = Path(temp)
        os.environ["TMPDIR"] = temp
        os.environ["LC_ALL"] = "C"
        tempfile.tempdir = temp
        if args.mode == "perf":
            return perf_mode(scratch, args)
        data = oracle(scratch, args.lair_copy)
        if args.mode == "mutants":
            executable, error = build("rust", scratch / "baseline")
            if error:
                raise RuntimeError(error)
            if diff := compare(executable, data):
                raise RuntimeError(f"Baseline differs: {diff[:8]}")
            return mutants_mode(scratch, data)
        return cases_mode(scratch, data)


if __name__ == "__main__":
    sys.exit(main())
