#!/usr/bin/env python3
"""Check the pinned Lair engine row and run proof mutants and perf smoke."""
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

PIN = HERE / "lair-lines.json"
BATCH = "batch_summary"
CELLS = ("switch_state", BATCH, "menu_state", "path_needed", "compare_of")
BACKENDS = ("rust", "llvm")
BATCH_ABI = "host entry crate::batch_summary has owned collections in its signature, which have no C ABI"
MUTANTS = (
    ("ignore_latest", "if !f.has_latest { return Compare::Unknown; }", ""),
    ("ignore_tag", "Some(tag) => { return tag; }", "Some(tag) => { return Compare::Newer; }"),
    ("ignore_newer", "if f.newer { return Compare::Newer; }", "if f.newer { return Compare::Same; }"),
    ("missing_path", "return missing ||", "return missing &&"),
    ("toggle_busy", "f.tools_open && !f.busy", "f.tools_open && f.busy"),
    ("toggle_backend", "&& !f.backend_unavailable", ""),
    ("toggle_only", "&& !f.only_engine_on", ""),
    ("switch_on", "on: f.on,", "on: !f.on,"),
    ("auto_owner", "show: by_app && auto_on", "show: auto_on"),
    ("auto_open", "&& update_open, included:", " , included:"),
    ("auto_default", "included_flag != IncludedFlag::False", "included_flag == IncludedFlag::True"),
    ("skip_updated", "updated = updated + 1", "updated = updated + 0"),
    ("swap_counts", "updated: updated, latest: latest", "updated: latest, latest: updated"),
    ("count_other", "if state == ItemState::Unverified", "if state == ItemState::Other"),
    ("guide_nullish", "if f.table_command_present {", "if f.table_command_nonempty {"),
    ("menu_batch", "&& !f.open_batch", ""),
    ("menu_recheck", "can_recheck: !f.install", "can_recheck: f.install"),
    ("manual_missing", "f.missing && f.manual_command_nonempty", "f.manual_command_nonempty"),
)


def run(command, *, payload=None, check=True):
    result = subprocess.run(list(map(str, command)), cwd=HERE, input=payload,
                            text=True, capture_output=True, timeout=240)
    if check and result.returncode:
        raise RuntimeError(f"{command}\n{result.stdout}\n{result.stderr}")
    return result


def generate():
    cases = []
    flags = (False, True)
    states = ("updated", "latest", "failed", "cancelled", "unverified", "running", "pending")

    def add(op, args):
        cases.append({"op": op, "args": args})

    for args in product(flags, (None, "newer", "same", "older", "unknown"), flags):
        add("compare_of", args)
    for args in product(flags, repeat=3):
        add("path_needed", args)
    for args in product(flags, repeat=5):
        add("switch_state", args)
    for args in product(flags, (None, *flags), flags, (None, *flags)):
        if args[1] is not None or args[3] is None:
            add("auto_state", args)
    commands = (None, "", "x")
    for args in product(("guide", "app", "other"), *([flags] * 4),
                        commands, commands, flags, (None, "x")):
        add("menu_state", args)
    add(BATCH, ())
    add(BATCH, tuple(reversed(states)))
    for state in states:
        for size in (1, 2, 31, 32):
            add(BATCH, (state,) * size)
    rng = Random(514252)
    for _ in range(400):
        add(BATCH, rng.choices(states, k=rng.randrange(33)))
    return cases


def tokens(case):
    op, args = case["op"], case["args"]
    if op == "menu_state":
        by, install, tools, batch, updates, table, fallback, missing, manual = args
        args = (by, install, tools, batch, updates, table is not None, bool(table),
                bool(fallback), missing, bool(manual))
    elif op == "auto_state":
        by_app, auto_on, update_open, included = args
        args = (by_app, bool(auto_on), update_open, included)
    values = ("-" if value is None else str(int(value)) if isinstance(value, bool) else value
              for value in args)
    return "\t".join((op, *values))


