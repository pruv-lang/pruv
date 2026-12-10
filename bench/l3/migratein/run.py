"""Compare the migration input readers with pinned Lair; check the structure against the hand; mutate; perf smoke."""
# Judged (14 ranges, 234 lines, number + sha256 in RANGES):
#   src/shared/input-limits.ts: PATH_MAX
#   src/shared/contracts.ts: ENGINE_IDS
#   src/shared/requests/migrate.ts: MIGRATE_RUN_LIMITS, MIGRATE_SUGGEST_ADD_MAX, MEMORY_PASTE_APPS; the readers build
#     MigrateWorkRow, MigrateMemorySource, MigrateMemoryApplyItem and MemoryPasteApp values
#   src/shared/requests/migrate-archive.ts: ARCHIVE_IMPORT_LIMIT
#   src/backend/requests/common.ts: identifier
#   src/backend/inputs/common.ts: fits, idSchema, sessionSchema, engineSchema, accountSchema, absolutePathSchema;
#     InputReaders is the type MIGRATE_INPUTS satisfies
#   src/backend/inputs/mcp.ts: mcpImportKeysSchema
#   src/backend/inputs/migrate.ts: the schemas and MIGRATE_INPUTS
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
LAIR_COMMIT = 'dc75b4738'
LAIR_REPO = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
# (path, first line, last line, sha256 of the lines joined by '\n'), in evaluation order.
RANGES = (
    ('src/shared/input-limits.ts', 3, 3,
     '4a4279c547718ac4cd6fe7375454b117d9052046f69e963d313198c6b4a93085'),
    ('src/shared/contracts.ts', 466, 466,
     '9c51e8a54c67ca399e6e5891cad0669ad2a768c08487cf99ededdde0fda36f42'),
    ('src/shared/requests/migrate.ts', 320, 324,
     '6d5d7cc0e3811c0d881321318d972b317406113b11e8f48a4ee3b8f005e78409'),
    ('src/shared/requests/migrate.ts', 336, 336,
     'f7e6057c7c2ba3d003632716a7e31a64bdd6ca0c30d2761460104a3b026ce93a'),
    ('src/shared/requests/migrate.ts', 697, 697,
     '14d87a6f799046a7d9c78b429aa546a0b6903d6750fda89705efe4951e1f4c8d'),
    ('src/shared/requests/migrate-archive.ts', 14, 14,
     '5fb3ff2601fae3df212a49e09f715e31869c474f4927acb978cf0e09ff7dc60e'),
    ('src/backend/requests/common.ts', 71, 71,
     '183ae81f8d47c853975466302679e53398a8a480e5c5627408e88e64cdec1cc3'),
    ('src/backend/inputs/common.ts', 89, 91,
     'ad73dcb4400823c5b5ab69dd5c680237e3ba53e5e80fdb3519c25401c056afac'),
    ('src/backend/inputs/common.ts', 94, 94,
     '747c1421c69404edb154fe82145e8701b4dd90a66d1f16093124b66ab940cb71'),
    ('src/backend/inputs/common.ts', 96, 96,
     '43a05723d554e7875b87543a7659e195837cbbe8a85eac2c8ad37dee25a0b5eb'),
    ('src/backend/inputs/common.ts', 100, 101,
     'ef6943b72e7dee4b0ed0e39e5e43b82204beb4d413214db1bb7902d6e7f52c24'),
    ('src/backend/inputs/common.ts', 103, 103,
     '4f1f7f9d24a2892c7d2884d42e3db51c20792119b7bc012c9a605a777c3f6f1e'),
    ('src/backend/inputs/mcp.ts', 43, 44,
     '44365cd3973da441877ef5679aeb1dd96b40d48bf0a570125f202837c973f7e5'),
    ('src/backend/inputs/migrate.ts', 17, 229,
     '36dfa636df66d5a81652d55078b25561c62fd5aae9403f49596d1bd63bf4dea3'),
)
SOURCES = tuple(dict.fromkeys(path for path, *_ in RANGES))
ID = "abcdef00-1234-abcd-5678-0123456789ab"
ACCOUNT = "acc_" + "a" * 16
# name -> (fn in root.pruv, ((text found once in that fn, replacement), ...))
MUTANTS = {
    "scan-id-cap-65": ("scan_id_ok", (("text_field(field, 1, 64);", "text_field(field, 1, 65);"),)),
    "row-id-cap-33": ("row_id_ok", (("text_field(field, 1, 32);", "text_field(field, 1, 33);"),)),
    "offset-lower-bound": ("offset_ok", (("return value >= 0;", "return value >= 1;"),)),
    "thread-count-cap-101": ("work_run", (("if m > 100 ||", "if m > 101 ||"),)),
    "memory-text-cap-262145": ("memory_text_ok", (("0, 262144);", "0, 262145);"),)),
    "archive-import-cap-1001": ("archive_import", (("paths, 1000)", "paths, 1001)"),)),
    "suggest-add-cap-11": ("suggest_add", (("folders, 10)", "folders, 11)"),)),
    "rows-cap-201": ("work_run", (("n > 200", "n > 201"),)),
    "rules-keys-61": ("rule_keys_ok", (("if n < 1 || n > 60 {", "if n < 1 || n > 61 {"),)),
    "common-engines-3": ("rules_apply", (("len(engines)) > 2", "len(engines)) > 3"),)),
    "memory-items-61": ("memory_apply", (("if n < 1 || n > 60 {", "if n < 1 || n > 61 {"),)),
    "item-text-20001": ("memory_apply", (("0, 20000)", "0, 20001)"),)),
    "decision-swap": ("decision_of", (("{ return Some(Decision::Confirm); }", "{ return Some(Decision::SWAP); }"),
                                      ("{ return Some(Decision::Discard); }", "{ return Some(Decision::Confirm); }"),
                                      ("Decision::SWAP", "Decision::Discard"))),
    "thread-cursor-skip": ("work_run", (("at = at + 1;", "at = at + 2;"),)),
}
# The entry shapes the language refuses (names that may differ between the hand and root.pruv), each with its GAPS row.
DIFFERENCES = {
    "Row": "LMAPPLAN177-G1 / 178-G1 (entry part): `threads: Option<Vec<Thread>>` in a Vec element",
    "RowThreads": "LMAPPLAN177-G1 / 178-G1 (entry part)",
    "ThreadList": "LMAPPLAN177-G1 / 178-G1 (entry part)",
    "work_run": "LMAPPLAN177-G1 / 178-G1 (entry part): flat `threads` Vec and a running cursor",
    "MemorySource": "LMAPPLAN185-G1: a payload enum param whose payloads are String-payload enums",
    "memory_apply": "LMAPPLAN185-G1: the source as `Option<SourceKind>` and its fields as params",
    "CommonEngines": "LMAPPLAN177-G1 / 178-G1 (entry part): `Option<Vec<CommonEngine>>`",
    "EnginesShape": "LMAPPLAN177-G1 / 178-G1 (entry part)",
    "rules_apply": "LMAPPLAN177-G1 / 178-G1 (entry part): a shape enum and a plain Vec",
}


