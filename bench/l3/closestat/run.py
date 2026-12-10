"""Run the LMAP-GL oracle comparison, mutations, and performance smoke cells."""
import argparse
import importlib.util
import itertools
import json
import os
from pathlib import Path
import random
import shutil
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
WORK = HERE / "work"
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
COMMIT = "85998d42"
SOURCES = ("src/backend/close-status.ts", "src/logic/approval-override.ts")
MUTANTS = {
    "include compaction": ("if !rows.compaction[r] {", "if rows.compaction[r] {"),
    "accept any matching completion": ("if i > start && rows.completed[i - 1] {", "if i > start {"),
    "cap ending at one": ("if i > start && rows.completed[i - 1] {\n        count = count + 1;",
                          "if i > start && rows.completed[i - 1] {\n        count = 1;"),
    "skip export": ("return base + 1;", "return base;"),
    "count non-temporary": ("if temporary[i] {", "if !temporary[i] {"),
    "include full approval": ("if code != -1 && code != 0", "if code != -1"),
}


def make_lair_copy(directory):
    for path in SOURCES:
        data = subprocess.check_output(["git", "-C", str(LAIR), "show", f"{COMMIT}:{path}"])
        target = directory / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
    return directory


def gen_cases(seed, count):
    def case(label, sessions=(), active=(), preparing=0, exporting=False):
        return dict(label=label, sessions=sessions, active=active, preparing=preparing, exporting=exporting)

    def session(turns=(), **fields):
        return dict(turns=turns, **fields)

    done = dict(id="same", completedAt="now")
    pending = dict(id="same")
    incomplete = dict(id="same", completedAt="")
    run = dict(turnId="same")
    yield case("empty")
    yield case("export and preparing", preparing=4, exporting=True)
    yield case("unknown session", active=[("missing", run)])
    yield case("empty session", [("s", session())], [("s", run)])
    for turns in ([done], [done, pending], [incomplete, done], [done, incomplete],
                  [done, dict(id="different")], [dict(id="different", completedAt="now")]):
        yield case(f"turns {turns}", [("s", session(turns))], [("s", run)])
    for compaction_id in ("", "job"):
        yield case(f"compaction {compaction_id!r}", [("s", session([done]))],
                   [("s", dict(run, compactionId=compaction_id))])
    yield case("session bounds", [("a", session([done])), ("b", session([pending]))],
               [("a", run), ("b", run)])
    yield case("two ending runs", [("a", session([done])), ("b", session([done]))],
               [("a", run), ("b", run)])
    for oid in ("", "\0", "\u00e9", "e\u0301", "\U0001f600", "\ud55c\uae00"):
        yield case(f"Unicode or empty id {oid!r}", [("s", session([done, dict(id=oid, completedAt="yes")]))],
                   [("s", dict(turnId=oid))])

    omitted = object()
    overrides = (omitted, "", "full", "ask", "workspace", "other")
    values = (omitted, None, False, 0, "", True, 1, "false", [], {})
    for override, run_as, assistant in itertools.product(overrides, values, values):
        fields = {key: value for key, value in zip(
            ("approvalOverride", "runAs", "settingsAssistant"), (override, run_as, assistant)
        ) if value is not omitted}
        yield case(f"approval {fields}", [("s", session(**fields))])
    yield case("temporary flags", [("a", session(temporary=True)),
                                   ("b", session(temporary=False)), ("c", session())])

    rng = random.Random(seed)
    ids = ("", "a", "b", "\u00e9", "e\u0301", "\U0001f600")
    for index in range(count):
        sessions = []
        active = []
        size = rng.randrange(18)
        for row in range(size):
            turns = [dict(id=rng.choice(ids), **rng.choice(
                ({}, {"completedAt": ""}, {"completedAt": "now"}))) for _ in range(rng.randrange(12))]
            fields = {"temporary": rng.choice((True, False))}
            for key, pool in zip(("approvalOverride", "runAs", "settingsAssistant"), (overrides, values, values)):
                value = rng.choice(pool)
                if value is not omitted:
                    fields[key] = value
            sessions.append((str(row), session(turns, **fields)))
        for row in range(size + 2):
            if rng.choice((True, False)):
                active.append((str(row), dict(turnId=rng.choice((*ids, "absent")),
                                              **rng.choice(({}, {"compactionId": ""}, {"compactionId": "job"})))))
        yield case(f"random {index}", sessions, active, rng.randrange(10), bool(rng.getrandbits(1)))


def js_truth(value):
    # JSON arrays and objects are truthy in JavaScript, including empty ones.
    return isinstance(value, (list, dict)) or bool(value)


def encode(test):
    def hex_id(value):
        return value.encode("utf-8").hex() or "-"

    ranges = {}
    turns = []
    sessions = dict(test["sessions"])
    active = dict(test["active"])
    for key, session in sessions.items():
        start = len(turns)
        turns.extend(session["turns"])
        ranges[key] = start, len(turns)

    words = [len(active), test["preparing"], int(test["exporting"]), len(turns)]
    for turn in turns:
        words.extend((hex_id(turn["id"]), int(js_truth(turn.get("completedAt")))))
    for key, run in active.items():
        words.extend((*ranges.get(key, (0, 0)), hex_id(run["turnId"]),
                      int(js_truth(run.get("compactionId")))))
    words.append(len(sessions))
    for session in sessions.values():
        override = session.get("approvalOverride")
        code = {"full": 0, "ask": 1, "workspace": 2}.get(override, -2) if js_truth(override) else -1
        words.extend((int(js_truth(session.get("temporary"))), code,
                      int(js_truth(session.get("runAs"))),
                      int(js_truth(session.get("settingsAssistant")))))
    return " ".join(map(str, words))


