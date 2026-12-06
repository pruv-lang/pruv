"""Compare the migration input readers with pinned Lair and run mutation and timing smoke lanes."""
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
COMMIT = "b7af0679"
ID = "abcdef00-1234-abcd-5678-0123456789ab"
ACCOUNT = "acc_" + "a" * 16
MUTANTS = {
    "scan id cap": ("return 1 <= n && n <= 64;", "return 1 <= n && n <= 65;"),
    "row id cap": ("return 1 <= n && n <= 32;", "return 1 <= n && n <= 33;"),
    "offset lower bound": ("return integer && value >= 0;", "return integer && value >= 1;"),
    "thread count cap": ("len(sources) <= 100 && all_in", "len(sources) <= 101 && all_in"),
    "memory text cap": ("utf16_fits(text, 262144)", "utf16_fits(text, 262145)"),
    "archive import cap": ("len(paths) <= 1000 && all_in", "len(paths) <= 1001 && all_in"),
    "suggest add cap": ("len(paths) <= 10 && all_in", "len(paths) <= 11 && all_in"),
}

def run(command):
    result = subprocess.run(list(map(str, command)), capture_output=True, text=True, timeout=600)
    if result.returncode:
        raise RuntimeError(f"{command}: exit {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result.stdout


def cases(seed, random_count):
    ids = {"id": "scan", "rowId": "row"}
    thread = {"source": "claude", "thread": "t", "extra": 0}
    row = {"rowId": "row", "threads": [thread], "extra": 0}
    item = {"key": "key", "scope": "global", "extra": 0}
    paste = {"kind": "paste", "app": "chatgpt", "text": "", "extra": 0}
    row_source = dict(ids, kind="row", extra=0)
    valid = {
        "scan-start": {},
        "scan-read": {"id": "scan", "offset": 0},
        "scan-continue": {"id": "scan"},
        "scan-cancel": {"id": "scan"},
        "scan-main": {"id": "scan", "offset": 1},
        "work-threads": ids,
        "work-checkup": ids,
        "work-rule": dict(ids, key="key"),
        "mcp-scan": ids,
        "mcp-import": dict(ids, keys=["key"]),
        "rules-scan": ids,
        "rules-preview": dict(ids, key="key"),
        "rules-apply": dict(ids, keys=["key"]),
        "memory-scan": ids,
        "memory-paste": {"app": "chatgpt", "text": "notes"},
        "memory-apply": {"source": row_source, "items": [item]},
        "archive-sources": {},
        "archive-conversations": {},
        "archive-read": {"conversationId": 1},
        "archive-import": {"paths": ["/a"]},
        "archive-resume": {"sourceId": "source"},
        "archive-delete": {"sourceId": "source"},
        "archive-stop": {},
        "work-run": {"id": "scan", "rows": [row]},
        "first-work": ids,
        "suggest-add": {"folders": ["/a"]},
        "run-read": {"runId": "run", "offset": 0},
        "run-cancel": {"runId": "run"},
        "undo-preview": {"runId": "run", "offset": 0},
        "undo-run": {"runId": "run"},
        "history": {"offset": 0},
        "import-summary-preview": {"sessionId": ID},
        "import-summary-start": {"sessionId": ID, "requestId": ID, "to": "codex", "summarizer": "claude"},
        "import-summary-decide": {"sessionId": ID, "compactionId": ID, "decision": "confirm", "to": "codex"},
        "import-card-folder": {"sessionId": ID},
    }

    def case(kind, **changes):
        return kind if kind.startswith("import-") else "migrate-" + kind, dict(valid[kind], **changes)

    def lengths(cap):
        for n in (0, 1, cap - 1, cap, cap + 1):
            yield "x" * n
            yield "😀" * (n // 2) + "한" * (n % 2)

    invalid = (None, False, 3, [], {}, "")
    for kind, base in valid.items():
        yield case(kind, extra=1)
        op, _ = case(kind)
        yield op, {}
        for field in base:
            yield op, {k: v for k, v in base.items() if k != field}
            for value in invalid:
                yield case(kind, **{field: value})
        for field, cap in (("id", 64), ("runId", 64), ("rowId", 32), ("sourceId", 64)):
            if field in base or kind == "archive-conversations" and field == "sourceId":
                for value in lengths(cap):
                    yield case(kind, **{field: value})
        if "offset" in base or kind in ("work-threads", "work-rule", "memory-scan", "memory-paste",
                                        "archive-sources", "archive-conversations", "archive-read"):
            for value in (-1, 0, 1, 1.5, 2**53, 10**100, -(10**100), None, "0", False):
                yield case(kind, offset=value)

    for kind, field, cap, sample in (
        ("rules-apply", "keys", 60, "key"), ("mcp-import", "keys", 64, "key"),
        ("archive-import", "paths", 1000, "/a"), ("suggest-add", "folders", 10, "/a"),
        ("work-run", "rows", 200, row), ("memory-apply", "items", 60, item),
    ):
        for n in (0, 1, cap - 1, cap, cap + 1):
            yield case(kind, **{field: [sample] * n})
        yield case(kind, **{field: [sample, None]})
    for n in (0, 1, 99, 100, 101):
        yield case("work-run", rows=[dict(row, threads=[thread] * n)])
    for value in (None, {}, False, [None], [thread, {}]):
        yield case("work-run", rows=[dict(row, threads=value)])
    yield case("work-run", rows=[{"rowId": "row"}, row, dict(row, threads=[])])
    for field, cap in (("source", 128), ("thread", 256)):
        for value in lengths(cap):
            candidate = dict(thread, **{field: value})
            yield "schema:thread", candidate
            yield case("work-run", rows=[dict(row, threads=[thread, candidate])])
    for value in invalid:
        yield "schema:thread", value
    for value in lengths(32):
        yield case("work-run", rows=[dict(row, rowId=value)])

    for value in lengths(64):
        yield "schema:archive_source_id", value
        yield case("work-rule", key=value)
    for value in lengths(1200):
        yield "schema:rule_key", value
        yield case("rules-preview", key=value)
        yield case("rules-apply", keys=["key", value])
        yield case("mcp-import", keys=[value])
    for engines in ([], ["claude"], ["codex"], ["codex", "codex"], ["claude", "codex", "codex"],
                    ["gemini"], ["codex", None], None, "claude", {}):
        yield case("rules-apply", commonEngines=engines)

    for app in ("chatgpt", "claude", "gemini", "copilot", "perplexity", "other", "ChatGPT", "$0", None):
        yield case("memory-paste", app=app)
        yield case("memory-apply", source=dict(paste, app=app))
    for value in lengths(256 * 1024):
        yield case("memory-paste", text=value)
        yield case("memory-apply", source=dict(paste, text=value))
    for field, cap in (("key", 1200), ("projectId", 80), ("text", 20_000)):
        for value in lengths(cap):
            yield case("memory-apply", items=[dict(item, **{field: value})])
    for source in (paste, row_source, {}, [], None, dict(row_source, kind="other"), dict(row_source, rowId="")):
        for bits in range(8):
            options = {"projectId": "project", "text": "", "confirmSensitive": False}
            yield case("memory-apply", source=source,
                       items=[dict(item, scope="project", **{k: v for i, (k, v) in enumerate(options.items()) if bits & 1 << i})])
    for fields in ({"scope": "other"}, {"confirmSensitive": None}, {"confirmSensitive": 0},
                   {"confirmSensitive": True}, {"text": None}, {"projectId": None}):
        yield case("memory-apply", items=[dict(item, **fields)])

    for value in lengths(8191):
        for kind, field in (("archive-import", "paths"), ("suggest-add", "folders")):
            yield case(kind, **{field: ["/" + value]})
    for value in ("rel", "/a\0b", "/😀", "/\n", "C:\\a", "\\\\host\\a", None, 1):
        yield case("archive-import", paths=["/ok", value])
        yield case("suggest-add", folders=[value])
    for n in (-1, 0, 1, 2, 1.5, 2**53, 10**100, None, "1"):
        yield case("archive-read", conversationId=n)
        yield case("archive-read", **{"from": n})
        yield case("archive-read", offset=0, **{"from": n})
    yield case("archive-conversations", offset=0, sourceId="source")

    for value in (ID, ID.upper(), ID[:-1], ID + "\n", ID.replace("-", "", 1), "한" + ID[1:], None):
        yield case("import-summary-preview", sessionId=value)
        yield case("import-card-folder", sessionId=value)
        yield case("import-summary-start", requestId=value)
        yield case("import-summary-decide", compactionId=value)
    for engine in ("codex", "claude", "agy", "grok", "opencode", "kiro", "qwen", "gemini",
                   "copilot", "cursor", "unknown", None):
        for account in (ACCOUNT, "default", ACCOUNT.upper(), None, ""):
            yield case("import-summary-start", to=engine, toAccount=account)
            yield case("import-summary-start", summarizer=engine, summarizerAccount=account)
            for decision in ("confirm", "cancel", "discard", "unknown"):
                yield case("import-summary-decide", decision=decision, to=engine, toAccount=account)
    yield case("import-summary-start", toAccount=ACCOUNT, summarizerAccount=ACCOUNT)

    rng = random.Random(seed)
    for _ in range(random_count):
        kind = rng.choice(tuple(valid))
        base = valid[kind]
        opts = ("offset", "sourceId", "commonEngines", "toAccount", "from", "extra")
        key = rng.choice((*base, *opts))
        value = rng.choice((*invalid, "한😀", "x" * rng.randrange(1, 133), rng.randrange(-5, 10), ACCOUNT))
        yield case(kind, **{key: value})


def prepare(work, args):
    lair = args.lair_copy.resolve()
    fixtures = list(cases(args.seed, args.random))
    fixture = work / "cases.json"
    fixture.write_text(json.dumps(fixtures), encoding="ascii")
    wire = work / "cases.txt"
    judge = [os.getenv("NODE", "node"), HERE / "judge.mjs", lair, fixture]
    run([*judge, "--wire", wire])
    return judge, wire, len(fixtures)


def harness():
    return (HERE / "harness.rs").read_text().replace(
        '"hand/migratein.rs"', json.dumps(str(HERE / "hand/migratein.rs"), ensure_ascii=False)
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
                               harness(), "migratein", ["--manifest", str(manifest)])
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
    parser.add_argument("--lair-copy", type=Path, default=HERE.parents[2] / ".lair-pin", help=f"tree containing pinned sources at {COMMIT}")
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("--hand-only", action="store_true", help="use rustc and Node only")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=1400)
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
                                   directory, harness(), "migratein", flags)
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
