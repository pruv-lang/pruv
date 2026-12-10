#!/usr/bin/env python3
"""Build and judge the LMAP-FQ decision core on rs/rust and rs/llvm."""
import os
import argparse
import importlib.util
import itertools
import json
from pathlib import Path
import random
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
WORK = HERE / "work"
ROOT = HERE / "root.pruv"
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
COMMIT = "0441a2dc"
FILES = ("src/backend/migrate/work-memory.ts", "src/shared/requests/migrate.ts",
         "src/shared/common-memory.ts")
BACKENDS = ("rust", "llvm")


def command(args, data=None):
    result = subprocess.run(args, input=data, text=True, capture_output=True, timeout=600)
    if result.returncode:
        raise RuntimeError(f"{args[0]} exited {result.returncode}:\n{result.stdout}\n{result.stderr}")
    return result.stdout


def lair_copy(provided):
    if provided:
        return provided.resolve()
    copy = WORK / "lair"
    for file in FILES:
        path = copy / file
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(command(["git", "-C", LAIR, "show", f"{COMMIT}:{file}"]), encoding="utf-8")
    return copy


def generated(seed, count):
    rng = random.Random(seed)
    cases = []

    def add(name, *args):
        cases.append([name, *args])

    bits = (False, True)
    for name in ("paste_limit", "candidate_limit", "item_limit"):
        add(name)
    for n in (0, 1, 199, 200, 201):
        add("paste_keep", n)
    for char, width in (("a", 1), ("é", 1), ("한", 1), ("😀", 2)):
        for n in (262143, 262144, 262145):
            add("paste_over", char * (n // width) + "a" * (n % width))
    add("paste_over", "")
    links = ["", "http://x", "HTTP://0", "HTTPS://한", "xHtTpS://é", "http://",
             "https://", "http:/x", "httpx://x", "https:// http://x", "hhttp://x",
             "http://\x00", "http://\x85", "http://\u200b"]
    spaces = list("\t\n\v\f\r ") + [chr(n) for n in (
        0xA0, 0x1680, *range(0x2000, 0x200B), 0x2028, 0x2029, 0x202F, 0x205F, 0x3000, 0xFEFF)]
    links += ["HtTp://" + c + "x" for c in spaces]
    for s in links:
        add("has_link", s)
        for flags in itertools.product(bits, repeat=2):
            add("notes_code", s, *flags)
    for tool, flags, cf, df, reads in itertools.product(
            range(-1, 6), itertools.product(bits, repeat=4), range(3), range(3), bits):
        add("usage_code", tool, *flags, cf, df, reads)
    for flags in itertools.product(bits, repeat=3):
        add("candidate_already", *flags)
    for a, chars, limit in itertools.product(bits, (0, 499, 500, 501), (0, 500, 501)):
        add("candidate_state", a, chars, limit)
    for noise, used in itertools.product(bits, (0, 1, 2)):
        add("candidate_group", noise, used)
    for total in (0, 1, 199, 200, 201, 401):
        for offset in (-2**63, -1, 0, 1, 199, 200, 201, total, total+1, 2**63-1):
            add("page", total, offset)
    add("dedup_pick", [], [], [], [], 200)
    add("dedup_pick", [0], ["a"], [True], [1], 200)
    add("dedup_pick", [0], ["a"], [False], [1], 0)
    add("dedup_pick", [0, 1, 0, 0], ["same", "same", "same", "same", "next"],
        [False, True, True, False], [1, 2, 3, 5], 200)
    for size, cap in itertools.product((199, 200, 201), repeat=2):
        add("dedup_pick", [4, 4], [str(i) for i in range(size)] + ["0"],
            [True, False], [size, size+1], cap)
    for tools, ends, reads, cap in [
            ([0], [-1], [True], 200), ([0, 1], [2, 1], [True, False], 200),
            ([0], [3], [True], 200), ([0], [1], [True], 200),
            ([0], [2], [], 200), ([0], [], [True], 200), ([6], [2], [True], 200),
            ([], [], [], 200), ([0], [2], [True], -1)]:
        add("dedup_pick", tools, ["a", "b"], reads, ends, cap)
    for guides, problems in itertools.product(range(2), repeat=2):
        add("summary_counts", [], [], [], guides, problems)
        add("summary_counts", [-1, 4, 0], [0, 1, 2], [0, 0, 1], guides, problems)
    add("summary_counts", [5, 0, 3, 2, 4, 1, 5, 0], [0]*8, [0, 2, 0, 0, 0, 0, 2, 0], 0, 0)
    for flags in itertools.product(bits, repeat=4):
        add("apply_gate", *flags)
        for code in range(4):
            add("store_verdict", *flags, code)
    for flags in itertools.product(bits, repeat=7):
        for chars in (499, 500, 501):
            add("pre_verdict", *flags[:3], chars, *flags[3:])
    for wrote, has_run, items in itertools.product(bits, bits, (0, 1, 2)):
        add("apply_finish", wrote, has_run, items)

    for _ in range(count):
        n = rng.randrange(16)
        tools = [rng.randrange(6) for _ in range(n)]
        parts = [rng.randrange(8) for _ in tools]
        ends = list(itertools.accumulate(parts))
        pool = ["", "one", "둘", "😀", "a\x00b", "a", "A", "é", "e\u0301"]
        texts = rng.choices(pool, k=sum(parts))
        add("dedup_pick", tools, texts, rng.choices(bits, k=n), ends, rng.randrange(30))
        add("summary_counts", [rng.randrange(-1, 6) for _ in tools],
            rng.choices(range(3), k=n), rng.choices(range(3), k=n), rng.randrange(2), rng.randrange(2))
        text = "".join(rng.choices(links + pool, k=rng.randrange(5)))
        add("has_link", text)
        add("notes_code", text, *rng.choices(bits, k=2))
        add("paste_over", text)
        add("page", rng.randrange(10000), rng.randrange(-1000, 11000))
    return cases


def encode(value):
    if isinstance(value, str):
        return "x" + value.encode().hex()
    if isinstance(value, list):
        return ",".join(map(encode, value)) if value else "_"
    return str(int(value))


def judged(args):
    cases = generated(args.seed, args.random)
    path = WORK / "cases.json"
    path.write_text(json.dumps(cases), encoding="utf-8")
    rows = [json.loads(line) for line in command(
        ["node", HERE / "judge.mjs", lair_copy(args.lair_copy), path]).splitlines()]
    if len(rows) != len(cases):
        raise RuntimeError("judge returned the wrong number of rows")
    changes = sum(actual != expected for actual, expected in rows)
    print(f"Node: {len(cases)} cases, {changes} KD-1 rows", flush=True)
    payload = "".join(" ".join([name, *map(encode, fields)]) + "\n" for name, *fields in cases)
    return cases, payload, [expected for _, expected in rows]


def tools():
    path = HERE.parent / "supervisor/common.py"
    spec = importlib.util.spec_from_file_location("l3_common", path)
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    return common.configure(WORK)[0]


def build(toolchain, backend, tag, root=ROOT):
    directory = WORK / tag
    directory.mkdir(exist_ok=True)
    manifest = root.with_name("pruv.json")
    result = toolchain.compile_pruv("rs", str(root), str(directory), backend, ["--manifest", str(manifest)])
    if result["rc"]:
        return None, result
    extra = []
    if result["ll"]:
        extra, error = toolchain.build_llvm_objects(result["ll"], "workmem", str(directory))
        if error:
            raise RuntimeError(error)
    harness = directory / "main.rs"
    source = (HERE / "harness.rs").read_text()
    harness.write_text(source.replace("@SOL@", result["rs"]).replace("@HAND@", str(HERE / "hand/workmem.rs")))
    exe = directory / "runner"
    command([toolchain.RUSTC, "-O", "--edition", "2021", harness, "-o", exe, *extra])
    return exe, None


def compare(exe, data, mutant=False):
    cases, payload, expected = data
    lines = command([exe, "cases"], payload).splitlines()
    if len(lines) != len(cases):
        raise RuntimeError("harness returned the wrong number of rows")
    bad = 0
    for case, line, want in zip(cases, lines, expected):
        hand, pruv = map(json.loads, line.split("\t"))
        if pruv != want or (not mutant and hand != want):
            bad += 1
            if not mutant and bad <= 8:
                print(f"DIFF {repr(case)[:160]}: expected {want}, hand {hand}, Pruv {pruv}")
    return bad


MUTANTS = (
    ("paste_cap", "return 262144;", "return 262145;"),
    ("link_case", "(text[i] | 32) != 104", "text[i] != 104"),
    ("dedup_reads_last", "reads[s] == (pass == 0)", "reads[s] == (pass == 1)"),
    ("dedup_tool_shared", "set_insert::<String>(inout seen1,", "set_insert::<String>(inout seen0,"),
    ("apply_project", "if scope_project && !project_ok", "if !scope_project && !project_ok"),
)


def run_mutants(toolchain, data):
    original = ROOT.read_text()
    failed = False
    for name, before, after in MUTANTS:
        if original.count(before) != 1:
            raise RuntimeError(f"mutant {name} pattern drifted")
        directory = WORK / f"mut_{name}"
        directory.mkdir(exist_ok=True)
        root = directory / "root.pruv"
        root.write_text(original.replace(before, after))
        root.with_name("pruv.json").write_text((HERE / "pruv.json").read_text())
        exe, error = build(toolchain, "rust", directory.name, root)
        if error:
            diagnostics = error["errors"]
            killed = bool(diagnostics) and all(row.get("stage") == "verify" for row in diagnostics)
            status = f"killed by proof ({diagnostics[0]['code']})" if killed else f"BROKEN {error}"
        else:
            bad = compare(exe, data, mutant=True)
            killed = bad > 0
            status = f"killed by {bad} cases" if killed else "SURVIVED"
        print(f"{name}: {status}", flush=True)
        failed |= not killed
    return failed


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--only", choices=("cases", "mutants", "perf"), default="cases")
    ap.add_argument("--lair-copy", type=Path, help=f"directory with the three source paths from {COMMIT}")
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--random", type=int, default=400, help="random batches")
    ap.add_argument("--rounds", type=int, default=3)
    args = ap.parse_args()
    if args.random < 0 or args.rounds < 1:
        ap.error("--random must be nonnegative and --rounds must be positive")
    WORK.mkdir(exist_ok=True)
    data = judged(args) if args.only != "perf" else None
    toolchain = tools()
    if args.only == "mutants":
        return run_mutants(toolchain, data)
    failed = False
    for backend in BACKENDS:
        try:
            exe, error = build(toolchain, backend, backend)
            if error:
                raise RuntimeError(error)
            if args.only == "cases":
                bad = compare(exe, data)
                print(f"rs/{backend}: {len(data[0])} cases, {bad} unexplained differences", flush=True)
                failed |= bad > 0
            else:
                print(f"rs/{backend} smoke", flush=True)
                print(command([exe, "perf", str(args.rounds)]), end="")
        except RuntimeError as error:
            print(f"rs/{backend}: {error}", file=sys.stderr)
            failed = True
    return failed


if __name__ == "__main__":
    sys.exit(main())
