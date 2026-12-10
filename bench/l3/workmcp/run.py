"""LMAP-OZ pinned Lair cases, Pruv mutants, and performance smoke."""
import os
import sys
sys.dont_write_bytecode = True

import argparse
import importlib.util
import itertools
import json
from pathlib import Path
import random
import re
import subprocess

HERE = Path(__file__).resolve().parent
WORK = HERE / "work"
ROOT = HERE / "root.pruv"
MANIFEST = HERE / "pruv.json"
HAND = HERE / "hand"
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
PIN = "ebf521df"
SOURCE = "src/backend/migrate/work-mcp.ts"
BUNDLED = HERE.parents[2] / "work/lmapoyozpa/src/work-mcp.ts"
CELLS = ("outcome_plan", "import_refusal", "source_kind_end_m")

MUTANTS = [
    ("undo_ignored", "if undo_running || importing {", "if importing {"),
    ("importing_ignored", "if undo_running || importing {", "if undo_running {"),
    ("scan_gone_first", "if undo_running || importing { return 1; }\n    if !has_line { return 2; }",
     "if !has_line { return 2; }\n    if undo_running || importing { return 1; }"),
    ("no_scan_gone", "if !has_line { return 2; }", "if !has_line { return 0; }"),
    ("no_committed_read", "if recorded { return 1; }", "if recorded { return 0; }"),
    ("undo_without_id", "if has_server_id && server_found { return 12; }", "if server_found { return 12; }"),
    ("undo_without_server", "if has_server_id && server_found { return 12; }", "if has_server_id { return 12; }"),
    ("imported_target_dropped", "if has_server_id { return 4; }", "if has_server_id { return 0; }"),
    ("already_target_dropped", "if has_server_id { return 5; }", "if has_server_id { return 1; }"),
    ("failed_code_dropped", "if has_code { return 18; }", "if has_code { return 2; }"),
    ("secret_rewrite_all", "if !code_is_secret_failed { return 0; }", "if false { return 0; }"),
    ("secret_undo_dropped", "if has_undo { return 3; }", "if has_undo { return 1; }"),
    ("skip_first_byte", "let mut i: usize = 0;", "let mut i: usize = 1;"),
    ("semicolon_separator", "if bytes[i] == 58", "if bytes[i] == 59"),
    ("auth_dropped", "if has_auth { flags = flags + 1; }", "if has_auth { flags = flags + 0; }"),
    ("confirm_dropped", "if confirm_writes { flags = flags + 2; }", "if confirm_writes { flags = flags + 0; }"),
]


def structure():
    pat = re.compile(r"^(?:pub )?fn (\w+)", re.M)
    pruv = pat.findall(ROOT.read_text())
    hand = pat.findall((HAND / "workmcp.rs").read_text())
    if not pruv or pruv != hand:
        raise ValueError(f"structure differs: {pruv} != {hand}")
    print(f"structure: {len(pruv)} functions in the same order")
    for name, old, _ in MUTANTS:
        if ROOT.read_text().count(old) != 1:
            raise ValueError(f"mutant target is not unique: {name}")


def pinned_source(lair_copy):
    if lair_copy:
        return Path(lair_copy) / SOURCE
    if BUNDLED.is_file():
        return BUNDLED
    dst = WORK / "work-mcp.ts"
    dst.write_bytes(subprocess.check_output(["git", "-C", str(LAIR), "show", f"{PIN}:{SOURCE}"]))
    return dst


def gen_cases(seed, count):
    rng = random.Random(seed)
    keys = ["", "abc", ":tail", "before:", "a:b:c", "한😀:후", "é😀", "a;b",
            "a\0:b", " x\t:\n", "한" * 2048 + ":end", "：wide"]
    encoded = [key.encode("utf-8").hex() or "-" for key in keys]
    cases = [dict(flags=flags, rows=[]) for flags in range(16)]
    for flags in range(16):
        cases.append(dict(flags=flags, rows=[[0, 1, 15, 0, 3, encoded[5]]]))
    for i, (result, server_id, options, code, final_code) in enumerate(
        itertools.product(range(3), range(3), range(32), range(4), range(4))
    ):
        row = [result, server_id, options, code, final_code, encoded[i % len(keys)]]
        cases.append(dict(flags=12, rows=[row]))
    for key in encoded:
        cases.append(dict(flags=12, rows=[[0, 1, 15, 0, 3, key], [2, 2, 0, 2, 0, key]]))
    for _ in range(count):
        rows = []
        for _ in range(rng.randrange(9)):
            key = "".join(rng.choice("ab :;한é😀") for _ in range(rng.randrange(64)))
            rows.append([rng.randrange(3), rng.randrange(3), rng.randrange(32),
                         rng.randrange(4), rng.randrange(4), key.encode("utf-8").hex() or "-"])
        cases.append(dict(flags=rng.choice([4, 12, 12, rng.randrange(16)]), rows=rows))
    return cases


def judged_cases(args):
    cases = gen_cases(args.seed, args.random)
    case_file = WORK / "cases.json"
    case_file.write_text(json.dumps(cases))
    output = subprocess.check_output(
        ["node", str(HERE / "judge.mjs"), str(pinned_source(args.lair_copy)), str(case_file)], text=True
    )
    expected = [tuple(line.split("\t")) for line in output.splitlines()]
    if len(expected) != len(cases) or any(len(pair) != 2 for pair in expected):
        raise ValueError("judge returned malformed output")
    (WORK / "cases.txt").write_text("\n".join(
        " ".join([str(case["flags"]), *(",".join(map(str, row)) for row in case["rows"])])
        for case in cases
    ) + "\n")
    return expected


