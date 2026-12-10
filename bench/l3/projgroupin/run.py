"""Compare the project group and saved filter readers with pinned Lair and run mutation and timing smoke lanes."""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import random
import re
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
LAIR = Path(os.environ.get("LAIR_REPO", Path.home() / "Projects/lair"))
LAIR_COMMIT = "dc75b4738"
SOURCES = (
    "src/backend/inputs/project-groups.ts",
    "src/shared/requests/project-groups.ts",
    "src/backend/inputs/common.ts",
    "src/backend/requests/common.ts",
)
# The judged lines at LAIR_COMMIT: (path, first line, last line, sha256 of the lines joined by "\n"), in the order
# judge.mjs evaluates them: the shared constants, `identifier`, `CONTROL_CHARS`, `idSchema`, `fits`, then the schemas,
# `groupName`, `readRule` and `PROJECT_GROUPS_INPUTS`.
RANGES = [
    ("src/shared/requests/project-groups.ts", 4, 4, "4d7b99ae5e0e3c615afa0caf9dda3d4e443d7511fd20d3ae46454c01386b4753"),
    ("src/shared/requests/project-groups.ts", 14, 14, "17ca7281c675ef5f4d5f7d05d569710ae484dec93961c3c6ec166b962552131b"),
    ("src/shared/requests/project-groups.ts", 18, 18, "0306885f1279d8de2e973342beba7fc03729e327ddae1ecf90f6a1c6557c2f8a"),
    ("src/shared/requests/project-groups.ts", 22, 22, "ffbdbb2e0e4fd975e70c9e492e887dda5d51a7b64e184415c4d559e0ffdc0a08"),
    ("src/backend/requests/common.ts", 71, 71, "183ae81f8d47c853975466302679e53398a8a480e5c5627408e88e64cdec1cc3"),
    ("src/backend/inputs/common.ts", 26, 26, "a25129699a0ff50596dba5572409960ad48e147eb4d30894c5b38c5258fa962e"),
    ("src/backend/inputs/common.ts", 94, 94, "747c1421c69404edb154fe82145e8701b4dd90a66d1f16093124b66ab940cb71"),
    ("src/backend/inputs/common.ts", 89, 91, "ad73dcb4400823c5b5ab69dd5c680237e3ba53e5e80fdb3519c25401c056afac"),
    ("src/backend/inputs/project-groups.ts", 10, 73, "2e54bce0e0cb918fe0b3d4f7633b65274683897ddb4a2b725613ca22b2bd0f0b"),
]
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
    "keep duplicate IDs": ("if set_insert::<ref str>(inout seen, id) {", "if !set_insert::<ref str>(inout seen, id) {"),
    "reject nullable group": ("GroupField::Null => { return true; }", "GroupField::Null => { return false; }"),
    "move_wrong_ok": ("if !id_given(group_id) || mv == MoveField::Wrong {", "if !id_given(group_id) {"),
    "rule_states_absent_rejects": ("ListShape::Absent => { states_fine = true; }",
                                   "ListShape::Absent => { states_fine = false; }"),
    "activity_case": ('if string_eq(s, "7d") { return', 'if string_eq(s, "7d") || string_eq(s, "7D") { return'),
    "none_as_id": ("""match group_ref(vec_get::<String>(items, i64(i))) {
            None => { return false; }
            Some(_found) => {}""", """match group_ref(vec_get::<String>(items, i64(i))) {
            None => { return false; }
            Some(found) => { match found { GroupRef::NoGroup => { return false; } GroupRef::Id => {} } }"""),
    "filter_change_code": ("if !ruled { return GroupVerdict::FilterChangeError; }",
                           "if !ruled { return GroupVerdict::GroupChangeError; }"),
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


