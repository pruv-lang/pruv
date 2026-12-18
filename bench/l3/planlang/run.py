#!/usr/bin/env python3
"""Verify the plan and answer language ports against Lair 85998d42."""
import argparse
from collections import defaultdict
import importlib.util
import json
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
ROOT = HERE / "root.pruv"
HAND = HERE / "hand/planlang.rs"
MANIFEST = HERE / "pruv.json"
BACKENDS = ("rust", "llvm")
FORWARD_FIND = """    let mut i: i64 = 0;
    while i < len(rows.turn_ids)
        invariant 0 <= i && i <= len(rows.turn_ids)
        invariant forall k in 0..i: !string_eq(rows.turn_ids[k], plan_turn_id)
        decreases len(rows.turn_ids) - i
    {
        if string_eq(vec_get::<String>(rows.turn_ids, i), plan_turn_id) { break; }
        i = i + 1;
    }"""
BACKWARD_FIND = """    let mut i: i64 = len(rows.turn_ids);
    let mut cursor: i64 = len(rows.turn_ids);
    while cursor > 0
        invariant 0 <= cursor && cursor <= len(rows.turn_ids)
        invariant i == len(rows.turn_ids)
        decreases cursor
    {
        cursor = cursor - 1;
        if string_eq(vec_get::<String>(rows.turn_ids, cursor), plan_turn_id) {
            i = cursor;
            break;
        }
    }"""
LAST_LANGUAGE = """    let mut i: i64 = len(codes);
    while i > 0
        invariant 0 <= i && i <= len(codes)
        invariant forall k in i..len(codes): codes[k] < 0
        decreases i
    {
        i = i - 1;
        if codes[i] >= 0 { return codes[i]; }
    }"""
FIRST_LANGUAGE = """    let mut i: i64 = 0;
    while i < len(codes)
        invariant 0 <= i && i <= len(codes)
        invariant forall k in 0..i: codes[k] < 0
        decreases len(codes) - i
    {
        if codes[i] >= 0 { return codes[i]; }
        i = i + 1;
    }"""
MUTANTS = (
    ("last_match", FORWARD_FIND, BACKWARD_FIND),
    ("compare_indices", "!string_eq(vec_get::<String>(rows.turn_ids, latest), plan_turn_id)", "latest != i"),
    ("ignore_copied", "    if copied[i] { return 2; }\n", ""),
    ("dismissed_before_copied",
     "    if copied[i] { return 2; }\n    if plan_status[i] == 2 { return 3; }",
     "    if plan_status[i] == 2 { return 3; }\n    if copied[i] { return 2; }"),
    ("first_language", LAST_LANGUAGE, FIRST_LANGUAGE),
)


def structure():
    pattern = r"^(?:pub )?fn (\w+)\("
    pruv, hand = (re.findall(pattern, path.read_text(), re.M) for path in (ROOT, HAND))
    if not pruv or pruv != hand:
        raise RuntimeError(f"function order differs: {pruv} vs {hand}")
    print(f"structure: {len(pruv)} functions in matching order", flush=True)


