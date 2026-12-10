"""Compare the view input readers with pinned Lair and run mutation and timing smoke lanes."""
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
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
COMMIT = "50cca85c"
SOURCES = (
    "src/backend/inputs/views.ts",
    "src/backend/inputs/common.ts",
    "src/backend/requests/common.ts",
)
ID = "abcdef00-1234-abcd-5678-0123456789ab"
SHA = "a1" * 32
CAPTURE = "capture-12345678"
MUTANTS = {
    "shift identifier hyphen": ("i == 8 || i == 13", "i == 9 || i == 13"),
    "allow uppercase SHA": ("if !lower_hex(s[i])", "if !lower_hex(s[i]) && s[i] != 65"),
    "raise path limit": ("return 32768;", "return 32769;"),
    "allow absent text line": ("line_max()) && line_p", "line_max())"),
    "keep false thumb": ("false, thumb_type == 1);", "false, thumb_type != 0);"),
}


def run(command):
    result = subprocess.run(list(map(str, command)), capture_output=True, text=True, timeout=600)
    if result.returncode:
        raise RuntimeError(f"{command}: exit {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result.stdout


def cases(seed, random_count):
    def document(**fields):
        return dict({"action": "document", "target": {"sessionId": ""}, "view": {"kind": "docx"}}, **fields)

    def malformed(good):
        return [good, good[:-1], good + "f", good.upper(), good + "\n", "\0" + good[1:],
                "한" + good[1:], "😀" + good[1:], "!" + good[1:], "", 7, None, [],
                good.replace("-", "a", 1), "-" + good[1:]]

    turn = {"sessionId": ID, "turnId": ID}
    for value in malformed(ID) + [ID[:7] + "-" + ID[8:].replace("-", "a", 1)]:
        yield "id", value
        yield "session-images", {"sessionId": value}
        yield "browser-stop", {"sessionId": value, "turnId": ID}
        yield "browser-stop", {"sessionId": ID, "turnId": value}
        yield "source-view", {"action": "list", "projectId": value}
        yield "source-view", document(byDevice=value)
        for action in ("remove", "reread"):
            yield "source-change", {"action": action, "projectId": ID, "sourceId": value}
            yield "source-change", {"action": action, "projectId": value, "sourceId": ID}

    for value in malformed(SHA) + ["A" + SHA[1:]]:
        yield "sha", value
        yield "source-view", document(expectSource=value)

    for value in malformed(CAPTURE) + ["A" * n for n in (0, 1, 7, 8, 9, 63, 64, 65)]:
        yield "capture", value
        yield "browser-capture", dict(turn, captureId=value)
    for thumb in (True, False, None, 0, 1, "true", [], {}):
        yield "browser-capture", dict(turn, captureId=CAPTURE, thumb=thumb)
    for key in turn:
        yield "browser-capture", dict(turn, captureId=CAPTURE, **{key: ""})

    for count in (32767, 32768, 32769):
        for char in ("x", "한", "é", "😀"):
            width = 2 if char == "😀" else 1
            n, rest = divmod(count - 1, width)
            yield "source-change", {"action": "add", "projectId": ID, "path": "/" + char * n + "x" * rest}
    for path in ("", ".", "relative/file", "/ok", "/a\0b", "/한😀", "/x\n",
                 r"C:\temp\file", r"\\host\share\file", None, 12, []):
        yield "source-change", {"action": "add", "projectId": ID, "path": path}
    yield "source-change", {"action": "add", "projectId": ID}
    yield "source-change", {"action": "add", "projectId": False, "path": "/ok"}

    for target in ([], [ID, ID], {}, None, False, ID, {"sessionId": ""}, {"workspacePath": ""},
                   {"sessionId": None}, {"workspacePath": 0}, {"projectId": ID},
                   {"projectId": ID, "sourceId": ID}, {"projectId": ID, "sourceId": 1, "sessionId": ""}):
        yield "target", target
        yield "source-view", document(target=target)
    for view in ([], [1], None, 0, {}, {"kind": []}, {"kind": "docx", "row": -1},
                 {"kind": "sheet"}, {"kind": "text"}, {"kind": "text", "line": 1}):
        yield "view", view
        yield "source-view", document(view=view)

    for name, limit in (("row", 10_000_000), ("col", 100_000), ("rows", 1000), ("cols", 200),
                        ("line", 2_000_000_000), ("before", 5000), ("after", 5000)):
        base = {"kind": "sheet"} if name in ("row", "col", "rows", "cols") else {"kind": "text"}
        if name in ("before", "after"):
            base["line"] = 1
        yield "size", limit
        yield "view", base
        yield "source-view", document(view=base)
        for n in (limit - 1, limit, limit + 1, -1, 0, 1, 2, 1.5, "1", True, None, 2**53):
            yield "size", limit, n
            view = dict(base, **{name: n})
            yield "view", view
            yield "source-view", document(view=view)
    for units in (0, 1, 199, 200, 201):
        for char in ("x", "한", "😀"):
            width = 2 if char == "😀" else 1
            n, rest = divmod(units, width)
            view = {"kind": "sheet", "sheet": char * n + "x" * rest}
            yield "view", view
            yield "source-view", document(view=view)
    for sheet in (None, [], 0, False, "\0", "\n"):
        yield "view", {"kind": "sheet", "sheet": sheet}

    for value in (0, 1, 2, -1, 1.5, None, "1", True, 2**53 - 1, 2**53):
        for key in ("s", "c"):
            evidence = dict(turn, action="evidence", s=1, c=1, excerpt=True)
            evidence[key] = value
            yield "source-view", evidence.copy()
            del evidence[key]
            yield "source-view", evidence.copy()
    for flag in (True, False, 1, "true", None, {}):
        yield "source-view", document(expectSource=SHA, byDevice=ID, remoteOutsideOk=flag)
        yield "source-view", dict(turn, action="evidence", s=1, c=1, excerpt=flag)
    for op in ("source-change", "source-view", "session-images", "browser-stop", "browser-capture"):
        yield op, {}
        yield op, []

    rng = random.Random(seed)
    for _ in range(random_count):
        sample = rng.choice((ID, SHA, CAPTURE))
        i = rng.randrange(len(sample))
        sample = sample[:i] + rng.choice(("", "-", "A", "0", "\0", "\n", "😀")) + sample[i + 1:]
        yield "id", sample
        yield "sha", sample
        yield "browser-capture", dict(turn, captureId=sample, thumb=rng.choice((True, False, None)))
        yield "source-change", {"action": rng.choice(("add", "remove", "reread", "")),
                                "projectId": rng.choice((ID, sample)), "sourceId": sample, "path": "/" + sample}
        yield "source-view", document(
            view={"kind": rng.choice(("docx", "sheet", "text")), "line": rng.randrange(-5, 10),
                  "sheet": sample, "row": rng.choice((1, 10_000_001, None))},
            expectSource=rng.choice((SHA, sample)), byDevice=rng.choice((ID, sample)),
        )
        yield "browser-stop", dict(turn, turnId=rng.choice((ID, sample)))
        yield "session-images", {"sessionId": rng.choice((ID, sample))}


def prepare(work, args):
    lair = args.lair_copy
    if lair is None:
        lair = work / "lair"
        for source in SOURCES:
            target = lair / source
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(run(["git", "-C", LAIR, "show", f"{COMMIT}:{source}"]), encoding="utf-8")
    fixtures = list(cases(args.seed, args.random))
    fixture = work / "cases.json"
    fixture.write_text(json.dumps(fixtures), encoding="ascii")
    wire = work / "cases.txt"
    judge = [os.getenv("NODE", "node"), HERE / "judge.mjs", lair, fixture]
    run([*judge, "--wire", wire])
    return judge, wire, len(fixtures)


def harness():
    return (HERE / "harness.rs").read_text().replace(
        '"hand/viewinput.rs"', json.dumps(str(HERE / "hand/viewinput.rs"), ensure_ascii=False)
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
                               harness(), "viewinput", ["--manifest", str(manifest)])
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
    parser.add_argument("--lair-copy", type=Path, help=f"tree containing the three pinned sources at {COMMIT}")
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("--hand-only", action="store_true", help="use rustc and Node only")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=250)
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
                                   directory, harness(), "viewinput", flags)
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
