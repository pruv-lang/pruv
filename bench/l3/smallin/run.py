"""Compare Smallin verdicts with the pinned Lair readers."""
import argparse
import importlib.util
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
SOURCES = (
    "src/backend/inputs/session-parent.ts",
    "src/backend/inputs/command-allows.ts",
    "src/backend/inputs/attachment-clips.ts",
    "src/backend/inputs/cli.ts",
    "src/backend/inputs/settings-compare.ts",
    "src/backend/inputs/budget.ts",
    "src/backend/inputs/session-approval.ts",
    "src/backend/requests/common.ts",
    "src/backend/inputs/common.ts",
    "src/shared/cli-door.ts",
    "src/shared/schedule-lists.ts",
    "src/shared/request-budget.ts",
    "src/shared/core-types.ts",
)
ID = "abcdef00-1234-abcd-5678-0123456789ab"
MUTANTS = {
    "shift identifier hyphen": ("i == 8 || i == 13", "i == 9 || i == 13"),
    "reject largest safe offset": ("offset > safe_max()", "offset >= safe_max()"),
    "reject maximum CLI limit": ("limit > cli_max()", "limit >= cli_max()"),
    "reject maximum settings count": ("len(keys) > changes_max()", "len(keys) >= changes_max()"),
    "skip confirmed check": ("if !confirmed { return 9; }", "if confirmed { return 9; }"),
    "reject unlimited budget": ("size > 5", "size >= 5"),
    "reject null approval": ("if approval < 0", "if approval <= 0"),
}


def run(command):
    result = subprocess.run(list(map(str, command)), capture_output=True, text=True, timeout=600)
    if result.returncode:
        raise RuntimeError(f"{command}: exit {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result.stdout


def copy_sources(directory):
    for source in SOURCES:
        target = directory / source
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(run(["git", "-C", LAIR, "show", f"{COMMIT}:{source}"]), encoding="utf-8")


def cases(seed, random_count):
    # Each operation starts with a valid record. Exercise deletion and type/range faults independently.
    valid = [
        (0, "session-set-parent", dict(sessionId=ID, parentSessionId=ID)),
        (0, "session-detach-parent", dict(sessionId=ID)),
        (0, "session-children", dict(sessionId=ID)),
        (0, "report-to-parent", dict(sessionId=ID)),
        (0, "local-handoff-draft", dict(sessionId=ID, turnId=ID)),
        (1, "command-allows-list", dict(sessionId=ID, offset=0)),
        (1, "command-allow-remove", dict(sessionId=ID, allowId=ID)),
        (2, "attachment-clip-remove", dict(sessionId=ID, clipId=ID)),
        (2, "attachment-scene-set", dict(sessionId=ID, attachmentId=ID, included=False)),
        (3, "cli-overview", dict(limit=1)),
        (4, "settings-read", {}),
        (4, "settings-write", dict(changes=[dict(key="한😀", value=None)], confirmed=True)),
        (5, "budget-decide", dict(sessionId=ID, budgetId=ID, choice="extend", size=1)),
        (6, "set-session-approval", dict(sessionId=ID, approval=None)),
    ]
    ids = [ID.upper(), ID[:-1], ID + "a", ID + "\n", ID.replace("-", "f", 1),
           "g" + ID[1:], "한" + ID[1:], "😀" + ID[1:], "\ud800" + ID[1:], "", 7, None, []]
    nums = [-1, -0.0, 0, 1, 2, 199, 200, 201, 1.5, 2**53-2, 2**53-1, 2**53,
            2**80, -(2**80), "1", True, None, [], {}]
    bad = {
        "offset": nums, "limit": nums,
        "included": [True, False, None, 0, 1, "true", [], {}],
        "choice": ["extend", "end", "", "Extend", None, 1],
        "size": [0, 1, 2, 3, 4, 7, 8, "unlimited", "8", None, True],
        "approval": [None, "ask", "workspace", "full", "", "Full", [], False],
        "changes": [None, 1, {}, [], [None], [[]], [{}], [{"key": "x"}],
                    [{"key": 1, "value": False}], [{"key": "", "value": {"arbitrary": [1]}}]],
        "confirmed": [True, False, 1, "true", None, [], {}],
    }
    for group, op, record in valid:
        yield group, op, record
        for shape in (None, True, 1, "", [], {}):
            yield group, op, shape
        for field in record:
            yield group, op, {key: value for key, value in record.items() if key != field}
            for value in ids if field.endswith("Id") else bad[field]:
                yield group, op, dict(record, **{field: value})
        if group < 3 or group == 4:
            yield group, "unknown", record
    for count in (0, 1, 63, 64, 65):
        changes = [dict(key="k", value=i) for i in range(count)]
        for confirmed in (True, False):
            yield 4, "settings-write", dict(changes=changes, confirmed=confirmed)
        if count:
            yield 4, "settings-write", dict(changes=[*changes[:-1], {"key": "x"}], confirmed=False)
    for units in (99, 100, 101):
        for char in ("a", "한", "é", "😀", "\ud800", "\udfff"):
            width = 2 if char == "😀" else 1
            count, rest = divmod(units, width)
            key = char * count + "x" * rest
            yield 4, "settings-write", dict(changes=[dict(key=key, value=1)], confirmed=True)
            yield 4, "settings-write", dict(changes=[dict(key=key), None], confirmed=False)
    yield 4, "settings-write", dict(changes=[dict(key="x" * 101, value=0), None], confirmed=False)

    rng = random.Random(seed)
    for index in range(random_count):
        group, op, record = valid[index % len(valid)]
        changed = record.copy()
        for field in record:
            if rng.randrange(3) == 0:
                if field == "changes":
                    changed[field] = [
                        rng.choice([None, {"key": "x"}, {"key": "😀" * rng.randrange(48, 54), "value": {}}])
                        for _ in range(rng.randrange(67))
                    ]
                else:
                    changed[field] = rng.choice(ids if field.endswith("Id") else bad[field])
        yield group, op, changed


def prepare(work, args):
    lair = args.lair_copy.resolve() if args.lair_copy else None
    if lair is None:
        lair = work / "lair"
        copy_sources(lair)
    fixtures = list(cases(args.seed, args.random))
    fixture = work / "cases.json"
    fixture.write_text(json.dumps(fixtures), encoding="ascii")
    wire = work / "cases.txt"
    judge = [os.getenv("NODE", "node"), HERE / "judge.mjs", lair, fixture]
    run([*judge, "--wire", wire])
    return judge, wire, len(fixtures)


def harness():
    return (HERE / "harness.rs").read_text().replace(
        '"hand/smallin.rs"', json.dumps(str(HERE / "hand/smallin.rs"), ensure_ascii=False)
    )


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
        print(f"{label}/{lane}: {count} cases, {differences[-1]} unexplained", flush=True)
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
                               harness(), "smallin", ["--manifest", str(manifest)])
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
    parser.add_argument("--prepare-lair", type=Path, help="write a pinned Lair source tree and exit")
    parser.add_argument("--lair-copy", type=Path, help=f"tree containing the pinned sources at {COMMIT}")
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("--hand-only", action="store_true", help="use rustc and Node only")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=250)
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.prepare_lair:
        if args.prepare_lair.exists():
            parser.error("--prepare-lair requires a new directory")
        copy_sources(args.prepare_lair)
        return 0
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
                                   directory, harness(), "smallin", flags)
                if fixture:
                    clean = not any(compare(exe, fixture, directory, label))
                    failed |= not clean
                    if backend == "rust":
                        rust_clean = clean
                if args.only in (None, "perf"):
                    print(label, flush=True)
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