def run(command):
    result = subprocess.run(list(map(str, command)), capture_output=True, text=True, timeout=900)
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


def fixed_cases():
    """Boundaries the generators above rarely or never make."""
    ids = {"id": "scan", "rowId": "row"}
    thread = {"source": "claude", "thread": "t"}
    item = {"key": "key", "scope": "global"}

    def edges(cap):
        for n in (0, 1, cap, cap + 1):
            yield "x" * n
        # an astral char (two UTF-16 units) ending at the cap and straddling it
        yield "x" * (cap - 2) + "😀"
        yield "x" * (cap - 1) + "😀"

    for kind, field, cap, base in (
        ("migrate-scan-continue", "id", 64, {}), ("migrate-work-checkup", "rowId", 32, ids),
        ("migrate-work-rule", "key", 64, dict(ids, key="k")), ("migrate-rules-preview", "key", 1200, ids),
        ("migrate-archive-resume", "sourceId", 64, {}), ("migrate-run-cancel", "runId", 64, {}),
    ):
        for value in edges(cap):
            yield kind, dict(base, **{field: value})
    for offset in ({}, {"offset": 0}, {"offset": -1}, {"offset": 1.5}, {"offset": 2**53}):
        yield "migrate-work-threads", dict(ids, **offset)
        yield "migrate-history", dict(offset)
    for n in (0, 1, 200, 201):
        yield "migrate-work-run", {"id": "scan", "rows": [{"rowId": "row"}] * n}
    for threads in ({}, {"threads": []}, {"threads": [thread] * 100}, {"threads": [thread] * 101}, {"threads": "no"}):
        yield "migrate-work-run", {"id": "scan", "rows": [dict(threads, rowId="row")]}
        # the flat thread cursor: a second and third row after this one
        yield "migrate-work-run", {"id": "scan", "rows": [dict(threads, rowId="row"),
              {"rowId": "r2", "threads": [thread, thread, thread]}, {"rowId": "r3", "threads": [thread]}]}
    yield "migrate-work-run", {"id": "scan", "rows": [{"rowId": "a", "threads": [thread]},
          {"rowId": "b", "threads": [thread, {"source": "", "thread": "t"}]}]}
    for n in (0, 1, 60, 61):
        for engines in ({}, {"commonEngines": []}, {"commonEngines": ["claude", "codex"]},
                        {"commonEngines": ["claude", "codex", "claude"]}, {"commonEngines": ["agy"]}):
            yield "migrate-rules-apply", dict(ids, keys=["k"] * n, **engines)
    source = dict(ids, kind="row")
    for n in (0, 1, 60, 61):
        yield "migrate-memory-apply", {"source": source, "items": [item] * n}
    for scope in ("global", "project", "other"):
        for extra in ({}, {"projectId": "p"}, {"text": "x" * 20000}, {"text": "x" * 20001}, {"confirmSensitive": "yes"}):
            yield "migrate-memory-apply", {"source": source, "items": [dict(item, scope=scope, **extra)]}
    for value in (source, {"kind": "paste", "app": "other", "text": "t"}, {"kind": "file", "id": "a", "rowId": "b"},
                  {"id": "a", "rowId": "b"}, {"kind": "paste", "app": "other", "text": "x" * 262144},
                  {"kind": "paste", "app": "other", "text": "x" * 262145}):
        yield "migrate-memory-apply", {"source": value, "items": [item]}
    for kind, field, cap in (("migrate-archive-import", "paths", 1000), ("migrate-suggest-add", "folders", 10)):
        for n in (0, 1, cap, cap + 1):
            yield kind, {field: ["/a"] * n}
        for value in ("rel", "/a\0b"):
            yield kind, {field: [value]}
    for engine in ("codex", "claude", "agy", "grok", "opencode", "kiro", "qwen", "gemini", "copilot", "cursor", "vim"):
        yield "import-summary-start", {"sessionId": ID, "requestId": ID, "to": engine, "summarizer": engine}
    for account in ({}, {"toAccount": ACCOUNT}, {"toAccount": "acc_123"}):
        for decision in ("confirm", "cancel", "discard", "keep"):
            yield "import-summary-decide", dict(account, sessionId=ID, compactionId=ID, decision=decision, to="codex")


