"""Compare the schedule input readers with pinned Lair and run mutation and timing smoke lanes."""
import argparse
from collections import defaultdict
import importlib.util
import json
import os
from pathlib import Path
import random
import shutil
import statistics
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
COMMIT = "dc75b4738"
SOURCES = (
    "src/backend/inputs/schedules.ts",
    "src/shared/schedules.ts",
    "src/shared/task-actions.ts",
    "src/backend/inputs/common.ts",
    "src/backend/requests/common.ts",
)

ID = "abcdef00-1234-abcd-5678-0123456789ab"
REF = "ABCDef-1"
MISSING = object()
TASKS = (
    "task-action-get", "task-action-set", "task-state-get", "task-state-detail-get",
    "task-dry-run", "task-dry-run-get", "task-run-retry", "task-resume",
    "task-handoff-show", "task-shot-get", "task-wait-answer", "task-export",
    "task-import", "task-webhook-info",
)
NUMBERS = {"idleSeconds": -1.25, "retryMax": 0, "retryDelaySeconds": 1, "aiDailyMax": 1e100}
CHAIN = {"maxDepth": -123, "maxPerRoot": 0.25, "maxPerHour": 3, "ignored": True}
SETTINGS = {"command": "x", **NUMBERS, "deliver": {"sessionId": "", "prefix": "前"}, "chain": CHAIN}
ITEM = {"ref": "one", "name": "", "definition": {"any": True}, "needs": [{"name": "x", "label": "y"}],
        "action": {"command": "x", **NUMBERS, "deliver": {"prefix": ""}, "chain": CHAIN}, "ignored": 1}
BUNDLE = {"format": "lair-task-export", "version": 1, "exportedAt": "", "tasks": [ITEM]}
GOOD = {
    "schedule-save": {"requestId": ID, "id": ID, "taskForm": True, "command": "", "schedule": {"valid": True}},
    "schedule-link": {"id": ID, "chat": True},
    "schedule-precheck-get": {"id": ID},
    "schedule-local-log": {"id": ID, "offset": 0},
    "schedule-action": {"id": REF, "action": "run", "requestId": ID, "eventKey": "x"},
    "schedule-list": {},
    "schedule-finish": {"id": ID, "note": ""},
    **{kind: {"id": REF} for kind in TASKS},
    "task-action-set": {"id": REF, "settings": SETTINGS},
    "task-dry-run-get": {"id": REF, "runId": ID},
    "task-run-retry": {"id": REF, "eventId": ID},
    "task-shot-get": {"id": REF, "name": "hi"},
    "task-wait-answer": {"id": REF, "eventId": ID, "values": {"x": "y"}},
    "task-export": {"ids": [ID]},
    "task-import": {"bundle": BUNDLE},
}
MUTANTS = {
    "shift identifier hyphen": ("if i == 8 || i == 13", "if i == 9 || i == 13"),
    "allow leading dash": ("(i > 0 && c == 45); }", "(i >= 0 && c == 45); }"),
    "raise event cap": ("TextField::EventKey => { return 300; }", "TextField::EventKey => { return 301; }"),
    "drop nullable null": ("Field::Null => { return Kept::Null; }", "Field::Null => { return Kept::Omitted; }"),
    "allow empty transfer": ("{ return count >= 1 && count <= 100; }", "{ return count >= 0 && count <= 100; }"),
    "zero-based import issue": ("return Some(i + 1);", "return Some(i);"),
    "chats delete with any action": ("Chats::Delete => { return a == Action::Delete; }",
                                     "Chats::Delete => { return true; }"),
    "other chats ignored": ("Chats::Other => { return false; }", "Chats::Other => { return true; }"),
    "editing save requires a valid schedule": ("if editing { return schedule != ScheduleArg::NotObject; }",
                                               "if editing { return schedule == ScheduleArg::Valid; }"),
    "editing save accepts a non-object": ("if editing { return schedule != ScheduleArg::NotObject; }",
                                          "if editing { return true; }"),
}
PERF_CELLS = (("export_M", 20_000), ("export_L", 20_000), ("settings_M", 20_000),
              ("tiny_offset", 1_000_000), ("action", 1_000_000), ("build_L", 20_000))


