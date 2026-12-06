"""Compare engine and system input readers with pinned Lair and run mutation and timing smoke lanes."""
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
LAIR = HERE.parents[2] / ".lair-pin"
COMMIT = "b7af0679"
ID = "abcdef00-1234-abcd-5678-0123456789ab"
ENGINES = "codex claude agy grok opencode kiro qwen gemini copilot cursor".split()
SYNC_KINDS = "probe create join rejoin unlock update passphrase now remove-device leave".split()
MUTANTS = {
    "reject last engine": ('|| string_eq(s, "cursor")', '|| string_eq(s, "other")'),
    "lower list cap": ("if n > 10", "if n > 9"),
    "allow overlong batch": ("utf16_fits(s, 100)", "utf16_fits(s, 101)"),
    "drop underscore from thread": ("return alnum(c) || c == 95", "return alnum(c) || c == 47"),
    "keep absent detail": ("if detail_type == 0 { return 1; }", "if detail_type == 0 { return 2; }"),
}


def run(command):
    result = subprocess.run(list(map(str, command)), capture_output=True, text=True, timeout=600)
    if result.returncode:
        raise RuntimeError(f"{command}: exit {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result.stdout


def cases(seed, random_count):
    opening = dict(source="codex", folder="/work", thread="a._-9", mode="fork")
    takeover = dict(sessionId=ID, requestId=ID, projectPath="/work")
    unload = dict(provider="ollama", model="qwen:7b")
    engine_path = dict(engine="codex", path="")
    for op in ("engine-auto-update-state", "engine-import-sources", "system-resources-cleanup"):
        yield op, {"ignored": False}
        yield op, []
    for engine in (*ENGINES, "", "Codex", "cursor\n", "codex\0", None, 0, [], {}):
        yield "engine-pick", engine
        for op in ("check-engine", "engine-install", "engine-update"):
            yield op, {"engine": engine}
    yield "check-engine", {}
    yield "check-engine", []
    for path in (None, "", "relative", "C:\\temp", "/a\0b", "/a\n", False, []):
        yield "engine-path", dict(engine_path, path=path)
    yield "engine-path", {"engine": "codex"}
    yield "engine-path", {"engine": "invalid", "path": ""}
    for job in (ID, ID.upper(), ID[:-1], ID + "0", ID.replace("-", "f", 1), ID + "\n", None, 7, []):
        for op in ("engine-install-cancel", "engine-update-cancel"):
            yield op, {"engine": "codex", "jobId": job}
            yield op, {"engine": "unknown", "jobId": job}
        yield "session-take-over", dict(takeover, requestId=job)
        yield "session-take-over", dict(takeover, sessionId=job)

    for value in ([], ENGINES[:9], ENGINES, ENGINES + ["codex"], ["cursor"] * 10,
                  ["codex", "claude", "codex", "agy", "claude"], [None], ["bad"]):
        yield "engine-list", value
        yield "engine-update-all", {"engines": value}
    for value in (None, "codex", {}, False):
        yield "engine-update-all", {"engines": value}
    yield "engine-update-all", {}

    def sized(n, char):
        width = 2 if char == "😀" else 1
        return char * (n // width) + "a" * (n % width)

    for op, base, key, cap, prefix, chars in (
        ("engine-path", engine_path, "path", 4096, "", ("a", "한", "😀")),
        ("engine-import-list", opening, "source", 80, "", ("a", "한", "😀")),
        ("engine-import-open", opening, "source", 80, "", ("a", "한", "😀")),
        ("engine-import-list", opening, "folder", 8192, "/", ("a", "한", "😀")),
        ("engine-import-open", opening, "folder", 8192, "/", ("a", "한", "😀")),
        ("session-take-over", takeover, "projectPath", 8192, "/", ("a", "한", "😀")),
        ("engine-update-all-cancel", {}, "batchId", 100, "", ("a", "한", "😀")),
        ("engine-import-open", opening, "thread", 200, "", ("a",)),
        ("local-model-unload", unload, "model", 128, "", ("a",)),
        ("local-model-unload", unload, "baseUrl", 2048, "", ("a", "한", "😀")),
    ):
        for units in sorted({len(prefix), len(prefix) + 1, 2, cap - 1, cap, cap + 1}):
            for char in chars:
                value = prefix + sized(units - len(prefix), char)
                yield op, dict(base, **{key: value})
                if key == "thread":
                    yield "thread-id", value
                if key == "batchId":
                    yield "batch-id", value
    for value in (None, 7, [], ".", "/work", "/a\0b", "/a\n", r"C:\work", r"C:work", r"\work",
                  r"\\host\share\work", "C:/work", "//host/share/work"):
        for platform in ("posix", "win32"):
            host = {"platform": platform}
            yield "engine-import-list", dict(opening, folder=value), host
            yield "engine-import-open", dict(opening, folder=value), host
            yield "session-take-over", dict(takeover, projectPath=value), host
    for value in ("", "a\n", "a\r", "a\u2028", "한", "ſ", "K", "A_-.0", "a/0", "a\0", "😀", None, [], 1):
        yield "thread-id", value
        yield "engine-import-open", dict(opening, thread=value)
        yield "engine-import-open", dict(opening, mode=value)
        yield "engine-import-open", dict(opening, source=value)
        yield "batch-id", value
        yield "engine-update-all-cancel", {"batchId": value}
    for account in ("account", "", None, 1, []):
        for accepted in (True, False):
            yield "engine-import-open", dict(opening, mode="same", targetAccount=account), {"account": accepted}
    for detail in (True, False, None, 1, "true", [], {}):
        yield "system-resources", {"detail": detail}
    yield "system-resources", {}
    yield "system-resources", []
    for model in ("Qwen_3:7b/a[1m]", "a]", "a[", "-a", "_a", "a+", "a\n", "aſ", "K", "模型", None, 4):
        yield "local-model-unload", dict(unload, model=model)
    for value in ("", "http://localhost", "\0", None, 1, False, []):
        yield "local-model-unload", dict(unload, baseUrl=value)
        yield "local-model-unload", dict(unload, provider=value)
    for char in map(chr, range(128)):
        yield "thread-id", "a" + char
        yield "local-model-unload", dict(unload, model=char + "a")
        yield "local-model-unload", dict(unload, model="a" + char)
    for units in (99, 100, 101):
        yield "batch-id", "\ud800" + "a" * (units - 1)
    for suffix in SYNC_KINDS:
        op = "sync-" + suffix
        yield op, {"kind": op}, {"sync": 1, "response": {"kind": op, "kept": "host payload"}}
        yield op, {"kind": op, "ignored": True}, {"sync": 0}
        yield op, {"kind": op}, {"sync": -1}

    rng = random.Random(seed)
    for _ in range(random_count):
        token = "".join(rng.choices("abZ90._-:/[]!한😀\0\n", k=rng.randrange(1, 16)))
        engine = rng.choice([*ENGINES, token, None])
        length = rng.randrange(13)
        engines = rng.choices(ENGINES, k=length)
        if engines and rng.randrange(3) == 0:
            engines[rng.randrange(length)] = engine
        yield "engine-path", {"engine": engine, "path": rng.choice((token, None, False))}
        yield "engine-update-all", {"engines": engines}
        yield "engine-import-open", dict(opening, thread=rng.choice((token, token[:1], "valid-1")))
        yield "local-model-unload", dict(unload, model=rng.choice((token, "m" + token[:1])))
        yield "engine-update-all-cancel", {"batchId": token * rng.randrange(20)}


def prepare(work, args):
    lair = args.lair_copy
    fixtures = list(cases(args.seed, args.random))
    fixture = work / "cases.json"
    fixture.write_text(json.dumps(fixtures), encoding="ascii")
    wire = work / "cases.txt"
    judge = [os.getenv("NODE", "node"), HERE / "judge.mjs", lair, fixture]
    run([*judge, "--wire", wire])
    return judge, wire, len(fixtures)


def harness():
    return (HERE / "harness.rs").read_text().replace(
        '"hand/enginesin.rs"', json.dumps(str(HERE / "hand/enginesin.rs"), ensure_ascii=False)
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
                               harness(), "enginesin", ["--manifest", str(manifest)])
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
    parser.add_argument("--lair-copy", type=Path, default=LAIR, help=f"tree containing the pinned sources at {COMMIT}")
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("--hand-only", action="store_true", help="use rustc and Node only")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=300)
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
                                   directory, harness(), "enginesin", flags)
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
