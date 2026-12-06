"""Compare the project group and saved filter readers with pinned Lair and run mutation and timing smoke lanes."""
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
COMMIT = "8bd72631"
SOURCES = (
    "src/backend/inputs/project-groups.ts",
    "src/shared/requests/project-groups.ts",
    "src/backend/inputs/common.ts",
    "src/backend/requests/common.ts",
)
ID = "abcdef00-1234-abcd-5678-0123456789ab"
OTHER = "12345678-1234-1234-1234-123456789abc"
STATES = ("attention", "running", "unread", "failed")
ACTIVITIES = ("today", "7d", "30d")
MISSING = object()
RULE = {"states": ["unread", "running", "unread"], "activity": "7d",
        "groupIds": [OTHER, "none", ID, OTHER, ID.upper(), "none"]}
GOOD = {
    "create-project-group": {"name": " Group ", "projectId": ID},
    "update-project-group": {"groupId": ID, "name": " Group ", "move": -1},
    "delete-project-group": {"groupId": ID},
    "set-project-group": {"projectId": ID, "groupId": None},
    "create-project-filter": {"name": " Filter ", "rule": RULE},
    "update-project-filter": {"filterId": ID, "name": " Filter ", "rule": RULE},
    "delete-project-filter": {"filterId": ID},
}
MUTANTS = {
    "shift identifier hyphen": ("if i == 8 || i == 13", "if i == 9 || i == 13"),
    "raise name cap": ("utf16_fits(trimmed, 40)", "utf16_fits(trimmed, 41)"),
    "skip raw C1 control": ("c == 194 && n - i >= 2", "c == 193 && n - i >= 2"),
    "skip BOM trim": ("c == 239 && b == 187 && d == 191", "c == 239 && b == 187 && d == 190"),
    "keep duplicate IDs": ("if fresh { out = vec_push", "if !fresh { out = vec_push"),
    "reject nullable group": ("if project && key && (group == 1 || group == 2)", "if project && key && group == 2"),
}

def run(command):
    result = subprocess.run(list(map(str, command)), capture_output=True, text=True, timeout=600)
    if result.returncode:
        raise RuntimeError(f"{command}: exit {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result.stdout



def cases(seed, random_count):
    def change(kind, **fields):
        request = dict(GOOD[kind], kind=kind)
        for key, value in fields.items():
            if value is MISSING:
                request.pop(key, None)
            else:
                request[key] = value
        return request

    def sized(char, units):
        count, remainder = divmod(units, 2 if char == "😀" else 1)
        return char * count + "x" * remainder

    for kind, good in GOOD.items():
        yield change(kind)
        yield {"kind": kind}
        for field in good:
            for value in (MISSING, None, {}, [], False, 2, ""):
                yield change(kind, **{field: value})
    yield {"kind": "unknown"}
    yield {"kind": 8}
    yield {}
    yield change("update-project-group", name=MISSING, move=MISSING)
    yield change("update-project-filter", name=MISSING, rule=MISSING)
    for value in (-1, 1, 0, -1.5, "-1", True):
        yield change("update-project-group", name=MISSING, move=value)
    for value in (MISSING, None, ID, ID.upper(), OTHER, "none", 5, ""):
        yield change("set-project-group", groupId=value)

    names = ["", " ", "a", " a ", "a b", "\u200bx\u200b", "\x85x", "a\n", "\na"]
    spaces = "\t\n\v\f\r \u00a0\u1680" + "".join(map(chr, range(0x2000, 0x200b))) + "\u2028\u2029\u202f\u205f\u3000\ufeff"
    for char in spaces:
        names.extend((char, char + "x", "x" + char, char + "x" + char))
    names.extend((spaces + "x" + spaces, " \u00a0\ufeff\u3000x\u3000\ufeff\u00a0 ", "\u180ex\u180e"))
    for code in (*range(32), *range(127, 160), 0x2028, 0x2029, 0x00a0, 0x2027, 0x202a):
        names.append("a" + chr(code) + "b")
    for char in ("x", "é", "前", "😀"):
        for units in (1, 39, 40, 41):
            names.extend((sized(char, units), " \u3000" + sized(char, units) + "\ufeff "))
    for value in names:
        yield {"probe": value}
        yield change("create-project-group", name=value)
        yield change("update-project-filter", name=value)

    for value in (ID, ID.upper(), ID[:-1], ID + "f", ID + "\n", ID.replace("-", "_"),
                  ID.replace("a", "g"), *[sized(c,n) for c in ("x","é","前","😀") for n in (35,36,37)]):
        yield change("delete-project-group", groupId=value)

    for field, values in (
        ("states", ([], list(STATES), list(reversed(STATES))*2, ["running", "running"],
                    ["Running"], ["bogus"], [None], [1], None, False, {})),
        ("activity", (*ACTIVITIES, "", "7D", None, 7, [], {})),
        ("groupIds", ([], [ID, "none", ID, ID.upper(), "none"], ["none"], ["None"],
                      [""], [None], [5], None, False, {})),
    ):
        for value in values:
            yield change("create-project-filter", rule={**RULE, field: value})
    for value in ({}, [], {"states": [], "groupIds": []}, {"unused": True}, RULE):
        yield change("create-project-filter", rule=value)
        yield change("update-project-filter", name=MISSING, rule=value)

    rng = random.Random(seed)
    for _ in range(random_count):
        kind = rng.choice(tuple(GOOD))
        field = rng.choice(tuple(GOOD[kind]))
        values = (MISSING, None, 0, -1, 1, ID, rng.choice(names), False, [], RULE)
        yield change(kind, **{field: rng.choice(values)})
        yield change("create-project-filter", rule={
            "states": rng.choices(STATES, k=rng.randrange(12)),
            "groupIds": rng.choices((ID, ID.upper(), OTHER, "none"), k=rng.randrange(12)),
            "activity": rng.choice(ACTIVITIES),
        })


def make_lair_copy(target):
    git = os.getenv("GIT") or (str(Path("/Library/Developer/CommandLineTools/usr/bin/git"))
                              if Path("/Library/Developer/CommandLineTools/usr/bin/git").exists()
                              else shutil.which("git"))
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
    fixtures = list(cases(args.seed, args.random))
    fixture = work / "cases.json"
    fixture.write_text(json.dumps(fixtures), encoding="ascii")
    wire = work / "cases.txt"
    judge = [os.getenv("NODE", "node"), HERE / "judge.mjs", lair, fixture]
    run([*judge, "--wire", wire])
    return judge, wire, len(fixtures)


def harness():
    return (HERE / "harness.rs").read_text().replace(
        '"hand/projgroupin.rs"', json.dumps(str(HERE / "hand/projgroupin.rs"), ensure_ascii=False)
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
                               harness(), "projgroupin", ["--manifest", str(manifest)])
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
                                   directory, harness(), "projgroupin", flags)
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
