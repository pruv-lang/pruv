"""Compare resetfacts with pinned Lair decisions and run mutation and timing lanes."""
import argparse
import importlib.util
from itertools import product
import json
import os
from pathlib import Path
import random
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
LAIR = Path("/Users/spica4345/Projects/lair")
COMMIT = "b7af0679"
SOURCES = ("src/backend/reset-credit-facts.ts",)
MUTANTS = {
    "swap weekly duration": ("if minutes == 10080 {", "if minutes == 10079 {"),
    "ignore window label": ("if has_label { return label; }", "if false { return label; }"),
    "include scoped windows": ("if vec_get::<i64>(scopes, i64(i)) == 0 {",
                               "if vec_get::<i64>(scopes, i64(i)) >= 0 {"),
    "prefer last maximum": ("vec_get::<i64>(ranks, i64(i)) > vec_get::<i64>(ranks, i64(fullest))",
                            "vec_get::<i64>(ranks, i64(i)) >= vec_get::<i64>(ranks, i64(fullest))"),
    "ignore original reset override": ("if has_original {", "if false {"),
    "round half down": ("(diff_ms + 1800000)", "(diff_ms + 1799999)"),
    "ignore unlimited credits": ("if unlimited {", "if false {"),
}


def run(command):
    result = subprocess.run(list(map(str, command)), capture_output=True, text=True, timeout=120)
    if result.returncode:
        raise RuntimeError(f"{command}: exit {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result.stdout


def window(minutes=120, percent=0, reset=None, *, label=None, scope=None, id="limit"):
    return dict(minutes=minutes, usedPercent=percent, reset=reset, label=label, scope=scope, id=id)


def card(ko, with_balance, *, name="계정 😀", near=False, original=None, limits=None):
    return dict(op="facts", ko=ko, withBalance=with_balance, name=name, near=near,
                original=original, limits=limits)


def cases(seed, random_count):
    credits = (
        None, {}, {"balance": "1234.5"}, {"balance": "0"},
        {"balance": "Infinity", "hasCredits": True}, {"hasCredits": True},
        {"balance": "invalid"}, {"unlimited": True, "balance": "900", "hasCredits": True},
    )
    minutes = (10080, 300, 1440, 120, 0)
    for ko, duration, label in product((False, True), minutes, (None, "", "label 한😀")):
        yield dict(op="window", ko=ko, window=window(duration, label=label, id="fallback"))
    for ko in (False, True):
        yield dict(op="window", ko=ko, window=window(id=""))
    for ko, with_balance in product((False, True), repeat=2):
        yield card(ko, with_balance, name="")
        yield card(ko, with_balance, limits={"windows": []})
        yield card(ko, with_balance, limits={"windows": [window(scope="model")]})
        for credit in credits:
            yield card(ko, with_balance, limits={"credits": credit, "resetCredits": {"available": 0}})
        tie = [
            window(10080, 80.5, 5_399_999, label="ignored"),
            window(300, 100, 86_400_000, scope="model"),
            window(1440, 80.5, 9_000_000, scope=""),
            window(120, 9.25, None, label=""),
            window(140, 5.5, "invalid", label="named"),
            window(160, 0, id="fallback"),
        ]
        for original in (None, "", "invalid", 0, -1, -86_400_000, 86_400_000):
            yield card(ko, with_balance, near=True, original=original,
                       limits={"windows": tie, "resetCredits": {"available": 2, "expiry": 1_000_000}})
        yield card(ko, with_balance, near=True,
                   limits={"windows": [window(300, 9.9, 1_800_000), window(120, 10, 5_400_000)]})
        yield card(ko, with_balance,
                   limits={"windows": [window(percent=10, reset="invalid"), window(reset=1)]})
        yield card(ko, with_balance, limits={"windows": [window(id=str(i)) for i in range(64)]})
        for half in (1_800_000, 5_400_000, 9_000_000, 12_600_000):
            for delta in (-1, 0, 1):
                yield card(ko, with_balance, near=True, original=half + delta)
        yield card(ko, with_balance, near=False, original=5_400_000)

    rng = random.Random(seed)
    def flag():
        return bool(rng.randrange(2))

    for _ in range(random_count):
        rows = [
            window(rng.choice(minutes), rng.choice([0, 9.5, 10, 100, rng.randrange(101) / 3]),
                   rng.choice([None, "invalid", rng.randrange(-86_400_000, 86_400_001)]),
                   label=rng.choice([None, "", "커스텀 😀"]), scope=rng.choice([None, "", "model"]),
                   id=f"limit-{i}")
            for i in range(rng.randrange(13))
        ]
        yield card(
            flag(), flag(), near=flag(), name=rng.choice(["", "A\nB", "한 😀", "nul\0value"]),
            original=rng.choice([None, "invalid", "", rng.randrange(-86_400_000, 86_400_001)]),
            limits={"windows": rows, "credits": rng.choice(credits),
                    "resetCredits": rng.choice([None, {"available": rng.randrange(10), "expiry": 9_000_000}])},
        )


def prepare(work, args):
    lair = args.lair_copy
    if lair is None:
        lair = work / "lair"
        for source in SOURCES:
            target = lair / source
            target.parent.mkdir(parents=True, exist_ok=True)
            pinned = run(["git", "-C", LAIR, "show", f"{COMMIT}:{source}"])
            target.write_text(pinned, encoding="utf-8")
    fixtures = list(cases(args.seed, args.random))
    fixture = work / "cases.json"
    fixture.write_text(json.dumps(fixtures), encoding="ascii")
    wire = work / "cases.txt"
    judge = [os.getenv("NODE", "node"), HERE / "judge.mjs", lair, fixture]
    run([*judge, "--wire", wire])
    return judge, wire, len(fixtures)


def harness(backend="rust"):
    source = (HERE / "harness.rs").read_text().replace(
        '"hand/resetfacts.rs"', json.dumps(str(HERE / "hand/resetfacts.rs"), ensure_ascii=False)
    )
    if backend == "llvm":
        source = source.replace("// @SOL_INTS@", """
fn sol_ints(values: &[i64]) -> sol::pruv_owned::PruvOwned<i64> {
    sol::pruv_owned::PruvOwned::from_slice(values)
}""")
        source = source.replace("// @LLVM_TEXT_BYTES@", """
impl TextBytes for sol::pruv_owned::PruvOwned<u8> {
    fn text_bytes(&self) -> &[u8] { self.as_slice() }
}""")
    else:
        source = source.replace("// @SOL_INTS@",
                                "fn sol_ints(values: &[i64]) -> Vec<i64> { values.to_vec() }")
    return source


def compare(exe, fixture, directory, label, hand_only=False):
    judge, wire, count = fixture
    lanes = ("hand",) if hand_only else ("hand", "pruv")
    outputs = []
    for lane in lanes:
        output = directory / f"{lane}.jsonl"
        output.write_text(run([exe, lane, wire]), encoding="ascii")
        outputs.append(output)
    reports = json.loads(run([*judge, *outputs]))
    differences = []
    for lane, report in zip(lanes, reports):
        differences.append(report["differences"])
        print(f"{label}/{lane}: {count} cases, {differences[-1]} unexplained, "
              f"{report['knownDifferences']} known differences", flush=True)
        for example in report["examples"]:
            print(json.dumps(example, ensure_ascii=False)[:650])
    return differences


def mutate(common, compiler, compiler_run, work, fixture):
    root = (HERE / "root.pruv").read_text()
    killed = 0
    for index, (name, (before, after)) in enumerate(MUTANTS.items()):
        if root.count(before) != 1:
            raise RuntimeError(f"mutation anchor must be unique: {name}")
        directory = work / f"mutant-{index}"
        directory.mkdir()
        source = directory / "root.pruv"
        source.write_text(root.replace(before, after, 1))
        manifest = directory / "pruv.json"
        shutil.copyfile(HERE / "pruv.json", manifest)
        try:
            exe = common.build(compiler, compiler_run, "rs", "rust", source, directory,
                               harness(), "resetfacts", ["--manifest", str(manifest)])
        except RuntimeError as error:
            if "'stage': 'verify'" in str(error) and "timeout" not in str(error).lower():
                print(f"mutant {name}: killed by verifier")
                killed += 1
                continue
            raise
        hand, pruv = compare(exe, fixture, directory, f"mutant {name}")
        killed += int(hand == 0 and pruv > 0)
    print(f"mutants: {killed}/{len(MUTANTS)} killed")
    return killed == len(MUTANTS)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, help=f"tree containing the pinned source at {COMMIT}")
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("--hand-only", action="store_true", help="use rustc and Node only")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=650)
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1:
        parser.error("--random must be nonnegative and --rounds positive")
    if args.hand_only and args.only != "cases":
        parser.error("--hand-only requires --only cases")
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as temp:
        work = Path(temp)
        os.environ["TMPDIR"] = str(work)
        fixture = prepare(work, args) if args.only != "perf" else None
        if args.hand_only:
            main_rs = work / "main.rs"
            main_rs.write_text(harness())
            exe = work / "runner"
            rustc = os.getenv("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
            run([rustc, "--edition", "2021", "-O", "--cfg", "hand_only", main_rs, "-o", exe])
            return int(any(compare(exe, fixture, work, "hand-only", hand_only=True)))

        module = importlib.util.spec_from_file_location("l3_common", HERE.parent / "supervisor/common.py")
        common = importlib.util.module_from_spec(module)
        module.loader.exec_module(common)
        compiler, compiler_run = common.configure(work)
        flags = ["--manifest", str(HERE / "pruv.json")]
        failed = False
        rust_clean = False
        for backend in ("rust",) if args.only == "mutants" else ("rust", "llvm"):
            directory = work / backend
            label = f"rs/{backend}"
            try:
                exe = common.build(compiler, compiler_run, "rs", backend, HERE / "root.pruv",
                                   directory, harness(backend), "resetfacts", flags)
                if fixture:
                    clean = not any(compare(exe, fixture, directory, label))
                    failed |= not clean
                    if backend == "rust":
                        rust_clean = clean
                if args.only in (None, "perf"):
                    print(f"{label} (smoke only)", flush=True)
                    print(run([exe, "perf", args.rounds]), end="")
            except RuntimeError as error:
                print(f"{label}: {error}", file=sys.stderr)
                failed = True
        if args.only in (None, "mutants"):
            if rust_clean:
                failed |= not mutate(common, compiler, compiler_run, work, fixture)
            else:
                print("mutants: blocked by rs/rust baseline", file=sys.stderr)
                failed = True
        return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