def oracle(scratch, lair_copy):
    cases = generate()
    path = scratch / "cases.json"
    path.write_text(json.dumps(cases, allow_nan=False), encoding="utf-8")
    expected = run(["node", HERE / "judge.mjs", PIN, lair_copy, path]).stdout.splitlines()
    if len(expected) != len(cases):
        raise RuntimeError(f"Judge returned {len(expected)} results for {len(cases)} cases")
    return cases, expected, "\n".join(map(tokens, cases)) + "\n"


def diagnostics(error):
    for line in error.splitlines():
        try:
            item = json.loads(line)
        except ValueError:
            continue
        if isinstance(item, dict):
            yield item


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

    def compile_pruv(path):
        command = [compiler, path, "--manifest", path.with_name("pruv.json"), "--backend", backend]
        if backend == "llvm":
            command.extend(["--emit", "ll", "-o", ir, "--rust-bindings", binding])
        else:
            command.extend(["--emit", "rs", "-o", binding])
        return run(command, check=False)

    batch = True
    result = compile_pruv(root)
    if result.returncode and backend == "llvm" and any(
        item.get("stage") == "codegen" and item.get("code") == "unsupported_type"
        and item.get("message") == BATCH_ABI for item in diagnostics(result.stderr + result.stdout)
    ):
        print(f"rs/llvm batch_summary hand-only: {BATCH_ABI}", flush=True)
        batch = False
        start, item_marker, tail = root.read_text(encoding="utf-8").partition("pub enum ItemState ")
        _, menu_marker, menu = tail.partition("pub enum UpdateBy ")
        if not item_marker or not menu_marker:
            raise RuntimeError("Batch section markers are missing")
        root = folder / "root.pruv"
        root.write_text(start + menu_marker + menu, encoding="utf-8")
        shutil.copyfile(HERE / "pruv.json", root.with_name("pruv.json"))
        result = compile_pruv(root)
    if result.returncode:
        return None, batch, result.stdout + result.stderr

    extra = []
    if backend == "llvm":
        plan = llvm_lto.plan(rustc, clang)
        print("rs/llvm link: " + (f"ThinLTO ({plan['clang']})" if "clang" in plan
                                 else f"objects ({plan['reason']})"), flush=True)
        extra = llvm_lto.bench_link_args(clang, ir, REPO / "pruvc/runtime.c", rustc=rustc)
    main = folder / "main.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                    .replace("@SOL@", str(binding))
                    .replace("@HAND@", str(HERE / "hand/enginerow.rs")), encoding="utf-8")
    executable = folder / "runner"
    cfg = (["--cfg", "pruv_batch"] if batch else []) + (["--cfg", "enginerow_llvm"] if backend == "llvm" else [])
    run([rustc, "--edition=2021", "-O", *cfg, main, "-o", executable, *extra])
    return executable, batch, ""


def compare(executable, batch, data, *, mutant=False):
    cases, expected, payload = data
    actual = run([executable, "cases"], payload=payload).stdout.splitlines()
    if len(actual) != len(cases):
        raise RuntimeError(f"Runner returned {len(actual)} results for {len(cases)} cases")
    differences = []
    for case, want, line in zip(cases, expected, actual):
        hand, pruv = line.split("\t")
        if not mutant and hand != want:
            differences.append(("hand", case, want, hand))
        port = want if batch or case["op"] != BATCH else "-"
        if pruv != port:
            differences.append(("pruv", case, port, pruv))
    return differences


def cases_mode(scratch, data):
    cases, _, _ = data
    counts = Counter(case["op"] for case in cases)
    failed = False
    for backend in BACKENDS:
        executable, batch, error = build(backend, scratch / backend)
        if error:
            raise RuntimeError(error)
        differences = compare(executable, batch, data)
        skipped = 0 if batch else counts[BATCH]
        print(f"rs/{backend}: {len(cases)} hand, {len(cases) - skipped} Pruv, {skipped} hand-only, "
              f"{len(differences)} unexplained differences", flush=True)
        for item in differences[:8]:
            print(item, flush=True)
        failed |= bool(differences)
    print("Cases by entry:", dict(sorted(counts.items())))
    return failed