def driver(work):
    path = HERE.parent / "supervisor/common.py"
    spec = importlib.util.spec_from_file_location("planlang_common", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    tools, _ = module.configure(work)
    print(f"compiler: {tools.COMPILERS['rs'][0]}", flush=True)
    return tools


def fixtures(args):
    node = os.environ.get("REQ_NODE") or shutil.which("node")
    if not node:
        raise RuntimeError("Node is required (set REQ_NODE or PATH)")
    command = [node, HERE / "judge.mjs", str(args.lair_copy or ""), str(args.seed), str(args.random)]
    return json.loads(subprocess.check_output(command, timeout=120))


def build(tools, backend, source, out):
    out.mkdir()
    result = tools.compile_pruv("rs", str(source), str(out), backend,
                                ["--manifest", str(source.with_name("pruv.json"))], wall=60)
    if result["rc"]:
        return None, result
    print(f"rs/{backend}: verified and emitted {source.parent.name}/{source.name}", flush=True)
    link = []
    if backend == "llvm":
        link, error = tools.build_llvm_objects(result["ll"], "planlang", str(out))
        if error:
            raise RuntimeError(error)
    harness = out / "main.rs"
    harness.write_text((HERE / "harness.rs").read_text()
                       .replace("@SOL@", result["rs"]).replace("@HAND@", str(HAND)))
    binary = out / "runner"
    subprocess.run([tools.RUSTC, "-O", "--edition", "2021", harness, "-o", binary, *link],
                   check=True, timeout=120)
    return binary, None


def describe(error):
    return error["errors"] or error["stderr"] or f"exit {error['rc']}"


def compare(binary, cases):
    payload = "".join(case["input"] + "\n" for case in cases)
    run = subprocess.run([binary, "cases"], input=payload, text=True, capture_output=True, timeout=120)
    if run.returncode:
        raise RuntimeError(f"runner exit {run.returncode}: {run.stderr}")
    rows = [line.split("|") for line in run.stdout.splitlines()]
    if len(rows) != len(cases) or any(len(row) != 2 for row in rows):
        raise RuntimeError(f"invalid runner output ({len(rows)} rows for {len(cases)} cases)")
    return [[(case["input"], case["expected"], row[lane])
             for case, row in zip(cases, rows) if case["expected"] != row[lane]] for lane in (0, 1)]


def cases_run(tools, work, cases):
    failed = False
    print(f"Lair 85998d42: {len(cases)} fixtures", flush=True)
    for backend in BACKENDS:
        try:
            binary, error = build(tools, backend, ROOT, work / backend)
            if error:
                raise RuntimeError(describe(error))
            for name, bad in zip(("hand", "Pruv"), compare(binary, cases)):
                print(f"rs/{backend} {name}: {len(cases) - len(bad)}/{len(cases)} passed", flush=True)
                for diff in bad[:3]:
                    print("  input, expected, actual", diff)
                failed |= bool(bad)
        except (RuntimeError, OSError, subprocess.SubprocessError) as error:
            print(f"rs/{backend}: ERROR {error}", flush=True)
            failed = True
    return failed


def mutants_run(tools, work, cases):
    original = ROOT.read_text()
    baseline, error = build(tools, "rust", ROOT, work / "baseline")
    if error:
        raise RuntimeError(describe(error))
    if any(compare(baseline, cases)):
        raise RuntimeError("the unmutated baseline disagrees with the judge")
    killed = 0
    for name, old, new in MUTANTS:
        if original.count(old) != 1:
            raise RuntimeError(f"{name}: missing or ambiguous mutation site")
        folder = work / name
        folder.mkdir()
        source = folder / ROOT.name
        source.write_text(original.replace(old, new, 1))
        shutil.copyfile(MANIFEST, folder / MANIFEST.name)
        binary, error = build(tools, "rust", source, folder / "build")
        if error:
            diagnostics = error["errors"]
            if diagnostics and all(item.get("stage") == "verify" and item.get("code") not in ("verify_unknown", "verify_resource_limit", "verify_timeout")
                                   for item in diagnostics):
                print(f"{name}: killed by proof ({diagnostics[0]['code']})", flush=True)
                killed += 1
            else:
                print(f"{name}: ERROR {describe(error)}", flush=True)
        else:
            hand_bad, pruv_bad = compare(binary, cases)
            if hand_bad:
                raise RuntimeError("hand reference disagrees with the judge")
            print(f"{name}: " + (f"killed by judge ({len(pruv_bad)} fixtures)" if pruv_bad else "SURVIVED"),
                  flush=True)
            killed += bool(pruv_bad)
    print(f"{killed}/{len(MUTANTS)} killed", flush=True)
    return killed != len(MUTANTS)


def perf_run(tools, work, rounds):
    for backend in BACKENDS:
        binary, error = build(tools, backend, ROOT, work / f"perf_{backend}")
        if error:
            raise RuntimeError(describe(error))
        rows = subprocess.check_output([binary, "perf", str(rounds)], text=True, timeout=120)
        times = defaultdict(list)
        cells = ("plan_problem-L", "plan_problem-L-long-scans", "plan_problem-M",
                 "turn_ids_new-L", "turn_ids_new-L-long-scans",
                 "previous_language-L", "previous_language-M")
        for row in rows.splitlines():
            lane, cell, ns = row.split()
            times[lane, cell].append(int(ns))
        for cell in cells:
            hand, pruv = (median(times[lane, cell]) for lane in ("hand", "pruv"))
            print(f"rs/{backend} {cell}: hand {hand:g} ns, Pruv {pruv:g} ns, Pruv/hand {pruv / hand:.3f}")


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--only", choices=("structure", "cases", "mutants", "perf"))
    cli.add_argument("--lair-copy", type=Path, help="Lair source tree at 85998d42")
    cli.add_argument("--random", type=int, default=3000)
    cli.add_argument("--seed", type=int, default=1)
    cli.add_argument("--rounds", type=int, default=5)
    args = cli.parse_args()
    if args.random < 0 or args.rounds < 1:
        cli.error("random must be nonnegative and rounds must be positive")
    if args.only == "perf" and sys.platform != "linux":
        cli.error("performance smoke requires Linux")

    try:
        if args.only in (None, "structure"):
            structure()
        if args.only == "structure":
            return 0
        with tempfile.TemporaryDirectory(prefix="run-", dir=HERE) as tmp:
            work = Path(tmp)
            tools = driver(work)
            if args.only == "perf":
                perf_run(tools, work, args.rounds)
                return 0
            cases = fixtures(args)
            failed = args.only != "mutants" and cases_run(tools, work, cases)
            if args.only != "cases":
                failed |= mutants_run(tools, work, cases)
            return int(failed)
    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
        print(f"ERROR {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
