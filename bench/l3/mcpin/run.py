"""Compare the MCP input readers with pinned Lair and run mutation and timing smoke lanes."""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import random
import re
import statistics
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
LAIR = Path(os.environ.get("LAIR_REPO", Path.home() / "Projects/lair"))
LAIR_COMMIT = "dc75b4738"
SOURCES = (
    "src/backend/inputs/mcp.ts",
    "src/backend/inputs/common.ts",
    "src/backend/requests/common.ts",
    "src/shared/contracts.ts",
)
# The judged lines (path, first, last, sha256 of the lines joined by "\n"), in the order judge.mjs reads them:
# MCP_INPUTS and mcpImportKeysSchema (the whole mcp.ts), idSchema, engineSchema, modeSchema, plainObjectSchema,
# identifier, REQUEST_MODES, ENGINE_IDS.
RANGES = (
    ("src/backend/inputs/mcp.ts", 1, 136, "7b47e067f1a251d7c3617582b85c4731428dd8b489c701e2877fcbd092fc7c72"),
    ("src/backend/inputs/common.ts", 94, 94, "747c1421c69404edb154fe82145e8701b4dd90a66d1f16093124b66ab940cb71"),
    ("src/backend/inputs/common.ts", 100, 100, "29898e4fce2e917a6379da81cacb0ecc5e1fd11566c352090f701a73417059af"),
    ("src/backend/inputs/common.ts", 105, 105, "31385690e373f3e17a1b69dc027db2b8d7a50e9911c655e176e54d43a1c17951"),
    ("src/backend/inputs/common.ts", 113, 113, "97137e3e640ba28bc29533a39cb83e554845e7f14db46e72ee693a6f06cdbaf3"),
    ("src/backend/requests/common.ts", 71, 71, "183ae81f8d47c853975466302679e53398a8a480e5c5627408e88e64cdec1cc3"),
    ("src/shared/contracts.ts", 135, 135, "b09cfc061a043a3d0ae619eb4361f94ea74dcf3d0c861ff105a74f3eb9a54592"),
    ("src/shared/contracts.ts", 466, 466, "9c51e8a54c67ca399e6e5891cad0669ad2a768c08487cf99ededdde0fda36f42"),
)
ID = "abcdef00-1234-abcd-5678-0123456789ab"
BASES = (
    ("set-claude-user-mcp", dict(enabled=False)),
    ("set-codex-user-mcp", dict(enabled=True)),
    ("mcp-save", dict(server={"command": "cmd", "nested": [1, False]})),
    ("set-session-mcp", dict(sessionId=ID, serverId="s", off=False)),
    ("mcp-calls", dict(id="m", limit=1)),
    ("mcp-login-finish", dict(id="m", url="u")),
    ("mcp-oauth-port", dict(change=False)),
    ("mcp-delete", dict(id="m")),
    ("mcp-get", dict(id="m")),
    ("mcp-mentionable", dict(sessionId=ID)),
    ("mcp-mentionable", dict(engine="codex", mode="execute", projectId=ID)),
    ("mcp-test", dict(id="m")),
    ("mcp-login", dict(id="m", language="ko")),
    ("mcp-login-cancel", dict(id="m")),
    ("mcp-logout", dict(id="m")),
    ("issue-source-save", dict(source="linear")),
    ("issue-source-save", dict(source="jira", jiraKind="cloud", site="", email="")),
    ("issue-source-remove", dict(source="jira")),
    ("mcp-set-enabled", dict(id="m", enabled=False)),
    ("mcp-set-policy", dict(id="m", defaultPolicy="ask", tool="t", policy="allow")),
    ("mcp-import-scan", dict(projectId=ID)),
    ("mcp-import", dict(keys=["k"], projectId=ID)),
)
MUTANTS = {
    "shift identifier hyphen": ("if i == 8 || i == 13", "if i == 9 || i == 13"),
    "raise URL cap": ("return 8192;", "return 8193;"),
    "count astral as one unit": ("if c >= 240 { return 2; }", "if c >= 240 { return 1; }"),
    "reject upper limit": ("return integer && v >= 1 && v <= 100;", "return integer && v >= 1 && v < 100;"),
    "treat holes as missing entries": ("|| usize(n) > original_len {", "|| usize(n) != original_len {"),
    "give new sessions priority": ("if id_ok(session) { return Some(Mentionable::Session); }",
                                    "if id_ok(session) && len(engine) == 0 { return Some(Mentionable::Session); }"),
    "drop null policy": ("PolicyField::Null => { kept = KeptPolicy::Null; }", "PolicyField::Null => {}"),
    "drop change flag": ("BoolField::Bool => { return Some(PortRead::Change); }",
                         "BoolField::Bool => { return Some(PortRead::Keep); }"),
    "policy_alias": ('if string_eq(s, "allow") { return Some(McpPolicy::Allow); }',
                     'if string_eq(s, "allow") || string_eq(s, "allowed") { return Some(McpPolicy::Allow); }'),
    "engine_drop_last": ('if string_eq(s, "cursor") { return Some(Engine::Cursor); }', ""),
    "mode_null_ok": ("""    match mode {
        TextField::Absent => {}
        TextField::Other => { return None; }""", """    match mode {
        TextField::Absent => {}
        TextField::Other => {}"""),
    "site_needs_text": ("if !site_ok(s) { return None; }", "if len(s) == 0 || !site_ok(s) { return None; }"),
}


