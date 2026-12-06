"""Compare skill and session-list inputs with pinned Lair."""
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
MUTANTS = {
    "raise skill ID cap": ("n == 0 || n > 64", "n == 0 || n > 65"),
    "allow underscore in custom ID": ("|| c == 45;\n}", "|| c == 45 || c == 95;\n}"),
    "allow three engines": ("!is_array || slots < 1 || slots > 2", "!is_array || slots < 1 || slots > 3"),
    "raise fingerprint cap": ("utf16_fits(fingerprint, 800)", "utf16_fits(fingerprint, 801)"),
    "raise turn limit": ("value >= 1 && value <= 100000;", "value >= 1 && value <= 100001;"),
    "raise through cap": ("utf16_fits(through, 40)", "utf16_fits(through, 41)"),
}


def run(command):
    result = subprocess.run(list(map(str, command)), capture_output=True, text=True, timeout=600)
    if result.returncode:
        raise RuntimeError(f"{command}: exit {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result.stdout


ID = "abcdef00-1234-abcd-5678-0123456789ab"
CUSTOM = "A1-" * 12
SESSION = {"sessionId": ID}
ITEM = dict(SESSION, itemId=ID)
TRANSLATE = {"listId": "list_1", "language": "ko"}
REGISTER = {"projectId": ID, "sourceFolder": "relative", "engines": ["claude", "codex"]}
TARGET = {"engine": "codex", "model": ""}
BASE = {
    "skills-list": {"projectId": ID, "language": "ko", "refresh": False},
    "skill-translate-plan": TRANSLATE,
    "skill-translate-run": dict(TRANSLATE, stop=True, target=TARGET, fingerprint="fp"),
    "lair-custom-skills-list": {"includeGlobal": True, "projectId": ID},
    "lair-custom-skill-register": REGISTER,
    "lair-custom-skill-set-enabled": {"id": CUSTOM, "projectId": ID, "enabled": False},
    "lair-custom-skill-delete": {"id": CUSTOM, "projectId": ID},
    "skills-off-list": {},
    "skills-off-restore": {"engine": "grok", "key": "key"},
    "skill-read": {"listId": "list-1", "id": "item_1"},
    "skill-set-off": {"listId": "list-1", "id": "item_1", "engine": "claude", "off": False, "language": "en"},
    "snapshot": dict(SESSION, turnLimit=1, recordScope="view"),
    "queue-edit": dict(ITEM, text=""),
    "queue-cancel": dict(ITEM, kind="queue-cancel"),
    "queue-send": dict(ITEM, kind="queue-send"),
    "queue-resume": dict(SESSION, kind="queue-resume"),
    "queue-clear": dict(SESSION, kind="queue-clear"),
    "mark-seen": dict(SESSION, through="2026-12-06"),
    "mark-all-seen": {},
    "delete-session": SESSION,
    "undo-delete-session": SESSION,
    "end-temporary": dict(SESSION, stop=True),
}


def lengths(cap):
    for n in (cap - 1, cap, cap + 1):
        yield "x" * n
        yield "한" * n
        yield "😀" * (n // 2) + "x" * (n % 2)


def cases(seed, random_count):
    bad_fields = (None, [], {}, False, True, 0, 1, 1.5, "", "😀", "\0", "\n", "\ud800")
    for op, base in BASE.items():
        yield op, base
        for malformed in ({}, [], None, "text", 1, False):
            yield op, malformed
        for key in base:
            yield op, {k: v for k, v in base.items() if k != key}
            for value in bad_fields:
                yield op, dict(base, **{key: value})

    for n in (0, 1, 2, 63, 64, 65):
        value = ("Aa1_-" * 13)[:n]
        yield "skill-id-ok", value
        yield "skill-read", {"listId": value, "id": value}
    for value in (*bad_fields, CUSTOM[:-1], CUSTOM, CUSTOM + "1", "-" * 36, "G" * 36,
                  "_" * 36, "f" * 36, "1" * 36, CUSTOM + "\n"):
        yield "custom-skill-id-ok", value
        yield "lair-custom-skill-delete", {"id": value}

    for value in (ID.upper(), ID[:-1], ID + "1", "a" * 36, CUSTOM, ID + "\n", "-" * 36):
        yield "queue-edit", dict(ITEM, text="", itemId=value)
        yield "queue-edit", dict(ITEM, text="", sessionId=value)

    for value in (*bad_fields, ["claude"], ["codex", "claude"], ["codex", "codex"],
                  ["claude", "codex", "claude"], ["Claude"], ["grok"], ["claude", None]):
        yield "engines-list-ok", value
        yield "lair-custom-skill-register", dict(REGISTER, engines=value)
    for value, holes in (([None], [0]), ([None, "codex"], [0]), ([None, None], [0, 1]),
                         ([None, "grok"], [0]), ([None, None, None], [0, 1, 2])):
        yield "engines-list-ok", value, holes
        yield "lair-custom-skill-register", dict(REGISTER, engines=value), holes
    for scope in ("global", "project", "", None):
        for project in (ID, None, "", 4, "bad"):
            yield "lair-custom-skill-register", dict(REGISTER, scope=scope, projectId=project)
        yield "lair-custom-skill-register", dict(scope=scope, sourceFolder="relative", engines=["claude"])
    for value in (*bad_fields, *lengths(4096)):
        yield "lair-custom-skill-register", dict(REGISTER, sourceFolder=value)
        yield "skills-off-restore", {"engine": "grok", "key": value}
    for engine in ("claude", "codex", "agy", "grok", "opencode", "kiro", "qwen", "gemini", "copilot", "cursor",
                   "unknown", None):
        yield "translate-target-keep", dict(TARGET, engine=engine)
        yield "skills-off-restore", {"engine": engine, "key": "key"}

    for key in ("model", "effort", "account"):
        for value in (*bad_fields, *lengths(200)):
            target = dict(TARGET, **{key: value})
            yield "translate-target-keep", target
            yield "skill-translate-run", dict(TRANSLATE, target=target, fingerprint="")
    for value in (*bad_fields, *lengths(800)):
        yield "fingerprint-keep", value
        yield "skill-translate-run", dict(TRANSLATE, target=TARGET, fingerprint=value)
    for stop in (False, True):
        for target in (TARGET, None):
            for fingerprint in ("", None):
                yield "skill-translate-run", dict(TRANSLATE, stop=stop, target=target, fingerprint=fingerprint)

    for value in (*bad_fields, -1, 2, 99_999, 100_000, 100_001, 100_000.5, 2**53, -(2**53)):
        yield "turn-limit-ok", value
        yield "snapshot", dict(SESSION, turnLimit=value)
    for value in (*bad_fields, "view", "whole", {"anchor": ["a", "b"]}, {"anchor": ["", "b"]},
                  {"anchor": ["a"]}, {"anchor": ["a", "b", "c"]}, {"anchor": [1, "b"]},
                  *({"anchor": [a, "b"]} for a in lengths(200))):
        yield "snapshot", dict(SESSION, recordScope=value)
    for value in (*bad_fields, "1970-01-01T00:00:00Z", "2026-12-06", "invalid-date",
                  *("2026-12-06" + " " * (n - 10) for n in (39, 40, 41))):
        yield "through-ok", value
        yield "mark-seen", dict(SESSION, through=value)
    for value in (*bad_fields, *lengths(50_000)):
        yield "queue-edit", dict(ITEM, text=value)
    for value in ("a" * 799 + "\ud800", "a" * 800 + "\ud800"):
        yield "fingerprint-keep", value

    rng = random.Random(seed)
    for _ in range(random_count):
        for op, base in BASE.items():
            request = base.copy()
            for key in base:
                if rng.randrange(4) == 0:
                    request.pop(key)
                elif rng.randrange(3) == 0:
                    request[key] = rng.choice(bad_fields)
            if rng.choice((True, False)):
                request["extra"] = rng.choice(bad_fields)
            yield op, request
        value = "".join(rng.choices("abcdAFz01_-\n😀", k=rng.randrange(68)))
        yield "skill-id-ok", value
        yield "custom-skill-id-ok", value


def prepare(work, args):
    fixtures = list(cases(args.seed, args.random))
    fixture = work / "cases.json"
    fixture.write_text(json.dumps(fixtures), encoding="ascii")
    wire = work / "cases.txt"
    lair = args.lair_copy or HERE.parents[2] / ".lair-pin"
    judge = [os.getenv("NODE", "node"), HERE / "judge.mjs", lair, fixture]
    run([*judge, "--wire", wire])
    return judge, wire, len(fixtures)


def harness():
    return (HERE / "harness.rs").read_text().replace(
        '"hand/skillqueuein.rs"', json.dumps(str(HERE / "hand/skillqueuein.rs"), ensure_ascii=False)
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
                               harness(), "skillqueuein", ["--manifest", str(manifest)])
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
    parser.add_argument("--lair-copy", type=Path, help=f"tree containing the pinned Lair sources at b7af0679")
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("--hand-only", action="store_true", help="use rustc and Node only")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=100)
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
                                   directory, harness(), "skillqueuein", flags)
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