def lair_copy(work, args):
    """The pinned sources, every judged range asserted by number and hash."""
    if args.lair_copy:
        copy = args.lair_copy.resolve()
    else:
        copy = work / "lair"
        for path in SOURCES:
            (copy / path).parent.mkdir(parents=True, exist_ok=True)
            (copy / path).write_text(run(["git", "-C", LAIR_REPO, "show", f"{LAIR_COMMIT}:{path}"]), encoding="utf-8")
    count = 0
    for path, first, last, digest in RANGES:
        lines = (copy / path).read_text(encoding="utf-8").split("\n")[first - 1:last]
        if hashlib.sha256("\n".join(lines).encode()).hexdigest() != digest:
            raise RuntimeError(f"{path}:{first}-{last} is not the text of {LAIR_COMMIT}")
        count += last - first + 1
    print(f"source: {count} lines in {len(RANGES)} ranges match {LAIR_COMMIT} (number, sha256)", flush=True)
    return copy


def prepare(work, args):
    lair = lair_copy(work, args)
    random_cases = list(cases(args.seed, args.random))
    fixed = list(fixed_cases())
    fixtures = random_cases + fixed
    fixture = work / "cases.json"
    fixture.write_text(json.dumps(fixtures), encoding="ascii")
    ranges = work / "ranges.json"
    ranges.write_text(json.dumps(RANGES), encoding="ascii")
    wire = work / "cases.txt"
    judge = [os.getenv("NODE", "node"), HERE / "judge.mjs", lair, ranges, fixture]
    run([*judge, "--wire", wire])
    print(f"cases: {len(random_cases)} generated + {len(fixed)} fixed", flush=True)
    return judge, wire, len(fixtures)


