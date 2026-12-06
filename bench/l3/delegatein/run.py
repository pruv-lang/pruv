"""Compare the delegation input readers with pinned Lair and run mutation and timing smoke lanes."""
import argparse
import ast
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
    "src/backend/inputs/delegation.ts",
    "src/backend/inputs/common.ts",
    "src/backend/requests/common.ts",
    "src/shared/role-policy.ts",
)
ID = "abcdef00-1234-abcd-5678-0123456789ab"
ROLES = "research design implement verify review chores debate docs translate".split()
ACTIONS = "apply undo discard cancel-schedule schedule-apply".split()
REF = {"sessionId": ID, "delegationId": ID}
APPLY = {**REF, "action": "apply", "attemptId": ID, "version": "v"}
DIRECT = {"sessionId": ID, "clientRequestId": ID, "task": ""}
GOOD = {
    "stop-delegation": REF,
    "delegation-approval": {**REF, "approvalId": ID, "decision": "accept"},
    "delegation-retry": REF,
    "delegation-release": REF,
    "delegate-direct": DIRECT,
    "delegation-view": {k: v for k, v in APPLY.items() if k != "version"},
    "delegation-change": APPLY,
    "delegation-steer-text": {"sessionId": ID, "turnId": ID, "steerId": ID},
}
OPTIONALS = {"role": "verify", "mode": "", "folder": "", "continue": "", "timeoutMinutes": -1.25}
MISSING = object()
MUTANTS = {
    "count supplementary characters as one unit": ("if c >= 240 { return 2; }",
                                                   "if c >= 240 { return 1; }"),
    "raise task cap": ("utf16_fits(s, 20000)", "utf16_fits(s, 20001)"),
    "drop translate role": ('if string_eq(s, "translate") { return 9; }', 'if string_eq(s, "translate") { return 0; }'),
    "keep false skipConflicts": ("if skip == 1 { return 2; }", "if skip == 2 { return 2; }"),
    "map undo to discard": ('if string_eq(s, "undo") { return 2; }', 'if string_eq(s, "undo") { return 3; }'),
    "retain absent field": ("if state == 0 { return 0; }", "if state == 0 { return 1; }"),
}