def run(command):
    result = subprocess.run(list(map(str, command)), capture_output=True, text=True, timeout=600)
    if result.returncode:
        raise RuntimeError(f"{command}: exit {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result.stdout



def replace_at(value, path, replacement):
    key, *rest = path
    if isinstance(value, list):
        changed = list(value)
        changed[key] = replace_at(value[key], rest, replacement) if rest else replacement
        return changed
    changed = dict(value)
    if rest:
        changed[key] = replace_at(value[key], rest, replacement)
    elif replacement is MISSING:
        changed.pop(key, None)
    else:
        changed[key] = replacement
    return changed


def cases(seed, random_count):
    def request(op, data):
        return op, dict(data, kind=op)

    def change(op, path, value):
        return request(op, replace_at(GOOD[op], path, value))

    for op, value in GOOD.items():
        yield request(op, value)
        yield request(op, {})
    yield request("unknown", {"id": REF})
    yield request("unknown", {"id": "invalid"})
    yield "unknown", {"id": REF}
    yield "unknown", {"id": REF, "kind": 12}
    for path in ([], ["bundle"], ["bundle", "tasks"], ["other", "tasks", 0],
                 ["bundle", "other", 0], ["bundle", "tasks", "1"], ["bundle", "tasks", 0],
                 ["bundle", "tasks", 99], ["bundle", "tasks", 4294967294, "ref"]):
        yield "issue", path

    for value in ("pause", "resume", "run", "delete", "seen", "", "Run", "stop", None, [], "run\n"):
        yield change("schedule-action", ("action",), value)
    for value in (ID.upper(), ID[:-1], ID + "f", ID.replace("-", "a", 1), ID + "\n", "한" + ID[1:],
                  "-" + ID[1:], "a-bcdef0", "--------", "a-------", "0", "0000000", "0" * 8,
                  "a" * 9, "F" * 35, "A" * 36, "e" * 37, "", None, 123):
        for op, path in (("schedule-precheck-get", ("id",)), ("schedule-action", ("id",)),
                         ("task-action-get", ("id",)), ("task-export", ("ids",))):
            yield change(op, path, [value] if op == "task-export" else value)
    for value in (-1, 0, 1, -0.0, 0.25, -0.1, 2**53, 1e100, -1e100, True, "0", None, []):
        yield change("schedule-local-log", ("offset",), value)
    for op, path in (("schedule-link", ("chat",)), ("schedule-save", ("schedule",))):
        yield change(op, path, False)
    for action in ("pause", "resume", "run", "delete", "seen"):
        data = dict(GOOD["schedule-action"], action=action)
        yield request("schedule-action", data)
        for chats in (MISSING, "delete", "Delete", "", True, None):
            yield request("schedule-action", replace_at(data, ("chats",), chats))
    for data in (GOOD["schedule-save"], replace_at(GOOD["schedule-save"], ("id",), MISSING)):
        for schedule in ({"valid": True}, {"valid": False}, [], None, True, "x", MISSING):
            yield request("schedule-save", replace_at(data, ("schedule",), schedule))
    for value in (ID, "", 7):
        yield request("schedule-list", {"id": value})

    item_path = ("bundle", "tasks", 0)
    text_caps = (
        ("schedule-action", ("eventKey",), 300, True),
        ("task-action-set", ("settings", "command"), 2200, False),
        ("task-action-set", ("settings", "deliver", "sessionId"), 200, False),
        ("task-action-set", ("settings", "deliver", "prefix"), 4200, False),
        ("task-shot-get", ("name",), 100, False),
        ("task-wait-answer", ("values", "x"), 4000, False),
        ("task-import", ("bundle", "exportedAt"), 64, False),
        ("task-import", item_path + ("ref",), 200, True),
        ("task-import", item_path + ("name",), 200, False),
        ("task-import", item_path + ("needs", 0, "name"), 64, False),
        ("task-import", item_path + ("needs", 0, "label"), 200, False),
        ("task-import", item_path + ("action", "command"), 2200, False),
        ("task-import", item_path + ("action", "deliver", "prefix"), 4200, False),
    )

    def sized(char, n):
        count, rest = divmod(n, 2 if char == "😀" else 1)
        return char * count + "x" * rest

    for n in (7, 8, 9, 35, 36, 37):
        for char in ("a", "é", "한", "😀"):
            yield change("schedule-action", ("id",), sized(char, n))
    for n in (35, 36, 37):
        for char in ("a", "é", "한", "😀"):
            yield change("schedule-precheck-get", ("id",), sized(char, n))

    for op, path, cap, nonempty in text_caps:
        for n in (0, 1, 2, cap - 1, cap, cap + 1) if nonempty else (0, cap - 1, cap, cap + 1):
            for char in ("x", "é", "한", "😀", "\ud800"):
                yield change(op, path, sized(char, n))
        for value in (MISSING, None, 0, []):
            yield change(op, path, value)

    for n in (63, 64, 65):
        for char in ("x", "é", "한", "😀", "\ud800"):
            yield change("task-wait-answer", ("values",), {sized(char, n): "answer"})
    for count in (0, 1, 2, 19, 20, 21, 99, 100, 101):
        yield change("task-export", ("ids",), [ID] * count)
        yield change("task-import", ("bundle", "tasks"), [ITEM] * count)
        yield change("task-wait-answer", ("values",), {str(i): "ok" for i in range(count)})
        yield change("task-import", item_path + ("needs",), [{"name": "", "label": ""}] * count)
    yield change("task-wait-answer", ("values",), {"constructor": 1, "__proto__": None, "prototype": []})
    for index in (0, 1, 98, 99, 100):
        items = [ITEM] * 101
        items[index] = dict(ITEM, ref="")
        yield change("task-import", ("bundle", "tasks"), items[:max(2, index + 1)])
    yield change("task-import", ("bundle", "tasks"), [ITEM, dict(ITEM, needs=None), dict(ITEM, ref="")])
    yield change("task-import", ("bundle",), dict(BUNDLE, format="wrong", tasks=[{"ref": ""}]))
    for version in (0, 2, "1", True):
        yield change("task-import", ("bundle", "version"), version)

    variants = (
        ("schedule-save", ("id",)), ("schedule-save", ("taskForm",)), ("schedule-save", ("command",)),
        ("schedule-finish", ("note",)), ("schedule-local-log", ("offset",)),
        ("schedule-action", ("requestId",)), ("task-run-retry", ("eventId",)),
        ("task-dry-run-get", ("runId",)), ("task-export", ("ids",)),
        ("task-action-set", ("settings",)), ("task-action-set", ("settings", "deliver")),
        ("task-action-set", ("settings", "chain")),
        *(("task-action-set", ("settings", k)) for k in NUMBERS),
        *(("task-action-set", ("settings", "chain", k)) for k in CHAIN if k != "ignored"),
        ("task-wait-answer", ("values",)), ("task-wait-answer", ("eventId",)),
        ("task-import", ("bundle",)), ("task-import", ("bundle", "format")),
        ("task-import", ("bundle", "version")), ("task-import", ("bundle", "tasks")),
        ("task-import", item_path), ("task-import", item_path + ("definition",)),
        ("task-import", item_path + ("action",)), ("task-import", item_path + ("action", "deliver")),
        ("task-import", item_path + ("action", "chain")), ("task-import", item_path + ("needs",)),
        *(("task-import", item_path + ("action", k)) for k in NUMBERS),
    )
    for op, path in variants:
        for value in (MISSING, None, False, "bad", [], {}, 1.25, 1):
            if value is MISSING and isinstance(path[-1], int):
                continue
            yield change(op, path, value)
    for value in (None, False, "", {}, {"name": "", "label": ""}):
        yield change("task-import", item_path + ("needs",), [value])
    for a in ({"deliver": None, "chain": CHAIN}, {"deliver": {"sessionId": ID}, "chain": None},
              {"deliver": None}, {"chain": None}, {"unknown": "ignored"}):
        yield change("task-action-set", ("settings",), a)

    rng = random.Random(seed)
    choices = [(op, path) for op, path in variants if not isinstance(path[-1], int)]
    for _ in range(random_count):
        op, path = rng.choice(choices)
        yield change(op, path, rng.choice((MISSING, None, True, -1, 0, 1, 9.5, ID, REF, {}, [])))
        op, path, cap, _ = rng.choice(text_caps)
        yield change(op, path, sized(rng.choice(("A", "é", "한", "😀")), rng.randrange(cap + 2)))


def fixed_cases():
    """Hand-picked inputs that random generation rarely reaches (LMAPWXWY-T1); counted separately."""
    def request(op, data):
        return op, dict(data, kind=op)

    def change(op, path, value):
        return request(op, replace_at(GOOD[op], path, value))

    item = ("bundle", "tasks", 0)
    texts = (
        ("schedule-action", ("eventKey",)), ("task-shot-get", ("name",)),
        ("task-import", item + ("ref",)), ("task-import", item + ("name",)),
        ("task-import", item + ("needs", 0, "name")), ("task-import", item + ("needs", 0, "label")),
        ("task-wait-answer", ("values", "x")),
        ("task-action-set", ("settings", "deliver", "prefix")),
        ("task-import", item + ("action", "deliver", "prefix")),
        ("task-action-set", ("settings", "command")), ("task-import", item + ("action", "command")),
    )
    ids = (
        ("schedule-precheck-get", ("id",), ID), ("task-export", ("ids", 0), ID),
        ("task-run-retry", ("eventId",), ID), ("schedule-action", ("id",), REF),
        ("task-action-get", ("id",), REF),
    )
    # Controls, quote, backslash, line/paragraph separators, BOM and a lone surrogate.
    for char in [chr(n) for n in range(32)] + ['"', "\\", "\u2028", "\u2029", "\ufeff", "\ud800"]:
        for op, path in texts:
            yield change(op, path, char)
            yield change(op, path, "a" + char + "b")
        for op, path, good in ids:
            yield change(op, path, char + good[1:])
            yield change(op, path, good[:-1] + char)
    for op, path in texts:
        yield change(op, path, "")
    for op, path, _ in ids:
        yield change(op, path, "")
    yield change("task-export", ("ids",), [])
    yield change("task-import", ("bundle", "tasks"), [])
    yield change("task-import", item + ("needs",), [])
    for settings in ({}, {"deliver": None}, {"chain": None}, {"deliver": None, "chain": None}):
        yield change("task-action-set", ("settings",), settings)


def make_lair_copy(target):
    git = os.getenv("GIT") or shutil.which("git")
    for source in SOURCES:
        path = target / source
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(run([git, "-C", LAIR, "show", f"{COMMIT}:{source}"]), encoding="utf-8")
    dist = target / "valibot/index.mjs"
    dist.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(LAIR / "node_modules/valibot/dist/index.mjs", dist)


def prepare(work, args):
    lair = args.lair_copy
    if lair is None:
        lair = work / "lair"
        make_lair_copy(lair)
    fixed = list(fixed_cases())
    fixtures = list(cases(args.seed, args.random)) + fixed
    print(f"fixtures: {len(fixtures)} (seed {args.seed}, random {args.random}, fixed {len(fixed)})", flush=True)
    fixture = work / "cases.json"
    fixture.write_text(json.dumps(fixtures), encoding="ascii")
    wire = work / "cases.txt"
    judge = [os.getenv("NODE", "node"), HERE / "judge.mjs", lair, fixture]
    run([*judge, "--wire", wire])
    return judge, wire, len(fixtures)


def harness():
    return (HERE / "harness.rs").read_text().replace(
        '"hand/schedulein.rs"', json.dumps(str(HERE / "hand/schedulein.rs"), ensure_ascii=False)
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
                               harness(), "schedulein", ["--manifest", str(manifest)])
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


def perf(exe, backend, rounds):
    samples = defaultdict(list)
    for row in run([exe, "perf", rounds]).splitlines():
        lane, cell, ns = row.split()
        samples[lane, cell].append(int(ns))
    for cell, count in PERF_CELLS:
        hand, pruv = (samples[lane, cell] for lane in ("hand", "pruv"))
        if len(hand) != rounds or len(pruv) != rounds:
            raise RuntimeError(f"incomplete perf samples for {cell}")
        h, p = statistics.median(hand), statistics.median(pruv)
        print(f"rs/{backend} {cell}: smoke n={count}, hand={h:g} ns, Pruv={p:g} ns, {p / h:.3f}x")
        memory = {lane: run([exe, "mem", lane, cell]).split() for lane in ("hand", "pruv")}
        print(f"rs/{backend} {cell}: " + ", ".join(
            f"{name} hand={memory['hand'][i]} Pruv={memory['pruv'][i]}"
            for i, name in enumerate(("allocs", "peak_heap_bytes", "max_rss_bytes"))), flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, help=f"tree containing the pinned sources and Valibot at {COMMIT}")
    parser.add_argument("--make-lair-copy", type=Path)
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("--hand-only", action="store_true", help="use rustc and Node only")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=250)
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.make_lair_copy:
        make_lair_copy(args.make_lair_copy)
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
                                   directory, harness(), "schedulein", flags)
                if fixture:
                    clean = not any(compare(exe, fixture, directory, label))
                    failed |= not clean
                    if backend == "rust":
                        rust_clean = clean
                if args.only in (None, "perf"):
                    perf(exe, backend, args.rounds)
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
