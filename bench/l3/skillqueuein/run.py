"""LMAP-ABK: compare the skill and session-list input readers with pinned Lair, check the structure against the hand
Rust, and run mutation and timing smoke lanes."""
# Judged Lair files at LAIR_COMMIT and the names this folder keeps: src/backend/inputs/skills.ts (SKILLS_INPUTS),
# src/backend/inputs/session-list.ts (SESSION_LIST_INPUTS), src/backend/input-limits.ts (CUSTOM_SKILL_ID),
# src/backend/requests/skills.ts (ENGINE_SKILLS, SkillKind), src/backend/requests/common.ts (identifier),
# src/backend/inputs/common.ts (fits, FILE_PATH_MAX), src/shared/contracts.ts (ENGINE_IDS),
# src/backend/session-record-view.ts (readRecordScope).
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
    ('src/backend/requests/common.ts', 71, 71, '183ae81f8d47c853975466302679e53398a8a480e5c5627408e88e64cdec1cc3'),
    ('src/backend/input-limits.ts', 8, 8, '27ceb5f687c2035fc1a644e9e1475a1cee7348440fa71c6ff4e45548eece6062'),
    ('src/backend/inputs/common.ts', 39, 39, '83a92267f34d1e407a2c9cdc475f36b49e0224f764ae32e1cd0538311d35cbb8'),
    ('src/backend/inputs/common.ts', 42, 42, 'ef2908a64cecd41e14e120af095e4ada0d6551a448c8a3bd14944a6ba6356430'),
    ('src/backend/inputs/common.ts', 89, 91, 'ad73dcb4400823c5b5ab69dd5c680237e3ba53e5e80fdb3519c25401c056afac'),
    ('src/backend/inputs/common.ts', 94, 96, 'af936762a9a0be94f399ad3116872b1570a202ae4632831547e49a627a75dd49'),
    ('src/backend/inputs/common.ts', 117, 117, '24e40821e32962c8742d384bf7ae9c301b5a1279103302e84ce9d5729603a145'),
    ('src/backend/requests/skills.ts', 51, 51, 'e125c0e095cf26b7164d5c8750710a84ad828c54aba5d42755aff43947943f6e'),
    ('src/shared/contracts.ts', 466, 466, '9c51e8a54c67ca399e6e5891cad0669ad2a768c08487cf99ededdde0fda36f42'),
    ('src/backend/session-record-view.ts', 72, 80, '0ab7a5f22cf1a3fdbd2ac377ce666bd443ac76ad3724e2fb67404775f4e47e57'),
    ('src/backend/inputs/skills.ts', 1, 99, '88aee42d8f4b785fc884dae1de135cb0418f3246fe5333172212b39333ed621d'),
    ('src/backend/inputs/session-list.ts', 1, 66, '8cf11de6784ebe288127a4f1401a32ebca74e9f00008cb23cdcde6f9f55c5330'),
]
CELLS = "translate_run_M custom_engines_M end_temporary_tiny skills_list_tiny queue_edit_L".split()
MUTANTS = {
    "raise skill ID cap": ("n == 0 || n > 64 {", "n == 0 || n > 65 {"),
    "allow underscore in custom ID": ("{ return lower_hex(c) || (c >= 65 && c <= 70) || c == 45; }",
                                      "{ return lower_hex(c) || (c >= 65 && c <= 70) || c == 45 || c == 95; }"),
    "allow three engines": ("original_len > 2 { return false; }", "original_len > 3 { return false; }"),
    "raise fingerprint cap": ("utf16_fits(v, 800)", "utf16_fits(v, 801)"),
    "raise turn limit": ("{ return v >= 1 && v <= 100000; }", "{ return v >= 1 && v <= 100001; }"),
    "raise through cap": ("utf16_fits(v, 40)", "utf16_fits(v, 41)"),
    "language_drop_en": ('if string_eq(s, "en") { return', 'if string_eq(s, "xx") { return'),
    "skill_engine_drop_grok": ('if string_eq(s, "grok") { return Some(SkillEngine::Grok); }',
                               'if string_eq(s, "xxxx") { return Some(SkillEngine::Grok); }'),
    "target_keep_without_model": (
        "TextField::Text(v) => { return utf16_fits(v, 200); }\n        TextField::Absent => { return false; }",
        "TextField::Text(v) => { return utf16_fits(v, 200); }\n        TextField::Absent => { return true; }"),
    "register_global_needs_project": ("if s != RegisterScope::Global && !required_project(project)",
                                      "if !required_project(project)"),
    "snapshot_scope_always": ("return Ok(record_scope);", "return Ok(true);"),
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


def fixed():
    """Inputs the random generators rarely make (GAPS LMAPWXWY-T1)."""
    def sized(units, char):
        width = 2 if char == "😀" else 1
        return char * (units // width) + "a" * (units % width)

    for n in (0, 1, 64, 65):
        for char in "_-.":
            value = char * n
            yield "skill-id-ok", value
            yield "skill-read", {"listId": value, "id": "a"}
            yield "skill-read", {"listId": "a", "id": value}
    for value in ("a" * 35, "a" * 36, "a" * 37, "ABCDEF" * 6, "a" * 35 + "_", "_" + "a" * 35):
        yield "custom-skill-id-ok", value
        yield "lair-custom-skill-delete", {"id": value}
        yield "lair-custom-skill-set-enabled", {"id": value, "enabled": True}
    for code in range(32):
        c = chr(code)
        bad = ID[:-1] + c
        yield "skills-list", {"projectId": bad}
        yield "lair-custom-skill-register", dict(REGISTER, projectId=bad)
        yield "snapshot", {"sessionId": bad}
        yield "queue-edit", dict(ITEM, text="", sessionId=bad)
        yield "queue-edit", dict(ITEM, text="", itemId=c + ID[1:])
        yield "queue-edit", dict(ITEM, text=c)
        yield "queue-cancel", dict(ITEM, kind="queue-cancel", itemId=bad)
        yield "delete-session", {"sessionId": bad}
        yield "skills-list", {"language": "ko" + c}
        yield "skill-read", {"listId": "a" + c, "id": "a"}
        yield "skill-read", {"listId": "a", "id": c}
        yield "lair-custom-skill-delete", {"id": CUSTOM[:-1] + c}
        yield "lair-custom-skill-register", dict(REGISTER, scope="global" + c)
        yield "lair-custom-skill-register", dict(REGISTER, sourceFolder=c)
        yield "lair-custom-skill-register", dict(REGISTER, engines=["codex" + c])
        yield "skills-off-restore", {"engine": "grok" + c, "key": "k"}
        yield "skills-off-restore", {"engine": "grok", "key": c}
        yield "skill-translate-run", dict(TRANSLATE, target=dict(TARGET, engine="codex" + c, model=c), fingerprint=c)
        yield "mark-seen", dict(SESSION, through="2026-12-06" + c)
    for language in ("ko", "en", "ja", "KO", "", None, 1, True, [], {}):
        for op in ("skills-list", "skill-translate-plan", "skill-translate-run", "skill-set-off"):
            yield op, dict(BASE[op], language=language)
    for op in ("skills-list", "skill-translate-plan", "skill-translate-run", "skill-set-off"):
        yield op, {k: v for k, v in BASE[op].items() if k != "language"}
    for value in ([], ["claude"], ["claude", "codex"], ["claude", "codex", "claude"], ["grok"], ["codex", "grok"]):
        yield "engines-list-ok", value
        yield "lair-custom-skill-register", dict(REGISTER, engines=value)
    yield "engines-list-ok", [None, "codex"], [0]
    yield "lair-custom-skill-register", dict(REGISTER, engines=[None, "codex"]), [0]
    targets = [None, [], {}, "codex", {"engine": "codex"}, {"model": "m"}]
    for char in ("a", "é", "😀"):
        for units in (200, 201):
            for key in ("model", "effort", "account"):
                targets.append(dict(TARGET, **{key: sized(units, char)}))
        for units in (800, 801):
            value = sized(units, char)
            yield "fingerprint-keep", value
            yield "skill-translate-run", dict(TRANSLATE, target=TARGET, fingerprint=value)
        for units in (50_000, 50_001):
            yield "queue-edit", dict(ITEM, text=sized(units, char))
        for units in (4096, 4097):
            yield "skills-off-restore", {"engine": "claude", "key": sized(units, char)}
            yield "lair-custom-skill-register", dict(REGISTER, sourceFolder=sized(units, char))
    for key in ("effort", "account"):
        for value in (None, 1, True, [], {}):
            targets.append(dict(TARGET, **{key: value}))
    targets += [dict(TARGET, engine=e) for e in "codex claude agy grok opencode kiro qwen gemini copilot cursor".split()]
    for value in targets:
        yield "translate-target-keep", value
        yield "skill-translate-run", dict(TRANSLATE, target=value, fingerprint="f")
    yield "skill-translate-run", dict(TRANSLATE)
    for value in (None, 1, True, [], {}):
        yield "fingerprint-keep", value
    for value in (0, 1, 100_000, 100_001, 1.5, "1", None):
        yield "turn-limit-ok", value
        yield "snapshot", dict(SESSION, turnLimit=value)
    for value in ("", "2026-12-06" + " " * 30, "2026-12-06" + " " * 31, "x" * 40, "x" * 41, "not a date", None, 5):
        yield "through-ok", value
        yield "mark-seen", dict(SESSION, through=value)
    for value in ("", "k"):
        yield "skills-off-restore", {"engine": "codex", "key": value}
    for value in ("view", "View", {"anchor": ["a", "b"]}, {"anchor": []}, {}, [], None, 1, True):
        yield "snapshot", dict(SESSION, recordScope=value)
    for stop in (True, False, None, 1, "true"):
        yield "end-temporary", dict(SESSION, stop=stop)
    yield "end-temporary", dict(SESSION)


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
        text = re.sub(r"&\[(\w+)\]", r"Vec<\1>", text.replace("pub ", "").replace("value: ", "").replace("finite: ", ""))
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

    hand, root = clean(HERE / "hand/skillqueuein.rs"), clean(HERE / "root.pruv")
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
    parser.add_argument("--lair-copy", type=Path, help="tree holding the pinned sources (default: git show from $LAIR_REPO)")
    parser.add_argument("--only", choices=("cases", "mutants", "structure", "perf"))
    parser.add_argument("--hand-only", action="store_true", help="use rustc and Node only")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=100)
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
                                   directory, harness(), "skillqueuein", flags)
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