def mutants_mode(scratch, data):
    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    killed = 0
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise RuntimeError(f"Stale mutant {name}")
        executable, batch, error = build("rust", scratch / name, source.replace(old, new, 1))
        if any(d.get("stage") == "verify" and d.get("code") == "ensures" for d in diagnostics(error)):
            status = "killed by postcondition"
            killed += 1
        elif error:
            status = f"build failure (uncounted): {error}"
        else:
            diff = compare(executable, batch, data, mutant=True)
            status = f"killed by {len(diff)} cases" if diff else "SURVIVED"
            killed += bool(diff)
        print(f"{name}: {status}", flush=True)
    print(f"Mutants killed: {killed}/{len(MUTANTS)}")
    return killed != len(MUTANTS)


def ratio(hand, pruv):
    return f"{pruv / hand:.6f}x" if hand else "1.000000x (0/0)" if not pruv else "inf"


def smoke_sample(executable, cell, lane, rounds, rss):
    command = [executable, "perf", cell, lane, rounds]
    if rss:
        command = ["/usr/bin/time", "-v", *command]
    sample = run(command)
    if rss:
        print(sample.stderr, end="", flush=True)
    return tuple(map(int, sample.stdout.split()))


def perf_mode(scratch, args):
    print(f"Perf smoke: {args.rounds} rounds, 100k batch or 1M scalar calls/round; ns and allocations")
    for backend in (args.backend,) if args.backend else BACKENDS:
        executable, batch, error = build(backend, scratch / backend)
        if error:
            raise RuntimeError(error)
        for cell in (args.cell,) if args.cell else CELLS:
            samples = {}
            for lane in (args.lane,) if args.lane else ("hand", "pruv"):
                if cell == BATCH and lane == "pruv" and not batch:
                    print(f"rs/{backend} {cell} Pruv unavailable (owned Vec host ABI)", flush=True)
                    if args.lane:
                        return 1
                    continue
                ns, allocations, checksum = samples[lane] = smoke_sample(executable, cell, lane, args.rounds, args.rss)
                print(f"rs/{backend} {cell} {lane}: {ns} ns, {allocations} allocs, checksum={checksum}",
                      flush=True)
            if len(samples) == 2:
                h_ns, h_alloc, h_check = samples["hand"]
                p_ns, p_alloc, p_check = samples["pruv"]
                if h_check != p_check:
                    raise RuntimeError(f"Smoke checksum mismatch: {backend}/{cell}: {h_check} != {p_check}")
                print(f"  Pruv/hand time={ratio(h_ns, p_ns)}, allocations={ratio(h_alloc, p_alloc)}",
                      flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("cases", "mutants", "perf"))
    parser.add_argument("--lair-copy", type=lambda value: Path(value).resolve(), default=HERE / "_lair")
    parser.add_argument("--rounds", type=int, default=7)
    parser.add_argument("--backend", choices=BACKENDS)
    parser.add_argument("--cell", choices=CELLS)
    parser.add_argument("--lane", choices=("hand", "pruv"))
    parser.add_argument("--rss", action="store_true", help="measure the harness with GNU /usr/bin/time -v")
    args = parser.parse_args()
    if (args.backend or args.cell or args.lane or args.rss) and args.mode != "perf":
        parser.error("--backend, --cell, --lane and --rss require perf")
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    with tempfile.TemporaryDirectory(prefix=".enginerow-", dir=HERE) as temp:
        scratch = Path(temp)
        os.environ["TMPDIR"] = temp
        os.environ["LC_ALL"] = "C"
        tempfile.tempdir = temp
        if args.mode == "perf":
            return perf_mode(scratch, args)
        data = oracle(scratch, args.lair_copy)
        return cases_mode(scratch, data) if args.mode == "cases" else mutants_mode(scratch, data)


if __name__ == "__main__":
    sys.exit(main())
