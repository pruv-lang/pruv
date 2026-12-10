"""Compare delegatein against the pinned Lair lines on both rs backends.

Judged: `identifier` (src/backend/requests/common.ts), `FILE_PATH_MAX`, `fits`, `idSchema`, `filePathOrEmptySchema`
(src/backend/inputs/common.ts), `ROLE_IDS` (src/shared/role-policy.ts) and `DELEGATION_INPUTS` with its schemas
(src/backend/inputs/delegation.ts)."""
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

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
WORK = HERE / "work"
ROOT = HERE / "root.pruv"
HAND = HERE / "hand" / "delegatein.rs"
MANIFEST = HERE / "pruv.json"
LAIR = Path(os.environ.get("LAIR_REPO", Path.home() / "Projects/lair"))
LAIR_COMMIT = 'dc75b4738'
DELEGATION = "src/backend/inputs/delegation.ts"
COMMON = "src/backend/inputs/common.ts"
REQUESTS = "src/backend/requests/common.ts"
POLICY = "src/shared/role-policy.ts"
SOURCES = [DELEGATION, COMMON, REQUESTS, POLICY]

# The judged lines, in the order the oracle module needs them: (path, first, last, sha256 of the lines joined by '\n').
RANGES = [
    (REQUESTS, 71, 71, "183ae81f8d47c853975466302679e53398a8a480e5c5627408e88e64cdec1cc3"),
    (COMMON, 42, 42, "ef2908a64cecd41e14e120af095e4ada0d6551a448c8a3bd14944a6ba6356430"),
    (COMMON, 89, 94, "3a1e3d12fa3a2542955370724a3a2b4d5b85950bfad90dcac2c22bcfce7ac132"),
    (COMMON, 119, 119, "5a7ba964d36878ac098152a26308403f4a2271deb4e7f798634c7302053d7329"),
    (POLICY, 9, 9, "f9d0836b7ef126b5eccd2deac36019f3fbd1f640417c5878a8ca4b3f9db4996a"),
    (DELEGATION, 9, 94, "e140d9357b9b70e57397f6f20c3764f361a914a315859a7a7b8e1312f0ae9ba0"),
]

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
# String edits of root.pruv; each must be rejected by the verifier or change a judged case.
MUTANTS = [
    ("supplementary_one_unit", "if c >= 240 { return 2; }", "if c >= 240 { return 1; }"),
    ("raise_task_cap", "return utf16_fits(s, 20000);", "return utf16_fits(s, 20001);"),
    ("drop_translate_role", "return Some(RoleId::Translate);", "return None;"),
    ("keep_false_skip", "SkipConflicts::No => { return Some(false); }", "SkipConflicts::No => { return Some(true); }"),
    ("undo_to_discard", "return Some(ChangeAction::Undo);", "return Some(ChangeAction::Discard);"),
    ("retain_absent_field",
     "fn text_slot(f: TextField, max: Option<usize>) -> Option<bool>",
     None),
    ("null_role_ok", "fn role_slot(f: TextField) -> Option<bool>", None),
    ("target_before_shape", "    if !id_ok(input.session) || !id_ok(input.client) { return DirectVerdict::Shape; }\n",
     "    match input.target {\n        TargetOutcome::PlainError => { return DirectVerdict::TargetError; }\n        _ => {}\n    }\n"
     "    if !id_ok(input.session) || !id_ok(input.client) { return DirectVerdict::Shape; }\n"),
    ("schedule_apply_no_attempt", "if id_ok(attempt) { return Some(ChangeRead::ScheduleApply); }",
     "if len(attempt) >= 0 { return Some(ChangeRead::ScheduleApply); }"),
    ("version_empty_ok", "return len(s) > 0 && utf16_fits(s, 200);", "return len(s) >= 0 && utf16_fits(s, 200);"),
]
# For a mutant with no replacement text: (old, new) edited at its first occurrence after the anchor fn.
INSIDE = {
    "retain_absent_field": ("TextField::Absent => { return Some(false); }", "TextField::Absent => { return Some(true); }"),
    "null_role_ok": ("TextField::Wrong => { return None; }", "TextField::Wrong => { return Some(true); }"),
}