def prepare_cases(args):
    tests = list(gen_cases(args.seed, args.random))
    copy = args.lair_copy
    if copy is None:
        copy = make_lair_copy(WORK / "lair") if LAIR.is_dir() else "-"
    cases = WORK / "cases.json"
    wire = WORK / "cases.txt"
    cases.write_text(json.dumps(tests), encoding="ascii")
    wire.write_text("".join(encode(test) + "\n" for test in tests), encoding="ascii")
    expected = subprocess.check_output([os.getenv("NODE", "node"), HERE / "judge.mjs", copy, cases],
                                       text=True).splitlines()
    if len(expected) != len(tests):
        raise RuntimeError(f"Node returned {len(expected)} outputs for {len(tests)} cases")
    return tests, wire, [json.loads(line) for line in expected]


def compare(exe, fixture, run, label, hand_only=False):
    tests, wire, expected = fixture
    results = run([exe, "cases", wire]).splitlines()
    if len(results) != len(tests):
        raise RuntimeError(f"{label}: {len(results)} outputs for {len(tests)} cases")
    differences = [0, 0]
    for test, want, line in zip(tests, expected, results):
        hand, pruv = map(json.loads, line.split("\t"))
        for index, got in enumerate((hand,) if hand_only else (hand, pruv)):
            if got != want:
                differences[index] += 1
                if differences[index] <= 3:
                    impl = ("hand", "Pruv")[index]
                    print(f"{label} {impl} {test['label']}: expected {want}, got {got}")
    counts = f"hand={differences[0]}"
    if not hand_only:
        counts += f", Pruv={differences[1]}"
    print(f"{label}: {len(tests)} cases, differences {counts}", flush=True)
    return differences


def build_mutants(common, compiler, run, harness, fixture):
    root = (HERE / "root.pruv").read_text()
    killed = 0
    for index, (name, (before, after)) in enumerate(MUTANTS.items()):
        if root.count(before) != 1:
            raise RuntimeError(f"mutation anchor must be unique: {name}")
        directory = WORK / f"mutant_{index}"
        directory.mkdir(exist_ok=True)
        mutant = directory / "root.pruv"
        mutant.write_text(root.replace(before, after, 1))
        manifest = directory / "pruv.json"
        manifest.write_bytes((HERE / "pruv.json").read_bytes())
        try:
            exe = common.build(compiler, run, "rs", "rust", mutant, directory,
                               harness, f"closestat_{index}", ["--manifest", str(manifest)])
        except RuntimeError as error:
            if "'stage': 'verify'" in str(error) and "timeout" not in str(error).lower():
                print(f"mutant {name}: rejected by verify")
                killed += 1
            else:
                print(f"mutant {name}: build error: {error}", file=sys.stderr)
            continue
        hand, pruv = compare(exe, fixture, run, f"mutant {name}")
        killed += int(hand == 0 and pruv > 0)
    print(f"mutants: {killed}/{len(MUTANTS)} killed")
    return killed == len(MUTANTS)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=3000)
    parser.add_argument("--rounds", type=int, default=9)
    parser.add_argument("--hand-only", action="store_true")
    copies = parser.add_mutually_exclusive_group()
    copies.add_argument("--lair-copy", type=Path)
    copies.add_argument("--make-lair-copy", type=Path)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("rounds must be positive and random must be nonnegative")
    if args.make_lair_copy:
        make_lair_copy(args.make_lair_copy)
        return 0
    if args.hand_only and args.only != "cases":
        parser.error("--hand-only requires --only cases")

    WORK.mkdir(exist_ok=True)
    os.environ["TMPDIR"] = str(WORK)
    harness = (HERE / "harness.rs").read_text().replace("@HAND@", str(HERE / "hand/closestat.rs"))
    fixture = prepare_cases(args) if args.only != "perf" else None
    if args.hand_only:
        def run(command):
            return subprocess.check_output(list(map(str, command)), text=True)

        main_rs = WORK / "hand_main.rs"
        main_rs.write_text(harness)
        exe = WORK / "hand_runner"
        rustc = shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
        run([rustc, "--edition", "2021", "-O", "--cfg", "hand_only", main_rs, "-o", exe])
        return int(any(compare(exe, fixture, run, "hand-only", hand_only=True)))

    spec = importlib.util.spec_from_file_location("l3_common", HERE.parent / "supervisor/common.py")
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    compiler, run = common.configure(WORK)
    flags = ["--manifest", str(HERE / "pruv.json")]
    rust_clean = False
    failed = False
    for backend in ("rust",) if args.only == "mutants" else ("rust", "llvm"):
        label = f"rs/{backend}"
        try:
            exe = common.build(compiler, run, "rs", backend, HERE / "root.pruv",
                               WORK / backend, harness, "closestat", flags)
            if fixture:
                clean = not any(compare(exe, fixture, run, label))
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
            failed |= not build_mutants(common, compiler, run, harness, fixture)
        else:
            print("mutants: blocked by rs/rust baseline")
            failed = True
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