def run(command):
    result = subprocess.run(list(map(str, command)), capture_output=True, text=True, timeout=600)
    if result.returncode:
        raise RuntimeError(f"{command}: exit {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result.stdout


def cases(seed, random_count):
    def request(kind, data):
        return "reader", {"kind": kind, **data}

    def change(kind, field, value):
        data = dict(GOOD[kind])
        if value is MISSING:
            data.pop(field, None)
        else:
            data[field] = value
        return request(kind, data)

    def sized(char, units):
        count, rest = divmod(units, 2 if ord(char) > 0xffff else 1)
        return char * count + "x" * rest

    for kind, good in GOOD.items():
        yield request(kind, good)
        yield request(kind, {})
        for field, original in good.items():
            for invalid in (MISSING, None, 1, {}, [], ""):
                yield change(kind, field, invalid)
            if original == ID:
                for bad in (ID[:-1], ID + "a", ID.replace("-", "a", 1), "g" + ID[1:], ID + "\n", ID.upper()):
                    yield change(kind, field, bad)
    for kind in ("unknown", "constructor", "", None, 9):
        yield request(kind, APPLY)
    yield "reader", dict(APPLY)

    for x in ("accept", "decline", "Accept", "decline\n", "", "ignored"):
        yield "decision", x
        yield change("delegation-approval", "decision", x)
    for x in (*ROLES, "Research", "translate\n", "", "other", None, 1, MISSING):
        if isinstance(x, str):
            yield "role", x
        yield change("delegate-direct", "role", x)
    for x in (*ACTIONS, "Apply", "apply\n", "", "other", None, 1, MISSING):
        if isinstance(x, str):
            yield "action", x
        for kind in ("delegation-view", "delegation-change"):
            yield change(kind, "action", x)
        for skip in (MISSING, True, False, 1, "true", None):
            data = {**APPLY, "attemptId": None, "version": ""}
            if x is MISSING:
                data.pop("action")
            else:
                data["action"] = x
            if skip is not MISSING:
                data["skipConflicts"] = skip
            yield request("delegation-change", data)

    for x in (MISSING, True, False, 1, "true", None, {}, []):
        if x is not MISSING:
            yield "skip", x
        if isinstance(x, bool):
            yield "apply-code", x
        for kind in ("delegation-view", "delegation-change"):
            yield change(kind, "skipConflicts", x)

    for action in ACTIONS:
        for bad_reference in ("sessionId", "delegationId"):
            yield request("delegation-change", {**APPLY, "action": action, bad_reference: None})
        for skip in (True, False, 1, "true", None):
            yield request("delegation-change", {**APPLY, "action": action, "skipConflicts": skip})

    for field, valid in OPTIONALS.items():
        for value in (MISSING, None, True, [], {}, 1, "other", valid):
            yield change("delegate-direct", field, value)
    for mask in range(32):
        fields = {key: value for bit, (key, value) in enumerate(OPTIONALS.items()) if mask & (1 << bit)}
        for target in range(4):
            yield request("delegate-direct", {**DIRECT, **fields, "target": target})
    for target in (1, 2, 3):
        for field in (*DIRECT, *OPTIONALS):
            yield request("delegate-direct", {**DIRECT, field: None, "target": target})

    for value in ("", "x", None, 1, [], {}):
        yield "optional", value
        if isinstance(value, str):
            yield "keep", value
    for c in range(256):
        yield "digit", c
        yield "lower-hex", c
        for i in (0, 8, 13, 18, 23, 35):
            yield "id-byte", [i, c]
    for i in range(36):
        yield "id-byte", [i, ord("A")]
        yield "id-byte", [i, ord("-")]
    for value in (ID, ID.upper(), ID + "\n", ID[:-1], "", ID.replace("-", "a", 1)):
        yield "id", value

    for char in ("x", "é", "한", "😀", "\ud800", "\0"):
        for n in (35, 36, 37):
            yield "id", sized(char, n)
        for n in range(4):
            for maximum in (-1, 0, 1, 2, 3, 4):
                yield "utf16", [sized(char, n), maximum]
        for op, kind, cap in (("task", "delegate-direct", 20000), ("folder", "delegate-direct", 4096),
                              ("version", "delegation-change", 200)):
            for n in sorted({0, 1, 2, cap - 1, cap, cap + 1}):
                value = sized(char, n)
                yield op, value
                yield change(kind, op, value)

    rng = random.Random(seed)
    for _ in range(random_count):
        kind = rng.choice(list(GOOD))
        data = dict(GOOD[kind])
        fields = list(data)
        if kind == "delegate-direct":
            fields += list(OPTIONALS) + ["target"]
        if kind in ("delegation-change", "delegation-view"):
            fields.append("skipConflicts")
        for field in rng.sample(fields, rng.randrange(len(fields) + 1)):
            if field == "target":
                data[field] = rng.randrange(4)
            elif rng.randrange(4) == 0:
                data.pop(field, None)
            else:
                data[field] = rng.choice([ID, ID.upper(), "", "😀" * rng.randrange(102), *ACTIONS, *ROLES,
                                          "decline", True, False, None, 1, -0.25, {}, []])
        yield request(kind, data)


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
    fixtures = list(cases(args.seed, args.random))
    fixture = work / "cases.json"
    fixture.write_text(json.dumps(fixtures), encoding="ascii")
    wire = work / "cases.txt"
    judge = [os.getenv("NODE", "node"), HERE / "judge.mjs", lair, fixture]
    run([*judge, "--wire", wire])
    return judge, wire, len(fixtures)


def harness():
    return (HERE / "harness.rs").read_text().replace(
        '"hand/delegatein.rs"', json.dumps(str(HERE / "hand/delegatein.rs"), ensure_ascii=False)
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
            print(json.dumps(example)[:650])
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
                               harness(), "delegatein", ["--manifest", str(manifest)])
        except RuntimeError as error:
            prefix = "compile/verify failed: "
            report = str(error).removeprefix(prefix)
            diagnostics = ast.literal_eval(report) if report.startswith("[{") else []
            if diagnostics and all(
                item.get("stage") == "verify" and item.get("counterexample") is not None
                for item in diagnostics
            ):
                print(f"mutant {name}: killed by verifier")
                killed += 1
                continue
            raise
        hand, pruv = compare(exe, fixture, directory, f"mutant {name}")
        if hand == 0 and pruv > 0:
            print(f"mutant {name}: killed by cases")
            killed += 1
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
                                   directory, harness(), "delegatein", flags)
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