def mutated(source, name, old, new):
    assert source.count(old) == 1, name
    if new is not None:
        return source.replace(old, new)
    before, after = INSIDE[name]
    start = source.index("\n{\n", source.index(old))
    at = source.index(before, start)
    return source[:at] + after + source[at + len(before):]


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


def fixed_cases():
    """Inputs the random generators rarely make: control characters, empties and the exact boundaries."""
    def request(kind, **changes):
        data = {**GOOD[kind], **changes}
        return "reader", {"kind": kind, **{k: v for k, v in data.items() if v is not MISSING}}

    controls = [chr(c) for c in range(32)]
    for kind, good in GOOD.items():
        for field, original in good.items():
            if original == ID:
                for bad in (*(ID[:-1] + c for c in controls), "", MISSING, 1):
                    yield request(kind, **{field: bad})
    for c in controls:
        for field in ("task", "role", "mode", "folder", "continue"):
            yield request("delegate-direct", **{field: c})
        yield request("delegation-change", version=c)
        yield request("delegation-change", action=c)
        yield request("delegation-approval", decision=c)
    for task in ("", "x" * 20000, "x" * 20001, "x" * 19998 + "\U0001f600", "x" * 19999 + "\U0001f600", MISSING, None):
        yield request("delegate-direct", task=task)
    for role in (*ROLES, "other", None):
        yield request("delegate-direct", role=role)
    for field in ("mode", "folder", "continue"):
        for value in (MISSING, None, 1, ""):
            yield request("delegate-direct", **{field: value})
    for folder in ("x" * 4096, "x" * 4097):
        yield request("delegate-direct", folder=folder)
    for value in (MISSING, None, "1", -1.25):
        yield request("delegate-direct", timeoutMinutes=value)
    for target in range(4):
        yield request("delegate-direct", target=target)
    for kind in ("delegation-view", "delegation-change"):
        for value in (MISSING, True, False, None, "true"):
            yield request(kind, skipConflicts=value)
        for action in (*ACTIONS, "other", MISSING):
            yield request(kind, action=action)
    for version in ("", "x" * 200, "x" * 201):
        yield request("delegation-change", version=version)


def execute(command):
    proc = subprocess.run([str(arg) for arg in command], capture_output=True, text=True, timeout=1800)
    if proc.returncode:
        raise RuntimeError(f"{command[0]} exited {proc.returncode}\n{proc.stdout}\n{proc.stderr}")
    return proc.stdout


def make_lair_copy(copy):
    """The pinned sources and valibot from the local Lair checkout."""
    for source in SOURCES:
        (copy / source).parent.mkdir(parents=True, exist_ok=True)
        (copy / source).write_text(execute(["git", "-C", LAIR, "show", f"{LAIR_COMMIT}:{source}"]))
    (copy / "valibot").mkdir(exist_ok=True)
    shutil.copyfile(LAIR / "node_modules/valibot/dist/index.mjs", copy / "valibot/index.mjs")
    return copy


def oracle_lines(copy):
    """Cut the judged lines out of the copy; each range is asserted by number and hash."""
    parts, count = [], 0
    for source, first, last, digest in RANGES:
        text = "\n".join((copy / source).read_text().split("\n")[first - 1:last])
        assert hashlib.sha256(text.encode()).hexdigest() == digest, (source, first, last)
        parts.append(text)
        count += last - first + 1
    path = WORK / "oracle_lines.ts"
    path.write_text("\n".join(parts) + "\n")
    print(f"source: {count} lines in {len(RANGES)} ranges match {LAIR_COMMIT} (number, sha256)", flush=True)
    return path


def squeeze(text):
    return re.sub(r"\s+", "", text)