def types_of(source):
    out = {}
    for kind, name, body in re.findall(r"^(?:pub )?(struct|enum) (\w+) \{(.*?)\}", source, re.M | re.S):
        body = re.sub(r"\((.*?)\)", lambda m: "(" + re.sub(r"\b\w+: ", "", m.group(1)).replace(", ", ";") + ")", body)
        members = [m.strip().removeprefix("pub ") for m in body.split(",") if m.strip()]
        out[name] = (kind, tuple(members))
    return out


def fns_of(source, pruv):
    """name -> (params, result, body form); contracts are Pruv-only text."""
    if pruv:
        source = re.sub(r"^ +(?:ensures|requires|invariant|decreases) .*\n", "", source, flags=re.M)
    out = {}
    for name, params, result, body in re.findall(
            r"^(?:pub )?fn (\w+)\((.*?)\)(?: -> ([^\n{]+?))?\s*\{(.*?)\}$(?=\n\n|\n*\Z)", source, re.M | re.S):
        params = re.sub(r"&\[(\w+)\]", r"Vec<\1>", params).replace("&", "")
        form = [len(re.findall(p, body)) for p in (r"\bwhile\b", r"\bif\b", r"\bmatch\b", r"=>", r"\breturn\b",
                                                  r"&&", r"\|\|", r'string_eq\(|\bs == "')]
        out[name] = (re.sub(r"\s+", " ", params).strip(), result.strip(), tuple(form))
    return out


def check_structure():
    """root.pruv against the hand: the same types and fns (signatures, `&` aside) in the same order, and per fn the
    same count of loops, ifs, matches, arms, returns, && / || and text comparisons. Only DIFFERENCES may differ."""
    hand = re.sub(r"(?m)^[ \t]*//.*\n", "", (HERE / "hand/migratein.rs").read_text())
    root = re.sub(r"(?m)^[ \t]*//.*\n", "", (HERE / "root.pruv").read_text())
    bad = 0
    listed = set()
    counts = []
    for label, h, p in (("type", types_of(hand), types_of(root)), ("fn", fns_of(hand, False), fns_of(root, True))):
        counts.append(len(h))
        for name in dict.fromkeys([*h, *p]):
            if h.get(name) != p.get(name):
                if name in DIFFERENCES:
                    listed.add(name)
                else:
                    bad += 1
                    print(f"{label} {name} differs: hand {h.get(name)}\n  root {p.get(name)}")
        order = lambda d: [n for n in d if n not in DIFFERENCES]
        if order(h) != order(p):
            bad += 1
            print(f"{label} order differs")
    declared = len(re.findall(r"^(?:pub )?fn ", hand, re.M))
    if counts[1] != declared:
        bad += 1
        print(f"fn parser read {counts[1]} of {declared}")
    for name in sorted(listed):
        print(f"listed difference {name}: {DIFFERENCES[name]}")
    print(f"structure diff vs hand: {bad} unlisted, {len(listed)} listed names ({counts[0]} types, {counts[1]} fns)", flush=True)
    return bad == 0


def harness():
    return (HERE / "harness.rs").read_text().replace(
        '"hand/migratein.rs"', json.dumps(str(HERE / "hand/migratein.rs"), ensure_ascii=False)
    )