def fixed_cases():
    """Inputs the random generators rarely make."""
    def request(kind, **fields):
        out = dict(GOOD[kind], kind=kind)
        for key, value in fields.items():
            if value is MISSING:
                out.pop(key, None)
            else:
                out[key] = value
        return out

    def rule(**fields):
        return {key: value for key, value in fields.items() if value is not MISSING}

    for code in (*range(32), *range(127, 160), 0x2028, 0x2029):
        for name in (chr(code), chr(code) + "x", "x" + chr(code), "x" + chr(code) + "y"):
            yield request("create-project-group", name=name)
    for name in ("", " ", "   \u3000 "):
        yield request("create-project-group", name=name)
        yield request("update-project-group", name=name)
    for char, per in (("a", 1), ("é", 1), ("前", 1), ("😀", 2)):
        for units in (40, 41):
            name = char * (units // per) + "x" * (units % per)
            yield request("create-project-group", name=name)
            yield request("create-project-filter", name=name)
    for value in (ID[:35], ID, ID + "a", ID[:-1] + "B", ID.upper()):
        yield request("delete-project-filter", filterId=value)
        yield request("set-project-group", projectId=value)
        yield request("update-project-group", groupId=value)
    for value in (MISSING, -1, 1, 0, 2, "1", None):
        yield request("update-project-group", move=value)
        yield request("update-project-group", name=MISSING, move=value)
    for value in (MISSING, None, "none", ID, "bad", 5):
        yield request("set-project-group", groupId=value)
    for value in (MISSING, [], ["unread"], list(STATES), ["failed", "failed"], ["Running"], [None], "unread"):
        yield request("create-project-filter", rule=rule(states=value))
    for value in (MISSING, *ACTIVITIES, "", "7D", 7):
        yield request("create-project-filter", rule=rule(activity=value))
    for value in (MISSING, [], ["none"], [ID, ID.upper()], ["bad"], [1], ["none", ID, "none"]):
        yield request("create-project-filter", rule=rule(groupIds=value))
    for value in (MISSING, None, [], {}):
        yield request("update-project-filter", rule=value)
        yield request("update-project-filter", name=MISSING, rule=value)


def make_lair_copy(target):
    git = os.getenv("GIT") or (str(Path("/Library/Developer/CommandLineTools/usr/bin/git"))
                              if Path("/Library/Developer/CommandLineTools/usr/bin/git").exists()
                              else shutil.which("git"))
    for source in SOURCES:
        path = target / source
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(run([git, "-C", LAIR, "show", f"{LAIR_COMMIT}:{source}"]), encoding="utf-8")
    dist = target / "valibot/index.mjs"
    dist.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(LAIR / "node_modules/valibot/dist/index.mjs", dist)


def judged_source(lair):
    """The judged lines, each range asserted by number and sha256."""
    parts, count = [], 0
    for source, first, last, digest in RANGES:
        lines = (lair / source).read_text(encoding="utf-8").split("\n")
        text = "\n".join(lines[first - 1:last])
        if hashlib.sha256(text.encode()).hexdigest() != digest:
            raise RuntimeError(f"{source} {first}-{last} does not match {LAIR_COMMIT}")
        parts.append(text)
        count += last - first + 1
    print(f"source: {count} lines in {len(RANGES)} ranges match {LAIR_COMMIT} (number, sha256)")
    return "\n".join(parts) + "\n"


def prepare(work, args):
    lair = args.lair_copy
    if lair is None:
        lair = work / "lair"
        make_lair_copy(lair)
    judged = work / "judged.ts"
    judged.write_text(judged_source(lair), encoding="utf-8")
    random_cases = list(cases(args.seed, args.random))
    fixed = list(fixed_cases())
    fixtures = random_cases + fixed
    print(f"cases: {len(random_cases)} generated + {len(fixed)} fixed")
    fixture = work / "cases.json"
    fixture.write_text(json.dumps(fixtures), encoding="ascii")
    wire = work / "cases.txt"
    judge = [os.getenv("NODE", "node"), HERE / "judge.mjs", judged, lair / "valibot/index.mjs", fixture]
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


def function_body(source, name):
    """The braces of fn `name`, contract lines removed."""
    start = re.search(rf"^(?:pub )?fn {name}\b", source, re.M).start()
    text = re.sub(r"(?m)^\s*(?:requires|ensures|invariant|decreases)\b.*$", "", source[start:])
    depth = 0
    for i, char in enumerate(text):
        if char == "{":
            depth += 1
        elif char == "}":
            depth -= 1
            if depth == 0:
                return text[text.index("{"):i + 1]
    raise RuntimeError(f"no body: {name}")


def structure():
    """root.pruv against the hand Rust: the same types (with variant names) and fns in the same order, and per fn the
    same count of loops, ifs, matches, equality tests, pushes and set inserts."""
    hand = re.sub(r"//[^\n]*", "", (HERE / "hand/projgroupin.rs").read_text())
    root = re.sub(r"(?m)^\s*//[^\n]*", "", (HERE / "root.pruv").read_text())

    def types(source):
        found = re.findall(r"^(?:pub )?(struct|enum) (\w+) \{(.*?)\}", source, re.M | re.S)
        return [(kind, name, [m.strip().split(":")[0] for m in re.sub(r"\([^)]*\)", "", body).split(",") if m.strip()])
                for kind, name, body in found]

    def fns(source):
        return re.findall(r"^(?:pub )?fn (\w+)", source, re.M)

    def counts(body, patterns):
        return tuple(len(re.findall(pattern, body)) for pattern in patterns)

    diffs = 0
    if types(hand) != types(root):
        diffs += 1
        print(f"types differ:\n  hand {types(hand)}\n  root {types(root)}")
    if fns(hand) != fns(root):
        diffs += 1
        print(f"fns differ:\n  hand {fns(hand)}\n  root {fns(root)}")
    shared = (r"\bwhile\b", r"\bif\b", r"\bmatch\b")
    for name in fns(hand):
        if name not in fns(root):
            continue
        h = counts(function_body(hand, name), (*shared, r"==|!=", r"\.push\(", r"\.insert\("))
        r = counts(function_body(root, name), (*shared, r"==|!=|\bstring_eq\(", r"\bvec_push::", r"\bset_insert::"))
        if h != r:
            diffs += 1
            print(f"  {name}: loops/ifs/matches/eq/pushes/inserts hand {h}, root {r}")
    print(f"structure diff vs hand: {diffs} ({len(fns(hand))} fns, {len(types(hand))} types)")
    return diffs == 0


def memory(exe, label, lane):
    """allocations and peak heap bytes of ten calls of one cell, and the max RSS (KB) of that process"""
    process = subprocess.Popen([str(exe), "mem", label, lane], stdout=subprocess.PIPE, text=True)
    allocs, peak = process.stdout.read().split()
    _, status, usage = os.wait4(process.pid, 0)
    process.returncode = os.waitstatus_to_exitcode(status)
    if process.returncode:
        raise RuntimeError(f"mem {label} {lane}: exit {process.returncode}")
    rss = usage.ru_maxrss // 1024 if sys.platform == "darwin" else usage.ru_maxrss
    return f"allocs {allocs} peak {peak} B rss {rss} KB"


def perf(exe, rounds):
    print(run([exe, "perf", rounds]), end="")
    for label in ("name_ok L", "dedupe_ids M", "dedupe_ids L", "set_group tiny", "read_states M"):
        for lane in ("hand", "pruv"):
            print(f"{label:16} {lane}: {memory(exe, label, lane)}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, help=f"tree containing the pinned sources and Valibot at {LAIR_COMMIT}")
    parser.add_argument("--make-lair-copy", type=Path)
    parser.add_argument("--only", choices=("cases", "mutants", "perf", "structure"))
    parser.add_argument("--hand-only", action="store_true", help="use rustc and Node only")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=250)
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.make_lair_copy:
        make_lair_copy(args.make_lair_copy)
        return 0
    if args.only == "structure":
        return int(not structure())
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
        failed = args.only is None and not structure()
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
                    perf(exe, args.rounds)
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
