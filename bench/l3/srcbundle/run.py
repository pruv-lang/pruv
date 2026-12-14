"""Compare the hand and verified ports with pinned Lair source, then run mutation and smoke checks."""
import argparse
import importlib.util
import itertools
import json
import os
from pathlib import Path
import random
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
COMPILER = HERE.parents[2] / "pruvc-rs/target/release/pruvc"
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
COMMIT = "0441a2dc"
LAIR_FILES = ("src/backend/source-bundle.ts", "src/shared/session-run.ts")
BACKENDS = ("rust", "llvm")
MUTANTS = (
    ("full-excludes-exact-fit", "return charge <= request_budget;", "return charge < request_budget;"),
    ("raw-excludes-500", "if units + charge > 500", "if units + charge >= 500"),
    ("detail-excludes-4000", "if used + charge > 4000", "if used + charge >= 4000"),
    ("number-increment-two", "max_n = max_n + 1;", "max_n = max_n + 2;"),
    ("number-ignores-known", "Some(n) => { value = n; }", "Some(n) => { value = 0; }"),
)


def fixtures(seed, random_count):
    rng = random.Random(seed)
    cases = []

    def add(name, *args):
        cases.append((name, args))

    def series(name, *choices):
        for args in itertools.product(*choices):
            add(name, *args)

    bit = (False, True)
    for name in ("source_wait_ms", "source_prepare_ms", "project_share_max",
                 "project_max_hits", "chunk_head_chars", "project_min_score_tenths"):
        add(name)
    series("keep_keys", range(3), bit, range(3))
    series("partial_note", bit)
    series("summary_flags", bit, range(3))
    series("summary_head", range(2), range(2), range(2))
    series("request_status", range(6), bit, bit, bit, (0, 1))
    series("projects_on", bit, bit, bit)
    series("project_health", bit, bit, range(5), bit, bit, bit)
    series("needs_front_fill", (0, 1), (0, 1), (0, 1))
    series("project_search", (0, 1), (0, 1), bit)
    series("summary_empty", (0, 1), (0, 1))
    series("no_room", (0, 1), (0, 1))
    series("split_budget", (0, 1, 4, 5, 79999, 80000, 80001, 2**40), (-1, 0, 1, 5, 80001), bit)
    series("search_budget", (*range(11), 15999, 16000, 16001, 5_000_000, 2**31 - 1, 2**40))
    series("unit_cost", range(256))
    series("detail_cost", (-1, 0, 1, 499, 500, 501), (0, 1, 29))
    series("origin_match", (0, 1, 7), (0, 1, 7))
    for counts in ([], [0], [1], [0, 0], [1, 0, 0], [0, 2, 1], [4, 5, 1]):
        add("total_chunks", counts)
        add("trim_step", counts)
        add("note_take", counts)
        add("count_origin", counts, 1)
        add("keyed", list(map(bool, counts)))
    for text in ("", "é", "한글😀", "\n", "\nline", "한글😀\nrest", "a\r\nb", "\0x",
                 "x" * 498 + "😀", "x" * 499 + "😀", "x" * 500 + "😀", "😀" * 251):
        for name in ("u16_units", "raw_cut", "first_line_end"):
            add(name, text)
    for units in ([], [0], [500], [500] * 7 + [493, 0], [500] * 7 + [494],
                  [500] * 9, [0] * 31):
        flags = [i == 0 for i in range(len(units))]
        add("fit_detail", units, flags)
        add("fit_detail", units, list(reversed(flags)))
        add("fit_detail", units, [False] * len(units))
    for cap in (0, 47, 48, 49, 95, 96, 97, 200):
        add("front_fill", [0, 1], [1, 1, 2], cap)
        add("front_fill", [0, 1], [2], cap)
        add("front_fill", [], [], cap)
        add("wants_full", [0], cap, False)
        add("wants_full", [0], cap, True)
    keys = [f"request:{i}:v" for i in range(8)] + ["request:한글:v", "request:😀:v", "project:p:s:v1", "project:p:s:v2"]
    add("number_sources", [], [], [], [])
    add("number_sources", [], [], [], keys[:1])
    add("number_sources", keys[:2] * 2, [99, 2, 3, 0], [1, 123], keys[:4] * 2)
    for _ in range(random_count):
        size = rng.randrange(50)
        counts = [rng.randrange(8) for _ in range(size)]
        units = [rng.randrange(750) for _ in range(size)]
        flags = [rng.random() < 0.2 for _ in range(size)]
        text = "".join(rng.choices("ab\0\n\r é한😀𐀀", k=rng.randrange(700)))
        lengths = list(itertools.accumulate(rng.randrange(9) for _ in range(rng.randrange(9))))
        chars = [rng.randrange(260) for _ in range(lengths[-1] if lengths else 0)]
        prior = rng.choices(keys, k=rng.randrange(10))
        add("number_sources", prior, [rng.randrange(100) for _ in prior], counts, rng.choices(keys, k=size))
        add("keyed", flags)
        add("fit_detail", units, flags)
        add("wants_full", chars, rng.randrange(2000), rng.choice(bit))
        add("front_fill", chars, lengths, rng.randrange(10000))
        add("note_take", counts)
        add("total_chunks", counts)
        add("trim_step", counts)
        add("count_origin", counts, rng.randrange(8))
        for name in ("u16_units", "raw_cut", "first_line_end"):
            add(name, text)
        add("split_budget", rng.randrange(150000), rng.randrange(-5, 4000), rng.choice(bit))
        add("search_budget", rng.randrange(2**40))
    return cases


