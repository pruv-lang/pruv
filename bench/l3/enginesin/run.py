"""LMAP-ABJ: compare the engine and system input readers with pinned Lair, check the structure against the hand Rust,
and run mutation and timing smoke lanes."""
# Judged Lair files at LAIR_COMMIT and the names this folder keeps: src/backend/inputs/engines.ts (ENGINES_INPUTS),
# src/backend/inputs/engine-import.ts (ENGINE_IMPORT_INPUTS), src/backend/inputs/sync.ts (SYNC_INPUTS),
# src/backend/inputs/system-resources.ts (SYSTEM_RESOURCES_INPUTS), src/backend/inputs/common.ts (InputReader,
# modelSchema, fits), src/backend/requests/common.ts (identifier), src/backend/input-limits.ts (ENGINE_PATH_MAX),
# src/shared/input-limits.ts, src/shared/requests/system-resources.ts (SYSTEM_RESOURCES_LIMITS,
# SystemResourcesRequest), src/shared/sync-contract.ts (SyncRequestKind, SYNC_REQUEST_KINDS),
# src/shared/contracts.ts (ENGINE_IDS).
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
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
LAIR_COMMIT = 'dc75b4738'
# The judged lines at LAIR_COMMIT: (file, first line, last line, sha256 of the lines joined by '\n'), in the order the
# judge concatenates them.
RANGES = [
    ('src/shared/contracts.ts', 466, 466, '9c51e8a54c67ca399e6e5891cad0669ad2a768c08487cf99ededdde0fda36f42'),
    ('src/backend/input-limits.ts', 2, 2, 'a367f781be6ad999c04fed26b6e99a0d29c49f2ecd7fb322ee2f0a0227bf0ae8'),
    ('src/shared/input-limits.ts', 3, 3, '4a4279c547718ac4cd6fe7375454b117d9052046f69e963d313198c6b4a93085'),
    ('src/shared/requests/system-resources.ts', 4, 11, '1c73484b60044fd3818345a48a8f861c60b1662e9924b4d808d5d5a91006b096'),
    ('src/shared/sync-contract.ts', 113, 113, '2344f28abb02bea112ad5bb42f27d16521cf455934b3eca801159cc6f30e3bc1'),
    ('src/backend/requests/common.ts', 71, 71, '183ae81f8d47c853975466302679e53398a8a480e5c5627408e88e64cdec1cc3'),
    ('src/backend/inputs/common.ts', 22, 22, 'fd35f76f7ac486cb3a5fb16ba2fbb7016e24565f1c10a28a306e81c4e1e0d28f'),
    ('src/backend/inputs/common.ts', 89, 91, 'ad73dcb4400823c5b5ab69dd5c680237e3ba53e5e80fdb3519c25401c056afac'),
    ('src/backend/inputs/common.ts', 94, 94, '747c1421c69404edb154fe82145e8701b4dd90a66d1f16093124b66ab940cb71'),
    ('src/backend/inputs/common.ts', 97, 97, '901924c8dc99b94f3b9d30571fcb8bf16e7796a18991d5b236694bdcba32a32a'),
    ('src/backend/inputs/common.ts', 100, 103, 'cef8640b1f422e22da4bb5c935ef4b54d93e6e19cf2a64da6bdd3072e9a3e3f7'),
    ('src/backend/inputs/common.ts', 123, 123, '13fe36f036d51d75f65eb166ca8d71f2483eb8b4d431b80e6cd9532190f88dff'),
    ('src/backend/inputs/engines.ts', 8, 57, 'b7709e19f2ca6cbaa77c639936c6f005948c096031ee8dc3bdba22b07b8912e4'),
    ('src/backend/inputs/engine-import.ts', 8, 27, 'fb5f2c0ba7bd7dafe2587b0ce5ab973290d5693764ac78e488040ca7399bd30b'),
    ('src/backend/inputs/sync.ts', 7, 24, '5d112daa8b2fcf6a2b6df6eb0b57c417c149039981198cab9d6bc419057ee860'),
    ('src/backend/inputs/system-resources.ts', 6, 19, '01eaff404afb5706f4de345fb800c26bd9a651fc7f0bc8e8ff580e436ab4f1d6'),
]
ID = "abcdef00-1234-abcd-5678-0123456789ab"
ENGINES = "codex claude agy grok opencode kiro qwen gemini copilot cursor".split()
SYNC_KINDS = "probe create join rejoin unlock update passphrase now remove-device leave".split()
CELLS = "engine_update_all_M thread_id_L system_resources_tiny engines_of_L local_model_unload_M".split()
KEEP_LAST = """let mut later: bool = false;
                let mut k: i64 = i + 1;
                while k < n
                    invariant n == len(engines) && i < k && k <= n
                    decreases n - k
                {
                    match engine_of(vec_get::<String>(engines, k)) { Some(x) => { if x == e { later = true; } } None => {} }
                    k = k + 1;
                }
                if !later { out = vec_push::<Engine>(move out, e); }"""