def build(g, backend, tag, root=ROOT):
    out = WORK / tag
    out.mkdir(parents=True, exist_ok=True)
    manifest = MANIFEST
    if root != ROOT:
        manifest = root.with_name("pruv.json")
        manifest.write_text(MANIFEST.read_text())
    sol = g.compile_pruv("rs", str(root), str(out), backend, ["--manifest", str(manifest)])
    if sol["rc"]:
        return None, sol["errors"] or sol["stderr"] or f"compiler exit {sol['rc']}"
    extra = []
    if sol["ll"]:
        extra, err = g.build_llvm_objects(sol["ll"], "workmcp", str(out))
        if err:
            raise RuntimeError(err)
    harness = out / "main.rs"
    harness.write_text((HERE / "harness.rs").read_text()
                       .replace("@SOL@", sol["rs"]).replace("@HAND@", str(HAND)))
    exe = out / "runner"
    subprocess.run([g.RUSTC, "-O", "--edition", "2021", str(harness), "-o", str(exe), *extra], check=True)
    return exe, None


def compare(exe, expected, only_pruv=False):
    output = subprocess.check_output([str(exe), "cases", str(WORK / "cases.txt")], text=True, timeout=1800)
    actual = [tuple(line.split("\t")) for line in output.splitlines()]
    if len(actual) != len(expected) or any(len(pair) != 2 for pair in actual):
        raise ValueError("harness returned malformed output")
    lanes = [(1, "pruv")] if only_pruv else [(0, "hand"), (1, "pruv")]
    return [(i, lane, want[1], got[index])
            for i, (want, got) in enumerate(zip(expected, actual))
            for index, lane in lanes if want[1] != got[index]]


def run_cases(g, pairs, expected):
    failed = False
    for _, backend in pairs:
        exe, err = build(g, backend, f"rs_{backend}")
        if err:
            print(f"rs/{backend}: compile/verify failed: {err}")
            failed = True
            continue
        diffs = compare(exe, expected)
        kd = sum(ts != spec for ts, spec in expected)
        print(f"rs/{backend}: {len(expected)} cases, {len(diffs)} unexplained differences, {kd} known differences")
        for i, lane, want, got in diffs[:8]:
            print(f"  case {i} {lane}: want {want[:300]!r}, got {got[:300]!r}")
        failed |= bool(diffs)
    return failed


def run_mutants(g, expected):
    source = ROOT.read_text()
    results = []
    for name, old, new in MUTANTS:
        root = WORK / "mutants" / name / "root.pruv"
        root.parent.mkdir(parents=True, exist_ok=True)
        root.write_text(source.replace(old, new, 1))
        exe, err = build(g, "rust", f"mut_{name}", root)
        if err:
            status = f"rejected ({str(err)[:120]})"
        else:
            try:
                diffs = compare(exe, expected, only_pruv=True)
                status = f"detected ({len(diffs)} cases)" if diffs else "SURVIVED"
            except subprocess.CalledProcessError as failure:
                status = f"detected (runner exit {failure.returncode})"
        print(f"mutant {name}: {status}", flush=True)
        results.append(dict(mutant=name, status=status))
    (WORK / "mutants.json").write_text(json.dumps(results, indent=2))
    return any(result["status"] == "SURVIVED" for result in results)


def run_perf(g, pairs, rounds):
    failed = False
    for _, backend in pairs:
        exe, err = build(g, backend, f"rs_{backend}")
        if err:
            print(f"rs/{backend}: compile/verify failed: {err}")
            failed = True
            continue
        print(f"rs/{backend} perf, smoke, loaded (median ns over {rounds} rounds)")
        for cell in CELLS:
            output = subprocess.check_output([str(exe), "perf", str(rounds), cell], text=True, timeout=3600)
            hand, pruv = (json.loads(line) for line in output.splitlines())
            ratio = pruv["median_ns"] / max(hand["median_ns"], 1)
            print(f"  {cell:<20} hand {hand['median_ns']:>12} pruv {pruv['median_ns']:>12} ratio {ratio:.3f}")
    return failed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=["cases", "mutants", "perf"])
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=1500)
    parser.add_argument("--rounds", type=int, default=5)
    parser.add_argument("--lair-copy", help=f"directory containing {SOURCE} at {PIN}")
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1:
        parser.error("--random must be nonnegative and --rounds must be positive")
    structure()
    WORK.mkdir(exist_ok=True)
    spec = importlib.util.spec_from_file_location("super_common", HERE.parent / "supervisor/common.py")
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    compiler, _ = common.configure(WORK)
    failed = False
    if args.only in (None, "cases", "mutants"):
        expected = judged_cases(args)
        if args.only in (None, "cases"):
            failed |= run_cases(compiler, common.PAIRS, expected)
        if args.only in (None, "mutants"):
            # Establish a passing baseline before counting verifier rejections.
            exe, err = build(compiler, "rust", "rs_rust")
            if err:
                raise RuntimeError(f"mutant baseline compile/verify failed: {err}")
            if compare(exe, expected):
                raise RuntimeError("mutant baseline disagrees with judge")
            failed |= run_mutants(compiler, expected)
    if args.only in (None, "perf"):
        failed |= run_perf(compiler, common.PAIRS, args.rounds)
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())