def encode(value):
    if isinstance(value, list):
        return f"{len(value)}:" + ",".join(map(encode, value))
    if isinstance(value, str):
        return value.encode().hex()
    return str(int(value))


def copy_lair(destination, repository):
    for name in LAIR_FILES:
        path = destination / name
        path.parent.mkdir(parents=True, exist_ok=True)
        source = subprocess.check_output(["git", "-C", repository, "show", f"{COMMIT}:{name}"])
        path.write_bytes(source)


def build(driver, src, location, backend):
    location.mkdir(parents=True)
    flags = ["--manifest", str(src.with_name("pruv.json")),
             "--proof-cache", str(location.parent / "proof-cache")]
    built = driver.compile_pruv("rs", str(src), str(location), backend, flags)
    if built["rc"]:
        return None, built["errors"] or built["stderr"]
    extra = []
    if built["ll"]:
        extra, err = driver.llvm_lto.host_objects(
            driver.RUSTC, driver.CLANG, built["ll"], Path(driver.ROOT) / "pruvc/runtime.c", str(location), "srcbundle", native=True)
        if err:
            raise RuntimeError(err)
    harness = location / "main.rs"
    harness.write_text((HERE / "harness.rs").read_text().replace("@SOL@", built["rs"])
                       .replace("@HAND@", str(HERE / "hand/srcbundle.rs")))
    exe = location / "runner"
    subprocess.run([driver.RUSTC, "-O", "--edition=2021", "-C", "target-cpu=native",
                    str(harness), "-o", str(exe), *extra], check=True, timeout=120)
    return exe, None


def compare(exe, cases, expected, payload, lanes):
    output = subprocess.check_output([exe], input=payload, text=True, timeout=60).splitlines()
    if len(output) != len(expected):
        raise RuntimeError(f"Expected {len(expected)} responses, received {len(output)}")
    differences = []
    for case, want, row in zip(cases, expected, output):
        answers = row.split("|")
        if len(answers) != 2:
            raise RuntimeError(f"Malformed harness answer {row}")
        if isinstance(want, dict):
            assert want["kd"] == "KD-1" and want["raw"] != want["spec"]
            want = want["spec"]
        for lane in lanes:
            got = json.loads(answers[lane])
            if got != want:
                differences.append((lane, case, want, got))
    return differences


