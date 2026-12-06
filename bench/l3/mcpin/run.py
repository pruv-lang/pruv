"""Compare the MCP input readers with pinned Lair and run mutation and timing smoke lanes."""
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
LAIR = Path("/Users/spica4345/Projects/lair")
COMMIT = "8bd72631"
SOURCES = (
    "src/backend/inputs/mcp.ts",
    "src/backend/inputs/common.ts",
    "src/backend/requests/common.ts",
    "src/shared/contracts.ts",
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
    "reject upper limit": ("return is_int && v >= 1 && v <= 100;", "return is_int && v >= 1 && v < 100;"),
    "treat holes as missing entries": ("|| n > original_len {", "|| n != original_len {"),
    "give new sessions priority": ("if id_ok(session) { return verdict(1, 0); }",
                                    "if id_ok(session) && !engine_ok { return verdict(1, 0); }"),
    "drop null policy": ("+ kept(policy_type == 1, 256) + kept(policy_type == 2, 512));",
                         "+ kept(policy_type == 2, 512));"),
    "drop change flag": ("return verdict(1, kept(change == 1, 2));", "return verdict(1, 0);"),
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
    parser.add_argument("--lair-copy", type=Path, help=f"tree containing the pinned Lair sources at {COMMIT}")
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
                                   directory, harness(), "mcpin", flags)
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