def shape(path):
    """Types (kind, name, fields / variants) and, per fn, visibility, signature and the control flow and calls of the
    body, with the spellings the two languages must differ in removed."""
    source = re.sub(r"//[^\n]*", "", path.read_text())
    types = []
    for kind, name, body in re.findall(r"^pub (struct|enum) (\w+) \{(.*?)\}[ \t]*$", source, flags=re.M):
        body = re.sub(r"\bpub ", "", body)
        if kind == "enum":
            body = re.sub(r"\(\w+: ", "(", body)
        types.append((kind, name, squeeze(body).rstrip(",")))
    source = re.sub(r"^pub pred fn .*?^}\n", "", source, flags=re.M | re.S)
    source = re.sub(r"^\s*(?:assert|invariant|decreases|requires|ensures) [^\n]*\n", "", source, flags=re.M)
    heads = list(re.finditer(r"^(pub )?fn (\w+)\((.*?)\) -> ([^\n{]+?)\s*(?:\{[ \t]*)?$", source, flags=re.M))
    names = {m[2] for m in heads}
    functions = []
    for m in heads:
        params = m[3].replace("&", "")
        params = re.sub(r"\[(\w+)\]", r"Vec<\1>", params)
        body = source[m.end():source.index("\n}", m.end())]
        control = re.findall(r"\b(?:if|while|for|match|return)\b", body)
        calls = [c for c in re.findall(r"(?<![.\w])(\w+)\(", body) if c in names]
        functions.append((bool(m[1]), m[2], squeeze(params), squeeze(m[4]), control, calls))
    return types, functions


def run_structure():
    (hand_types, hand_fns), (pruv_types, pruv_fns) = shape(HAND), shape(ROOT)
    differences = 0
    for label, h, p in (("type", hand_types, pruv_types), ("fn", hand_fns, pruv_fns)):
        differences += abs(len(h) - len(p))
        for a, b in zip(h, p):
            if a != b:
                print(f"{label} differs:\n  hand {a}\n  pruv {b}")
                differences += 1
    print(f"structure diff vs hand: {differences} (over {len(hand_types)} types, {len(hand_fns)} fns)", flush=True)
    return bool(differences)


def rust_runner(gate, out, compiled=None, extra=()):
    out.mkdir(parents=True, exist_ok=True)
    source = (HERE / "harness.rs").read_text().replace("@HAND@", str(HAND))
    flags = []
    if compiled:
        source = source.replace("@SOL@", str(compiled))
        flags = ["--cfg", "pruv"]
    main = out / "main.rs"
    main.write_text(source)
    runner = out / "runner"
    execute([gate.RUSTC, "-O", "--edition", "2021", *flags, main, "-o", runner, *extra])
    return runner


def compile_backend(gate, backend, tag=None, root=ROOT):
    """Returns (runner, None) or (None, compile / verify diagnostics)."""
    out = WORK / (tag or backend)
    out.mkdir(exist_ok=True)
    built = gate.compile_pruv("rs", str(root), str(out), backend,
                              ["--manifest", str(MANIFEST), "--proof-cache", str(out / "proof"),
                               "--module-cache", str(out / "module")] if root == ROOT else [])
    if built["rc"]:
        return None, built["errors"] or built["stderr"]
    extra = []
    if built["ll"]:
        spec = importlib.util.spec_from_file_location("llvm_lto", REPO / "tests/llvm_lto.py")
        lto = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(lto)
        clang = os.environ.get("PRUV_CLANG") or "clang"
        extra = lto.bench_link_args(clang, built["ll"], REPO / "pruvc/runtime.c", rustc=gate.RUSTC)
    return rust_runner(gate, out, compiled=built["rs"], extra=extra), None