def compare(exe, fixture, directory, label, hand_only=False):
    """Unexplained differences per lane against Lair, then lines where the two lanes' typed results differ."""
    judge, wire, count = fixture
    lanes = ("hand",) if hand_only else ("hand", "pruv")
    outputs = []
    for lane in lanes:
        output = directory / f"{lane}.txt"
        output.write_text(run([exe, lane, wire]), encoding="ascii")
        outputs.append(output)
    reports = json.loads(run([*judge, *outputs]))
    differences = []
    for lane, report in zip(lanes, reports):
        differences.append(report["differences"])
        print(f"{label}/{lane}: {count} cases ({report['accepted']} accepted by Lair), {differences[-1]} unexplained", flush=True)
        for example in report["examples"][:4]:
            print(json.dumps(example)[:300])
    if not hand_only:
        typed = sum(a != b for a, b in zip(outputs[0].read_text().split("\n"), outputs[1].read_text().split("\n")))
        print(f"{label}: {typed} typed results (Ok / Err variant) differ between hand and Pruv", flush=True)
        differences.append(typed)
    return differences


def mutant_source(root, name):
    fn, edits = MUTANTS[name]
    start = re.search(rf"^(?:pub )?fn {fn}\(", root, re.M).start()
    end = root.index("\n}\n", start)
    body = root[start:end]
    # contracts keep the correct bound: only code lines are changed
    split = body.index("\n{")
    head, code = body[:split], body[split:]
    for before, after in edits:
        if code.count(before) != 1:
            raise RuntimeError(f"mutation anchor must be unique: {name}: {before} ({code.count(before)})")
        code = code.replace(before, after)
    return root[:start] + head + code + root[end:]


def mutate(common, compiler, compiler_run, work, fixture):
    """Each mutant twice: with the verifier, and with --no-verify so a case has to see it."""
    root = (HERE / "root.pruv").read_text()
    verifier = cases_killed = alive = 0
    for index, name in enumerate(MUTANTS):
        results = []
        for mode, extra in (("verify", []), ("no-verify", ["--no-verify"])):
            directory = work / f"mutant-{index}-{mode}"
            directory.mkdir()
            source = directory / "root.pruv"
            source.write_text(mutant_source(root, name))
            manifest = directory / "pruv.json"
            shutil.copyfile(HERE / "pruv.json", manifest)
            try:
                exe = common.build(compiler, compiler_run, "rs", "rust", source, directory,
                                   harness(), "migratein", ["--manifest", str(manifest), *extra])
            except RuntimeError as error:
                if mode == "verify" and "'stage': 'verify'" in str(error) and "timeout" not in str(error).lower():
                    results.append("verifier")
                    continue
                raise
            try:
                found = compare(exe, fixture, directory, f"mutant {name} {mode}")
                results.append("case" if found[0] == 0 and found[1] > 0 else "alive")
            except RuntimeError as error:
                if "panicked" not in str(error):
                    raise
                results.append("case (panic)")
        print(f"mutant {name}: verify -> {results[0]}, no-verify -> {results[1]}", flush=True)
        verifier += results[0] == "verifier"
        cases_killed += results[1].startswith("case")
        alive += results[0] == "alive" or results[1] == "alive"
    print(f"mutants: {len(MUTANTS) - alive}/{len(MUTANTS)} killed; {verifier} rejected by the verifier, "
          f"{cases_killed} killed by a case without it")
    return alive == 0


def perf(exe, rounds):
    print(run([exe, "perf", rounds]), end="", flush=True)
    for name in ("thread list M", "thread list L", "rules apply M", "scan continue tiny", "memory apply M", "archive import L"):
        rss = {lane: int(run([exe, "rss", lane, name])) for lane in ("hand", "pruv")}
        print(f"{name}: max RSS hand {rss['hand']} pruv {rss['pruv']} ({rss['pruv'] / rss['hand']:.3f}x)", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, help=f"a tree that holds the sources at {LAIR_COMMIT} (default: git show from LAIR_REPO)")
    parser.add_argument("--only", choices=("cases", "structure", "mutants", "perf"))
    parser.add_argument("--hand-only", action="store_true", help="use rustc and Node only")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=1400)
    parser.add_argument("--rounds", type=int, default=5)
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1:
        parser.error("--random must be nonnegative and --rounds positive")
    if args.hand_only and args.only != "cases":
        parser.error("--hand-only requires --only cases")
    if args.only == "structure":
        return int(not check_structure())
    failed = args.only is None and not check_structure()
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