def run(command):
    result = subprocess.run(list(map(str, command)), capture_output=True, text=True, timeout=600)
    if result.returncode:
        raise RuntimeError(f"{command}: exit {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result.stdout


def cases(seed, random_count):
    malformed = (None, [], {}, 7, True, False, "", "\0", "\n", "😀", "한", "\ud800", "\udc00")
    limits = dict(id=64, serverId=64, url=8192, tool=128, site=300, email=320)
    choices = dict(
        limit=(-1, 0, 1, 2, 99, 100, 101, 0.5, 1.5, 99.5, 100.5, 1e30, -1e30),
        engine=("codex", "claude", "agy", "grok", "opencode", "kiro", "qwen", "gemini", "copilot", "cursor", "unknown"),
        mode=("research", "plan", "execute", "EXECUTE"),
        language=("en", "ko", "EN"),
        source=("linear", "jira", "JIRA"),
        jiraKind=("cloud", "datacenter", "server"),
        policy=("allow", "ask", "deny", "ALLOW", "allow\n"),
        defaultPolicy=("allow", "ask", "deny", "ASK"),
    )

    def lengths(n):
        for size in (n - 1, n, n + 1):
            yield "x" * size
            yield "한" * size
            yield "😀" * (size // 2) + "x" * (size % 2)

    def variants(key):
        yield from malformed
        yield from choices.get(key, ())
        if key in limits:
            yield from lengths(limits[key])
            yield from ("x\0y", "x\ny")
        if key in ("sessionId", "projectId"):
            yield from (ID, ID.upper(), ID[:-1], ID + "a", ID + "\n", ID.replace("-", "a", 1), "g" + ID[1:])
        if key == "keys":
            for n in (0, 1, 63, 64, 65):
                yield ["k"] * n
            for value in ("", "k", *lengths(1200), *malformed):
                yield [value]
            yield ["valid"] * 63 + [""]

    for kind, base in BASES:
        yield kind, base
        for key in base:
            missing = {k: v for k, v in base.items() if k != key}
            yield kind, missing
            yield kind, missing, key
            for sample in variants(key):
                yield kind, dict(base, **{key: sample})
    for kind in dict(BASES):
        yield kind, {}
        yield kind, []

    for value in ("NaN", "Infinity", "-Infinity"):
        yield "mcp-calls", dict(id="m", limit=value), "nonfinite"
    for session in (ID, "invalid", None):
        for mode in ("research", "invalid"):
            yield "mcp-mentionable", dict(sessionId=session, engine="codex", mode=mode, projectId=ID)
    for source in ("linear", "jira"):
        for jira in ("cloud", "invalid"):
            yield "issue-source-save", dict(source=source, jiraKind=jira, site="", email="email")
    for n in (0, 1, 2, 64, 65):
        yield "mcp-import", dict(length=n, entries=[]), "sparse"
        if n > 0:
            for key in ("k", "", None, "x" * 1201):
                yield "mcp-import", dict(length=n, entries=[[n - 1, key]], projectId=ID), "sparse"
    yield "mcp-import", {}, "undefined-key"
    yield "mcp-import", dict(keys=["k"], projectId="bad")
    yield "mcp-import", dict(keys=[False], projectId=ID)

    rng = random.Random(seed)
    for _ in range(random_count):
        kind, base = rng.choice(BASES)
        row = dict(base, extra=rng.choice(malformed))
        for key in rng.sample(list(base), rng.randrange(len(base) + 1)):
            if rng.randrange(4) == 0:
                row.pop(key)
            else:
                row[key] = rng.choice((*malformed, *choices.get(key, ()), base[key]))
        yield kind, row


def fixed_cases():
    """Inputs the random generator rarely makes (GAPS LMAPWXWY-T1)."""
    bases = dict((kind, base) for kind, base in BASES)
    jira = dict(source="jira", jiraKind="cloud", site="s", email="e")
    new_scope = dict(engine="codex", mode="execute", projectId=ID)
    text_fields = (
        ("mcp-get", bases["mcp-get"], "id"),
        ("set-session-mcp", bases["set-session-mcp"], "serverId"),
        ("set-session-mcp", bases["set-session-mcp"], "sessionId"),
        ("mcp-login-finish", bases["mcp-login-finish"], "url"),
        ("mcp-set-policy", bases["mcp-set-policy"], "tool"),
        ("mcp-set-policy", bases["mcp-set-policy"], "defaultPolicy"),
        ("mcp-set-policy", bases["mcp-set-policy"], "policy"),
        ("issue-source-save", jira, "site"),
        ("issue-source-save", jira, "email"),
        ("issue-source-save", jira, "source"),
        ("issue-source-save", jira, "jiraKind"),
        ("mcp-mentionable", new_scope, "engine"),
        ("mcp-mentionable", new_scope, "mode"),
        ("mcp-mentionable", new_scope, "projectId"),
        ("mcp-login", bases["mcp-login"], "language"),
        ("mcp-import-scan", bases["mcp-import-scan"], "projectId"),
    )
    for kind, base, key in text_fields:
        for code in range(32):
            yield kind, dict(base, **{key: chr(code)})
        yield kind, dict(base, **{key: ""})
    for code in range(32):
        yield "mcp-import", dict(keys=[chr(code)])
    yield "mcp-import", dict(keys=[""])
    for kind, base, key, cap in (
        ("mcp-login-finish", bases["mcp-login-finish"], "url", 8192),
        ("mcp-set-policy", bases["mcp-set-policy"], "tool", 128),
        ("issue-source-save", jira, "site", 300),
        ("issue-source-save", jira, "email", 320),
        ("mcp-get", bases["mcp-get"], "id", 64),
        ("set-session-mcp", bases["set-session-mcp"], "serverId", 64),
    ):
        for units in (cap, cap + 1):
            for text in ("a" * units, "é" * units, "前" * units, "😀" * (units // 2) + "a" * (units % 2)):
                yield kind, dict(base, **{key: text})
    for text in (ID[:35], ID, ID + "a", ID.upper()):
        yield "set-session-mcp", dict(bases["set-session-mcp"], sessionId=text)
        yield "mcp-mentionable", dict(sessionId=text)
        yield "mcp-import-scan", dict(projectId=text)
        yield "mcp-mentionable", dict(engine="codex", projectId=text)
    for limit in (0, 1, 100, 101, 1.5, -1, "5"):
        yield "mcp-calls", dict(id="m", limit=limit)
    yield "mcp-calls", dict(id="m", limit="NaN"), "nonfinite"
    for policy in (None, "allow", "ALLOW", "allowed", 1):
        yield "mcp-set-policy", dict(id="m", policy=policy)
        yield "mcp-set-policy", dict(id="m", defaultPolicy=policy)
    for kind, base, key in (
        ("mcp-oauth-port", {}, "change"),
        ("set-claude-user-mcp", {}, "enabled"),
        ("set-codex-user-mcp", {}, "enabled"),
        ("mcp-set-enabled", dict(id="m"), "enabled"),
        ("set-session-mcp", dict(sessionId=ID, serverId="s"), "off"),
    ):
        yield kind, base
        for value in (True, False, "true", 1):
            yield kind, dict(base, **{key: value})
    for engine in ("codex", "claude", "agy", "grok", "opencode", "kiro", "qwen", "gemini", "copilot", "cursor"):
        yield "mcp-mentionable", dict(engine=engine)
    for mode in ("research", "plan", "execute", None):
        yield "mcp-mentionable", dict(engine="codex", mode=mode)
    for language in ("ko", "en", "jp"):
        yield "mcp-login", dict(id="m", language=language)
    for n in (0, 1, 64, 65):
        yield "mcp-import", dict(keys=["k"] * n)
        yield "mcp-import", dict(length=n, entries=[]), "sparse"
    for units in (1200, 1201):
        for text in ("a" * units, "é" * units, "前" * units, "😀" * (units // 2) + "a" * (units % 2)):
            yield "mcp-import", dict(keys=[text])


def lair_copy(work, args):
    """The pinned sources: `--lair-copy DIR`, else `git show` from LAIR_REPO; every judged range is checked."""
    lair = args.lair_copy
    if lair is None:
        lair = work / "lair"
        for source in SOURCES:
            target = lair / source
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(run(["git", "-C", LAIR, "show", f"{LAIR_COMMIT}:{source}"]), encoding="utf-8")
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
    hand, root = shape(HERE / "hand/mcpin.rs"), shape(HERE / "root.pruv")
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
    os.environ["MCPIN_RANGES"] = json.dumps([r[:3] for r in RANGES])
    fixed = list(fixed_cases())
    fixtures = list(cases(args.seed, args.random)) + fixed
    print(f"cases: {len(fixtures)} ({len(fixed)} fixed)", flush=True)
    fixture = work / "cases.json"
    fixture.write_text(json.dumps(fixtures), encoding="ascii")
    wire = work / "cases.txt"
    judge = [os.getenv("NODE", "node"), HERE / "judge.mjs", lair, fixture]
    run([*judge, "--wire", wire])
    return judge, wire, len(fixtures)


def harness():
    return (HERE / "harness.rs").read_text().replace(
        '"hand/mcpin.rs"', json.dumps(str(HERE / "hand/mcpin.rs"), ensure_ascii=False)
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
                               harness(), "mcpin", ["--manifest", str(manifest)])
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
    parser.add_argument("--lair-copy", type=Path, help=f"tree containing the pinned Lair sources at {LAIR_COMMIT}")
    parser.add_argument("--only", choices=("cases", "mutants", "perf", "structure"))
    parser.add_argument("--hand-only", action="store_true", help="use rustc and Node only")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=250)
    parser.add_argument("--rounds", type=int, default=7)
    args = parser.parse_args()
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
                                   directory, harness(), "mcpin", flags)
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