def max_rss_kb(command):
    process = subprocess.Popen([str(arg) for arg in command], stdout=subprocess.DEVNULL)
    _, status, usage = os.wait4(process.pid, 0)
    process.returncode = os.waitstatus_to_exitcode(status)
    assert process.returncode == 0, command
    return usage.ru_maxrss // 1024 if sys.platform == "darwin" else usage.ru_maxrss


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, help=f"tree holding the pinned sources and Valibot at {LAIR_COMMIT}")
    parser.add_argument("--make-lair-copy", type=Path, help="write that tree and exit")
    parser.add_argument("--only", choices=["cases", "mutants", "structure", "perf"])
    parser.add_argument("--hand-only", action="store_true", help="cases on the hand Rust only (rustc and Node)")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=250)
    args = parser.parse_args()
    if args.random < 0:
        parser.error("--random must be nonnegative")
    if args.hand_only and args.only != "cases":
        parser.error("--hand-only requires --only cases")
    if args.make_lair_copy:
        make_lair_copy(args.make_lair_copy)
        return 0

    failed = False
    if args.only in (None, "structure"):
        failed |= run_structure()
        if args.only == "structure":
            return int(failed)

    spec = importlib.util.spec_from_file_location("delegatein_support", HERE.parent / "supervisor/common.py")
    support = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(support)
    gate, _ = support.configure(WORK)

    def build(backend, tag=None, root=ROOT):
        runner, error = compile_backend(gate, backend, tag, root)
        if error and root == ROOT:
            raise RuntimeError(f"rs/{backend} compile/verify: {error}")
        return runner, error

    if args.only != "perf":
        copy = (args.lair_copy or make_lair_copy(WORK / "lair")).resolve()
        lines = oracle_lines(copy)
        fixed = list(fixed_cases())
        fixtures = [*cases(args.seed, args.random), *fixed]
        fixture = WORK / "cases.json"
        fixture.write_text(json.dumps(fixtures), encoding="ascii")
        judge_command = [os.environ.get("DELEGATEIN_NODE", "node"), "--disable-warning=ExperimentalWarning",
                         HERE / "judge.mjs", copy, lines, fixture]
        wire = WORK / "cases.txt"
        execute([*judge_command, "--wire", wire])

    def judge(label, runner):
        output = runner.parent / "answers.txt"
        with wire.open() as source, output.open("w") as sink:
            subprocess.run([str(runner)], stdin=source, stdout=sink, check=True, timeout=1800)
        result = json.loads(execute([*judge_command, output]))
        print(f"{label}: {len(fixtures)} cases ({len(fixed)} fixed), {result['differences']} unexplained differences",
              flush=True)
        if result["differences"] and not label.startswith("mutant "):
            print(json.dumps(result["examples"])[:1500], flush=True)
        return result["differences"]

    if args.only in (None, "cases"):
        failed |= bool(judge("hand", rust_runner(gate, WORK / "hand")))
        if not args.hand_only:
            for _, backend in support.PAIRS:
                failed |= bool(judge(f"rs/{backend}", build(backend)[0]))
    if args.only in (None, "mutants"):
        source = ROOT.read_text()
        for name, old, new in MUTANTS:
            root = WORK / "mutants" / name / "root.pruv"
            root.parent.mkdir(parents=True, exist_ok=True)
            root.write_text(mutated(source, name, old, new))
            runner, error = build("rust", f"mutant_{name}", root)
            if error:
                # only a verifier diagnostic counts; a compiler that did not run is not a kill
                first = error[0] if isinstance(error, list) and error else {}
                status = f"rejected ({first.get('code')})" if first.get("stage") == "verify" else f"BROKEN ({str(error)[:200]})"
            else:
                status = "detected by cases" if judge("mutant " + name, runner) else "SURVIVED"
            print(f"mutant {name}: {status}", flush=True)
            failed |= status == "SURVIVED" or status.startswith("BROKEN")
    if args.only == "perf":
        for _, backend in support.PAIRS:
            runner = build(backend)[0]
            print(f"smoke rs/{backend}", flush=True)
            print(execute([runner, "perf"]), end="", flush=True)
            for cell in ("task_ok_L", "role", "tiny_change", "direct"):
                rss = [max_rss_kb([runner, "mem", cell, side]) for side in ("hand", "pruv")]
                print(f"{cell}: max RSS KB hand {rss[0]} Pruv {rss[1]}", flush=True)
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