MUTANTS = {
    "reject last engine": ('if string_eq(s, "cursor") { return', 'if string_eq(s, "other") { return'),
    "lower list cap": ("if n > 10", "if n > 9"),
    "allow overlong batch": ("utf16_fits(s, 100)", "utf16_fits(s, 101)"),
    "drop underscore from thread": ("{ return alnum(c) || c == 95", "{ return alnum(c) || c == 47"),
    "keep absent detail": ("DetailField::Absent => { return Ok(false); }", "DetailField::Absent => { return Ok(true); }"),
    "dedup_keep_last": ("if !seen { out = vec_push::<Engine>(move out, e); }", KEEP_LAST),
    "path_null_rejected": ("PathField::Null => { return Ok(()); }", "PathField::Null => { return Err(PathFail::Path); }"),
    "mode_same_dropped": ('if string_eq(s, "same") { return', 'if string_eq(s, "other") { return'),
    "take_over_relative_ok": ("folder_ok(project.text, project.absolute)", "folder_ok(project.text, true)"),
    "unload_url_2049": ("utf16_fits(v, 2048)", "utf16_fits(v, 2049)"),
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


def fixed():
    """Inputs the random generators rarely make (GAPS LMAPWXWY-T1)."""
    opening = dict(source="codex", folder="/work", thread="a._-9", mode="fork")
    takeover = dict(sessionId=ID, requestId=ID, projectPath="/work")
    unload = dict(provider="ollama", model="qwen:7b")
    engine_path = dict(engine="codex", path="")
    for r in ("x", 7, True):
        for op in ("check-engine", "engine-path", "engine-update-all", "system-resources"):
            yield op, r
    for engine in (*ENGINES, "Codex", "cursor\n", "codex\0", "", None, 1, True):
        yield "engine-pick", engine
        yield "engine-path", dict(engine_path, engine=engine)
        yield "engine-update-cancel", {"engine": engine, "jobId": ID}
        yield "engine-install-cancel", {"engine": engine, "jobId": ID}
        yield "engine-update-all", {"engines": [engine]}
    for value in ([], ["agy"], ENGINES, ENGINES + ["agy"], ["kiro", *ENGINES[:8], "kiro"],
                  ["cursor", "codex", *["agy"] * 7, "cursor"]):
        yield "engine-list", value
        yield "engine-update-all", {"engines": value}
    yield "engine-update-all", {"engines": ["codex", "claude", "agy"]}, {"holes": [1]}
    yield "engine-update-all", {"engines": ["codex", "claude"]}, {"holes": [0, 1]}
    for char, width in (("a", 1), ("\u00e9", 1), ("\U0001F600", 2)):
        for units in (4096, 4097):
            yield "engine-path", dict(engine_path, path=char * (units // width) + "a" * (units % width))
        for units in (2048, 2049):
            yield "local-model-unload", dict(unload, baseUrl=char * (units // width) + "a" * (units % width))
    for path in ("/a\0", "\0", None):
        yield "engine-path", dict(engine_path, path=path)
    yield "engine-path", {"engine": "codex"}
    for value in (ID[:35], ID, ID + "a", ID.upper()):
        yield "engine-install-cancel", {"engine": "codex", "jobId": value}
        yield "session-take-over", dict(takeover, sessionId=value)
        yield "session-take-over", dict(takeover, requestId=value)
    for n in (0, 1, 100, 101):
        yield "batch-id", "b" * n
        yield "engine-update-all-cancel", {"batchId": "b" * n}
    for n in (0, 1, 80, 81):
        yield "engine-import-list", dict(opening, source="s" * n)
        yield "engine-import-open", dict(opening, source="s" * n)
    for n in (0, 1, 200, 201):
        yield "thread-id", "t" * n
        yield "engine-import-open", dict(opening, thread="t" * n)
    for char in "_.-,":
        yield "thread-id", "a" + char
        yield "engine-import-open", dict(opening, thread="a" + char)
    for mode in ("fork", "same", "Fork"):
        yield "engine-import-open", dict(opening, mode=mode)
    yield "engine-import-open", {k: v for k, v in opening.items() if k != "mode"}
    for model in ("", "m", "m" * 128, "m" * 129, ".m", "/m", "[m", "m\u00e9", "\u00e9m"):
        yield "local-model-unload", dict(unload, model=model)
    yield "local-model-unload", unload
    for url in (None, 1, True, {}):
        yield "local-model-unload", dict(unload, baseUrl=url)
    for detail in (True, False, "true"):
        yield "system-resources", {"detail": detail}
    yield "system-resources", {}
    for code in range(32):
        c = chr(code)
        yield "engine-pick", "codex" + c
        yield "check-engine", {"engine": c}
        yield "engine-path", dict(engine_path, path="/a" + c)
        yield "engine-path", dict(engine_path, engine="codex" + c)
        yield "engine-install-cancel", {"engine": "codex", "jobId": ID[:-1] + c}
        yield "session-take-over", dict(takeover, sessionId=c + ID[1:])
        yield "session-take-over", dict(takeover, requestId=ID[:-1] + c)
        yield "session-take-over", dict(takeover, projectPath="/w" + c)
        yield "engine-update-all", {"engines": ["codex" + c]}
        yield "engine-update-all-cancel", {"batchId": c}
        yield "engine-import-list", dict(opening, source=c)
        yield "engine-import-list", dict(opening, folder="/" + c)
        yield "engine-import-open", dict(opening, thread="a" + c)
        yield "engine-import-open", dict(opening, mode="fork" + c)
        yield "engine-import-open", dict(opening, targetAccount="a" + c), {"account": True}
        yield "local-model-unload", dict(unload, baseUrl=c)
        yield "local-model-unload", dict(unload, provider="ollama" + c)


def lair_copy(work, args):
    """The pinned files (from --lair-copy or git), every judged range asserted by number and sha256."""
    if args.lair_copy:
        copy = args.lair_copy.resolve()
    else:
        copy = work / "lair"
        for path in sorted({r[0] for r in RANGES}):
            (copy / path).parent.mkdir(parents=True, exist_ok=True)
            (copy / path).write_text(run(["git", "-C", LAIR, "show", f"{LAIR_COMMIT}:{path}"]), encoding="utf-8")
    total = 0
    for path, first, last, digest in RANGES:
        lines = (copy / path).read_text(encoding="utf-8").split("\n")
        if hashlib.sha256("\n".join(lines[first - 1:last]).encode()).hexdigest() != digest:
            raise RuntimeError(f"{path}:{first}-{last} differs from {LAIR_COMMIT}")
        total += last - first + 1
    print(f"source: {len(RANGES)} ranges, {total} lines match {LAIR_COMMIT} (number, sha256)", flush=True)
    return copy


def prepare(work, args):
    lair = lair_copy(work, args)
    ranges = work / "ranges.json"
    ranges.write_text(json.dumps([r[:3] for r in RANGES]), encoding="ascii")
    base = list(cases(args.seed, args.random))
    extra = list(fixed())
    fixture = work / "cases.json"
    fixture.write_text(json.dumps(base + extra), encoding="ascii")
    print(f"cases: {len(base) + len(extra)} ({len(base)} generated, {len(extra)} fixed)", flush=True)
    wire = work / "cases.txt"
    judge = [os.getenv("NODE", "node"), HERE / "judge.mjs", lair, ranges, fixture]
    run([*judge, "--wire", wire])
    return judge, wire, len(base) + len(extra)


def check_structure():
    """root.pruv against the hand Rust: the same types (members and payload types) and fns in the same order, the same
    parameter and result types (after &str -> str, &[T] -> Vec<T>, u8 / usize -> i64), and per fn the same sequence of
    if / while / match / match arm / return / equality / vector new / push."""
    def clean(path):
        source = re.sub(r"//.*", "", path.read_text())
        source = re.sub(r"^#\[.*\n", "", source, flags=re.M)
        return re.sub(r"^ +(?:ensures|requires|invariant|decreases) .*\n", "", source, flags=re.M)

    def norm(text):
        text = re.sub(r"&\[(\w+)\]", r"Vec<\1>", text.replace("pub ", "").replace("value: ", ""))
        return re.sub(r"\b(?:u8|usize)\b", "i64", re.sub(r"\s+", " ", text.replace("&", ""))).strip()

    def types(source):
        return [(kind, name, norm(body)) for kind, name, body in
                re.findall(r"^(?:pub )?(struct|enum) (\w+) \{(.*?)\}", source, re.M | re.S)]

    events = {"string_eq": "==", "Vec::new": "new", "vec_new": "new", ".push(": "push", "vec_push": "push",
              "Vec::with_capacity": "reserve", "vec_reserve": "reserve"}

    def fns(source):
        out = []
        parts = re.split(r"^(?:pub )?fn (\w+)\(", source, flags=re.M)
        for name, rest in zip(parts[1::2], parts[2::2]):
            params, rest = rest.split(") -> ", 1)
            result, body = rest.split("{", 1)
            body = body.split("\n}\n")[0] if "\n}\n" in body else body
            body = re.split(r"^(?:pub )?(?:struct|enum) ", body, flags=re.M)[0]
            seen = re.findall(r"\b(?:if|while|match|return)\b|=>|==|!=|string_eq|Vec::new|vec_new|Vec::with_capacity|vec_reserve|"
                              r"\.push\(|vec_push", body)
            seen = [events.get(x, x) for x in seen]
            # `Vec::with_capacity(n)` is `vec_new` then `vec_reserve` in Pruv
            seen = [x for i, x in enumerate(seen) if not (x == "new" and seen[i + 1:i + 2] == ["reserve"])]
            out.append((name, norm(params), norm(result.replace("! alloc", "")), seen))
        return out

    hand, root = clean(HERE / "hand/enginesin.rs"), clean(HERE / "root.pruv")
    ht, rt, hf, rf = types(hand), types(root), fns(hand), fns(root)
    diffs = 0
    for label, h, r in (("types", ht, rt), ("fns", hf, rf)):
        if [x[1 if label == "types" else 0] for x in h] != [x[1 if label == "types" else 0] for x in r]:
            diffs += 1
            print(f"{label} differ in names or order")
        for a, b in zip(h, r):
            if a != b:
                diffs += 1
                print(f"  hand {a}\n  root {b}")
    print(f"structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)")
    return bool(diffs)


def perf(exe, rounds):
    print(run([exe, "perf", rounds]), end="", flush=True)
    for cell in CELLS:
        found = {}
        for lane in ("pruv", "hand"):
            process = subprocess.Popen([str(exe), "mem", cell, lane], stdout=subprocess.PIPE, text=True)
            out = process.stdout.read()
            _, status, usage = os.wait4(process.pid, 0)
            process.returncode = os.waitstatus_to_exitcode(status)
            if process.returncode:
                raise RuntimeError(f"mem {cell} {lane}: exit {process.returncode}")
            rss = usage.ru_maxrss // 1024 if sys.platform == "darwin" else usage.ru_maxrss
            found[lane] = {**json.loads(out), "rss_kb": rss}
        p, h = found["pruv"], found["hand"]
        print(f"  {cell}: allocs {p['allocs']}/{h['allocs']} peak heap {p['peak_heap']}/{h['peak_heap']} B "
              f"max RSS {p['rss_kb']}/{h['rss_kb']} KB (Pruv/hand, 1M calls)", flush=True)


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
    parser.add_argument("--lair-copy", type=Path, help="tree holding the pinned sources (default: git show from $LAIR_REPO)")
    parser.add_argument("--only", choices=("cases", "mutants", "structure", "perf"))
    parser.add_argument("--hand-only", action="store_true", help="use rustc and Node only")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=300)
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1:
        parser.error("--random must be nonnegative and --rounds positive")
    if args.hand_only and args.only != "cases":
        parser.error("--hand-only requires --only cases")
    if args.only == "structure":
        return int(check_structure())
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
        failed = args.only is None and check_structure()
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