def smoke(exe, rounds, selection="all"):
    result = subprocess.check_output([exe, "perf", str(rounds), selection], text=True, timeout=90)
    rows = {}
    for line in result.splitlines():
        name, hand, pruv = line.split()
        rows[name] = int(hand), int(pruv)
    return rows


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--only", choices=("cases", "mutants", "perf"))
    cli.add_argument("--lair", type=Path, default=LAIR)
    cli.add_argument("--lair-copy", type=Path, help="read the pinned source files from this existing copy")
    cli.add_argument("--seed", type=int, default=1)
    cli.add_argument("--random", type=int, default=250)
    cli.add_argument("--rounds", type=int, default=5)
    args = cli.parse_args()
    if args.rounds < 1 or args.random < 0:
        cli.error("rounds must be positive and random must be nonnegative")
    with tempfile.TemporaryDirectory(prefix="srcbundle-", dir=HERE) as tmp:
        return run(args, Path(tmp))


def run(args, work):
    os.environ["TMPDIR"] = str(work)
    os.environ.setdefault("PRUVC_RS", str(COMPILER))
    homebrew_clang = Path("/opt/homebrew/opt/llvm/bin/clang")
    if homebrew_clang.is_file():
        os.environ.setdefault("PRUV_CLANG", str(homebrew_clang))
    spec = importlib.util.spec_from_file_location("srcbundle_common", HERE.parent / "supervisor/common.py")
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    driver, _ = common.configure(work)
    failed = False
    if args.only != "perf":
        cases = fixtures(args.seed, args.random)
        assert {name for name, _ in cases} == {
            line.split("(")[0].split()[-1] for line in (HERE / "root.pruv").read_text().splitlines()
            if line.startswith("pub fn ")
        }
        payload = "".join("|".join([name, *map(encode, params)]) + "\n" for name, params in cases)
        cases_json = work / "cases.json"
        cases_json.write_text(json.dumps(cases))
        lair = args.lair_copy
        if lair is None:
            lair = work / "lair"
            copy_lair(lair, args.lair)
        answers = subprocess.check_output(["node", HERE / "judge.mjs", lair, cases_json], text=True, timeout=60)
        expected = [json.loads(line) for line in answers.splitlines()]
        assert len(expected) == len(cases)

    for backend in BACKENDS:
        label = f"rs/{backend}"
        if args.only != "mutants":
            exe, err = build(driver, HERE / "root.pruv", work / backend, backend)
            if err:
                print(f"{label}: build failed {err}", flush=True)
                failed = True
                continue
        if args.only in (None, "cases"):
            diffs = compare(exe, cases, expected, payload, (0, 1))
            kd = sum(isinstance(value, dict) for value in expected)
            print(f"{label}: {len(cases)} cases, {len(diffs)} unexplained differences, {kd} KD-1", flush=True)
            for diff in diffs[:10]:
                print(f"  {diff!r}"[:360])
            failed |= bool(diffs)
        if args.only in (None, "mutants"):
            src = (HERE / "root.pruv").read_text()
            killed = 0
            for name, old, new in MUTANTS:
                assert src.count(old) == 1, name
                mutant = work / name
                mutant.mkdir(exist_ok=True)
                (mutant / "pruv.json").write_bytes((HERE / "pruv.json").read_bytes())
                mutant_src = mutant / "root.pruv"
                mutant_src.write_text(src.replace(old, new))
                mutated, err = build(driver, mutant_src, mutant / backend, backend)
                proof_rejection = isinstance(err, list) and any(item.get("stage") == "verify" for item in err)
                if proof_rejection:
                    outcome = "killed by verification"
                elif err:
                    outcome = f"build failed {err}"
                    failed = True
                else:
                    diffs = compare(mutated, cases, expected, payload, (1,))
                    outcome = f"killed by {len(diffs)} cases" if diffs else "SURVIVED"
                    failed |= not diffs
                killed += outcome.startswith("killed")
                print(f"{label} {name}: {outcome}", flush=True)
            print(f"{label}: {killed}/{len(MUTANTS)} mutants killed", flush=True)
        if args.only in (None, "perf"):
            rows = smoke(exe, args.rounds)
            for name, (hand, pruv) in rows.items():
                ratio = pruv / hand
                print(f"{label} {name} smoke, loaded: {pruv} / {hand} ns = {ratio:.3f}x", flush=True)
                if ratio >= 1.5:
                    again_hand, again_pruv = smoke(exe, args.rounds, name)[name]
                    print(f"{label} {name} repeat: {again_pruv / again_hand:.3f}x", flush=True)
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
