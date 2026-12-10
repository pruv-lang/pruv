"""Compare Smallin verdicts with the pinned Lair readers."""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import random
import re
import shutil
import statistics
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
LAIR = Path(os.environ.get("LAIR_REPO", Path.home() / "Projects/lair"))
LAIR_COMMIT = "dc75b4738"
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
# The judged lines (path, first, last, sha256 of the lines joined by "\n"). judge.mjs reads them in this order; the
# first seven are the input files holding SESSION_PARENT_INPUTS, COMMAND_ALLOWS_INPUTS, ATTACHMENT_CLIP_INPUTS,
# CLI_INPUTS, SETTINGS_COMPARE_INPUTS, BUDGET_INPUTS and SESSION_APPROVAL_INPUTS, then identifier, fits,
# idSchema, sessionSchema, approvalModeSchema, CLI_LIST_MAX_LIMIT, BUDGET_SIZES, BudgetSize (2 ranges), ApprovalMode.
RANGES = (
    ("src/backend/inputs/session-parent.ts", 5, 30, "cfeadf77eea0c2eaa0a1853d1f354960815af7cdc33ce351d9cd7250eee30b2d"),
    ("src/backend/inputs/command-allows.ts", 7, 20, "20eeff9bf0dffa470fb32d2eaa4dd2a822cfe7b6eb1fffc71173ae878db00969"),
    ("src/backend/inputs/attachment-clips.ts", 5, 17, "303a1da4fd1a2ee8f1c021a9e13f79835445e0f346535ee46fe7e3aead539aca"),
    ("src/backend/inputs/cli.ts", 8, 15, "a313b7b67eca02f5a82e9a0084b8ce69bdc56dc8c277de8eced98d3e5d86be69"),
    ("src/backend/inputs/settings-compare.ts", 7, 14, "19f83c25498098638820acc77eca510c1dc5a07a59684944e36e13facf26cc39"),
    ("src/backend/inputs/budget.ts", 6, 13, "06d9b00c744a7bbfbb005113a2627f7895f6141dc7cbba2852b644fbb6837295"),
    ("src/backend/inputs/session-approval.ts", 6, 13, "a9d2dde84bfd06638e1d31ceee2ed19f2a9a6d3abbdaab22ffd3748bd2f2fe13"),
    ("src/backend/requests/common.ts", 71, 71, "183ae81f8d47c853975466302679e53398a8a480e5c5627408e88e64cdec1cc3"),
    ("src/backend/inputs/common.ts", 89, 91, "ad73dcb4400823c5b5ab69dd5c680237e3ba53e5e80fdb3519c25401c056afac"),
    ("src/backend/inputs/common.ts", 94, 94, "747c1421c69404edb154fe82145e8701b4dd90a66d1f16093124b66ab940cb71"),
    ("src/backend/inputs/common.ts", 96, 96, "43a05723d554e7875b87543a7659e195837cbbe8a85eac2c8ad37dee25a0b5eb"),
    ("src/backend/inputs/common.ts", 99, 99, "ee02de79e58851a2900d415313e2bf7852d56bfd6ca8072c5b546de14ee6432a"),
    ("src/shared/cli-door.ts", 108, 108, "b42f1b62b8a0be1ea56480e64ffdd0cf9a937f1f9590dd03743cfd49f8a6be69"),
    ("src/shared/schedule-lists.ts", 35, 35, "0f0a28af1763eed866d364616a285a34212f700fd4e0f7938d9a3ad6ad213d37"),
    ("src/shared/request-budget.ts", 2, 2, "726d34e42d4d74d5c4fa00bcb673e7e0d50ff0fed5417245bfb0e88f0aedf8ac"),
    ("src/shared/request-budget.ts", 5, 5, "e121cb2cb2763a249ef415c47cb36f471a14a444140a053b9368cee0b6647ebb"),
    ("src/shared/core-types.ts", 2, 2, "c343994187599b2a808b3d23f3a2983d12951985e4c3f3a3acef236bc6a0b4df"),
)
ID = "abcdef00-1234-abcd-5678-0123456789ab"
MUTANTS = {
    "shift identifier hyphen": ("if i == 8 || i == 13", "if i == 9 || i == 13"),
    "reject largest safe offset": ("value > safe_max()", "value >= safe_max()"),
    "reject maximum CLI limit": ("if value > cli_max()", "if value >= cli_max()"),
    "reject maximum settings count": ("if n > changes_max()", "if n >= changes_max()"),
    "skip confirmed check": ("if !confirmed { return Err(SettingsFail::Confirmed); }",
                             "if confirmed { return Err(SettingsFail::Confirmed); }"),
    "reject unlimited budget": ("SizeField::Size(_s) => { return Ok(()); }",
                                """SizeField::Size(s) => {
            match s {
                BudgetSize::Unlimited => { return Err(BudgetFail::Size); }
                BudgetSize::One => { return Ok(()); }
                BudgetSize::Two => { return Ok(()); }
                BudgetSize::Four => { return Ok(()); }
                BudgetSize::Eight => { return Ok(()); }
            }
        }"""),
    "reject null approval": ("ApprovalField::Null => { return Ok(()); }",
                             "ApprovalField::Null => { return Err(ApprovalFail::Approval); }"),
    "parent_kind_swap": ("return Err(ParentFail::TurnId);", "return Err(ParentFail::ParentSessionId);"),
    "clip_needs_bool": ("None => { return Err(ClipFail::Included); }", "None => {}"),
    "key_len_off_by_one": ("    return 100;\n", "    return 101;\n"),
    "cli_not_integer_as_number": ("return Err(CliFail::NotInteger);", "return Err(CliFail::NotNumber);"),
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
        target.write_text(run(["git", "-C", LAIR, "show", f"{LAIR_COMMIT}:{source}"]), encoding="utf-8")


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


def fixed_cases():
    """Inputs the random generator rarely makes. A fourth item names what JSON cannot say (see judge.mjs)."""
    id_fields = (
        (0, "session-set-parent", dict(sessionId=ID, parentSessionId=ID)),
        (0, "local-handoff-draft", dict(sessionId=ID, turnId=ID)),
        (1, "command-allow-remove", dict(sessionId=ID, allowId=ID)),
        (2, "attachment-clip-remove", dict(sessionId=ID, clipId=ID)),
        (2, "attachment-scene-set", dict(sessionId=ID, attachmentId=ID, included=True)),
        (5, "budget-decide", dict(sessionId=ID, budgetId=ID, choice="end")),
        (6, "set-session-approval", dict(sessionId=ID, approval="ask")),
    )
    for group, op, record in id_fields:
        for field in record:
            if not field.endswith("Id"):
                continue
            for code in range(32):
                yield group, op, dict(record, **{field: chr(code) + ID[1:]})
                yield group, op, dict(record, **{field: ID[:-1] + chr(code)})
            for text in (ID[:35], ID, ID + "a", ID.upper()):
                yield group, op, dict(record, **{field: text})

    def write(changes, confirmed=True):
        return 4, "settings-write", dict(changes=changes, confirmed=confirmed)

    for units in (100, 101):
        for text in ("a" * units, "é" * units, "前" * units, "😀" * (units // 2) + "a" * (units % 2)):
            yield write([dict(key=text, value=1)])
    yield write([dict(key="", value=1)])
    for code in range(32):
        yield write([dict(key=chr(code), value=1)])
    for count in (0, 1, 64, 65):
        yield write([dict(key="k", value=1)] * count)
    for element in (None, [], dict(key="k"), dict(value=1)):
        yield write([element])
    yield (*write([dict(key="k")]), ["undefined-value"])
    for offset in (0, -1, 2**53 - 1, 2**53, 1.5, "1"):
        yield 1, "command-allows-list", dict(sessionId=ID, offset=offset)
    yield 1, "command-allows-list", dict(sessionId=ID)
    yield 1, "command-allows-list", dict(sessionId=ID), ["nan", "offset"]
    for limit in (0, 1, 200, 201, 1.5, "5"):
        yield 3, "cli-overview", dict(limit=limit)
    yield 3, "cli-overview", {}
    yield 3, "cli-overview", {}, ["nan", "limit"]
    budget = dict(sessionId=ID, budgetId=ID, choice="extend")
    yield 5, "budget-decide", budget
    for size in (1, 2, 4, 8, "unlimited", 3, "1"):
        yield 5, "budget-decide", dict(budget, size=size)
    for choice in ("extend", "end", "END", 1):
        yield 5, "budget-decide", dict(budget, choice=choice)
    yield 6, "set-session-approval", dict(sessionId=ID)
    for approval in (None, "ask", "workspace", "full", "Full"):
        yield 6, "set-session-approval", dict(sessionId=ID, approval=approval)
    scene = dict(sessionId=ID, attachmentId=ID)
    yield 2, "attachment-scene-set", scene
    for included in (True, False, "true", 1):
        yield 2, "attachment-scene-set", dict(scene, included=included)
    per_file = (
        (0, (("session-set-parent", dict(sessionId=ID, parentSessionId=ID)), ("session-detach-parent", dict(sessionId=ID)),
             ("session-children", dict(sessionId=ID)), ("report-to-parent", dict(sessionId=ID)),
             ("local-handoff-draft", dict(sessionId=ID, turnId=ID)))),
        (1, (("command-allows-list", dict(sessionId=ID, offset=-1)), ("command-allow-remove", dict(sessionId=ID, allowId=ID)))),
        (2, (("attachment-clip-remove", dict(sessionId=ID, clipId=ID)),
             ("attachment-scene-set", dict(sessionId=ID, attachmentId=ID, included=True)))),
        (4, (("settings-read", {}), ("settings-write", dict(changes=[], confirmed=True)))),
    )
    for group, requests in per_file:
        for sender, record in requests:
            for reader, _ in requests:
                if reader != sender:
                    yield group, reader, record


def lair_copy(work, args):
    """The pinned sources: `--lair-copy DIR`, else `git show` from LAIR_REPO; every judged range is checked."""
    lair = args.lair_copy
    if lair is None:
        lair = work / "lair"
        copy_sources(lair)
    for source, first, last, digest in RANGES:
        lines = (Path(lair) / source).read_text(encoding="utf-8").split("\n")
        got = hashlib.sha256("\n".join(lines[first - 1:last]).encode()).hexdigest()
        if got != digest:
            raise RuntimeError(f"{source}:{first}-{last} does not match {LAIR_COMMIT}")
    total = sum(last - first + 1 for _, first, last, _ in RANGES)
    print(f"source: {total} lines in {len(RANGES)} ranges match {LAIR_COMMIT} (number, sha256)", flush=True)
    return lair


def shape(path):
    """Types (name, members, payload sizes) and fns (name, params, loop / if / match / string-compare counts) in file
    order. Contract lines are dropped."""
    source = re.sub(r"//.*|#\[derive[^\n]*", "", path.read_text())
    source = re.sub(r"^ +(?:requires|ensures|invariant|decreases) .*\n", "", source, flags=re.M)
    types = []
    for kind, name, body in re.findall(r"^(?:pub )?(struct|enum) (\w+) \{(.*?)\}", source, re.M | re.S):
        members = []
        for member in re.split(r",(?![^(]*\))", body):
            member = re.sub(r"^pub ", "", member.strip())
            if member:
                payload = member.partition("(")[2]
                members.append((re.match(r"\w+", member).group(), len(payload.split(",")) if payload else 0))
        types.append((kind, name, tuple(members)))
    fns = []
    for found in re.finditer(r"^(?:pub )?fn (\w+)\((.*?)\) -> .*?^}", source, re.M | re.S):
        body = found.group(0)
        params = tuple(p.split(":")[0].strip() for p in found.group(2).split(",") if p.strip())
        counts = tuple(len(re.findall(pattern, body)) for pattern in
                       (r"\bwhile ", r"\bif ", r"\bmatch ", r'string_eq\(|== "', r"=> "))
        fns.append((found.group(1), params, counts))
    return types, fns


def structure():
    hand, root = shape(HERE / "hand/smallin.rs"), shape(HERE / "root.pruv")
    differences = 0
    for label, h, r in (("type", hand[0], root[0]), ("fn", hand[1], root[1])):
        by_name = {item[1] if label == "type" else item[0]: item for item in r}
        names = [item[1] if label == "type" else item[0] for item in h]
        for item, name in zip(h, names):
            if by_name.get(name) != item:
                differences += 1
                print(f"structure {label} {name}: hand {item} root {by_name.get(name)}")
        if names != list(by_name):
            differences += 1
            print(f"structure {label} order: hand {names} root {list(by_name)}")
    print(f"structure: {len(hand[0])} types, {len(hand[1])} fns, {differences} differences", flush=True)
    return differences == 0


def perf(exe, label, rounds):
    rows = {}
    for line in run([exe, "perf", rounds]).splitlines():
        cell, *values = line.split("\t")
        rows.setdefault(cell, []).append([float(v) for v in values])
    print(f"{label} perf, smoke ({rounds} alternating rounds; median Pruv/hand (min-max); allocs and peak heap of "
          "one timed loop, max RSS of a process running that lane alone)")
    for cell, values in rows.items():
        ratios = sorted(p / h for h, p, *_ in values)
        memory = {}
        for lane in ("hand", "pruv"):
            process = subprocess.Popen([str(exe), "mem", cell, lane], stdout=subprocess.PIPE, text=True)
            out = process.stdout.read()
            _, status, usage = os.wait4(process.pid, 0)
            process.returncode = os.waitstatus_to_exitcode(status)
            if process.returncode:
                raise RuntimeError(f"mem {cell} {lane} failed")
            allocs, peak = map(int, out.split())
            memory[lane] = (allocs, peak, usage.ru_maxrss // 1024 if sys.platform == "darwin" else usage.ru_maxrss)
        h, p = memory["hand"], memory["pruv"]
        print(f"  {cell:<20} {statistics.median(ratios):.3f} ({ratios[0]:.3f}-{ratios[-1]:.3f})  allocs {p[0]}/{h[0]}"
              f"  peak {p[1]}/{h[1]}  rss KB {p[2]}/{h[2]}", flush=True)


def prepare(work, args):
    lair = lair_copy(work, args)
    os.environ["SMALLIN_RANGES"] = json.dumps([r[:3] for r in RANGES])
    fixed = list(fixed_cases())
    fixtures = list(cases(args.seed, args.random)) + fixed
    print(f"cases: {len(fixtures)} ({len(fixed)} fixed)", flush=True)
    fixture = work / "cases.json"
    fixture.write_text(json.dumps(fixtures), encoding="ascii")
    wire = work / "cases.txt"
    judge = [os.getenv("NODE", "node"), HERE / "judge.mjs", lair.resolve(), fixture]
    run([*judge, "--wire", wire])
    return judge, wire, len(fixtures)


def harness():
    return (HERE / "harness.rs").read_text().replace(
        '"hand/smallin.rs"', json.dumps(str(HERE / "hand/smallin.rs"), ensure_ascii=False)
    )


def compare(exe, fixture, directory, label, hand_only=False, show_examples=True):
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
        if show_examples:
            for example in report["examples"]:
                print(json.dumps(example, ensure_ascii=True)[:650])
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
        hand, pruv = compare(exe, fixture, directory, f"mutant {name}", show_examples=False)
        killed += int(hand == 0 and pruv > 0)
    print(f"mutants: {killed}/{len(MUTANTS)} killed")
    return killed == len(MUTANTS)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--prepare-lair", type=Path, help="write a pinned Lair source tree and exit")
    parser.add_argument("--lair-copy", type=Path, help=f"tree containing the pinned sources at {LAIR_COMMIT}")
    parser.add_argument("--only", choices=("cases", "mutants", "perf", "structure"))
    parser.add_argument("--hand-only", action="store_true", help="use rustc and Node only")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=250)
    parser.add_argument("--rounds", type=int, default=7)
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
    structured = True
    if args.only in (None, "structure"):
        structured = structure()
        if args.only == "structure":
            return int(not structured)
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
        failed = not structured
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
                    perf(exe, label, args.rounds)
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
