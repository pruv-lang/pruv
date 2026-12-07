#!/usr/bin/env python3
"""Differential cases, judge-killed mutants and performance smoke for LMAP-SF."""
import argparse
from itertools import product
import json
import os
from pathlib import Path
from random import Random
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto

KINDS = ("tool", "link", "copy", "move", "user-move", "user-copy")
TOOLS = (None, "cursor", "windsurf", "devin", "gemini", "copilot", "aider", "cline", "roo")
ENGINES = (None, "claude", "codex")
ACTIONS = (None, "create", "append", "link-create", "link-append", "replace-link", "strip")
APPLIED = ("created", "inserted", "updated", "removed", "same", "drift", "skipped", "none")
BACKENDS = ("rust", "llvm")
CELLS = ("toggle", "choice", "name_of", "section_of", "rule_code")
CODES = (
    ("too-large", "TooLarge"),
    ("not-utf8", "NotUtf8"),
    ("unreadable", "Unreadable"),
    ("sensitive", "Sensitive"),
    ("target-broken", "TargetBroken"),
    ("target-outside", "TargetOutside"),
    ("target-other-tool", "TargetOtherTool"),
    ("target-unwritable", "TargetUnwritable"),
    ("target-too-large", "TargetTooLarge"),
    ("marker", "Marker"),
    ("common-too-large", "CommonTooLarge"),
    ("off", "Off"),
    ("rule-stale", "RuleStale"),
    ("common-not-applied", "CommonNotApplied"),
    ("write-failed", "WriteFailed"),
    ("conflict", "Conflict"),
)
TOOL_NAMES = (
    ("Cursor", "Cursor"),
    ("Windsurf", "Windsurf"),
    ("Devin", "Devin"),
    ("Gemini", "Gemini CLI"),
    ("Copilot", "GitHub Copilot"),
    ("Aider", "Aider"),
    ("Cline", "Cline"),
    ("Roo", "Roo Code"),
)


def cand(key, kind="tool", group=None, engine=None, tool=None, display=""):
    return dict(key=key, kind=kind, group=group, sourceEngine=engine, tool=tool, display=display)


def target(engine, path, consented=False):
    return dict(engine=engine, path=path, consented=consented)


def boundaries():
    for kind, condition in product(KINDS, ("always", "glob", "off")):
        yield ["section_of", dict(kind=kind, condition=condition)]
    for kind in KINDS:
        yield ["is_user", dict(kind=kind)]
    for action, lines in product(ACTIONS, (None, 0, 1, 99)):
        row = dict(action=action) if action is not None else {}
        if lines is not None:
            row["lines"] = lines
        yield ["action_text", row]
    for action in APPLIED:
        yield ["applied_line", dict(action=action)]
    for code in (None, "", "bad", "OFF", "not-utf8 ", "경고", *(code for code, _ in CODES)):
        yield ["rule_code", {} if code is None else dict(code=code)]
    for tool, display in product(TOOLS, ("", "a:b", "📁 한글", " · ", "\t\n\0")):
        yield ["title_of", dict(display=display, **({"tool": tool} if tool else {}))]
    for key in ("", ":", "::", ":::", "a", "a:b", "a::", ":a:", "a:b:c", "a:📁:한글:c", "\0:a:b\n"):
        yield ["name_of", dict(candidates=[], key=key)]

    rows = [
        cand("a", "user-move", "same", "claude", display="한글"),
        cand("b", "user-copy", "same", "codex", "cursor", "규칙"),
        cand("c", "user-move", "other", "codex"),
        cand("d", "tool", ""),
        cand("e", "copy", ""),
        cand("f", "user-move"),
    ]
    files = [
        target("codex", "/codex"), target("claude", "/claude"),
        target("claude", "/allowed", True), target("other", "/other"),
        target("codex", "/allowed-codex", True), target("claude", "/claude"),
    ]
    for row in rows:
        yield ["name_of", dict(candidates=rows, key=row["key"])]
    for picked, key, on, busy in product(
        ([], ["c", "a", "d"], ["b", "c", "a"], ["d", "e"], ["c", "stale"]),
        ("a", "b", "d", "e", "unknown"), (False, True), (False, True),
    ):
        yield ["toggle", dict(candidates=rows, picked=picked, key=key, on=on, busy=busy)]
    # Delete a middle key and feed that ordered selection back when it is re-added.
    yield ["toggle", dict(candidates=rows, picked=["c", "a", "d"], key="a", on=False)]
    yield ["toggle", dict(candidates=rows, picked=["c", "d"], key="a", on=True)]
    for picked, busy, claude, codex in product(
        ([], ["stale"], ["a"], ["b"], ["c"], ["d"], ["f"], ["b", "c"], ["a", "c"]),
        (False, True), (False, True), (False, True),
    ):
        yield ["choice", dict(candidates=rows, targets=files, picked=picked, busy=busy,
                              extraClaude=claude, extraCodex=codex)]


def fixture(rng, size):
    rows = []
    while len(rows) < size:
        group = f"group:{len(rows)}"
        for _ in range(rng.randint(2, 5)):
            if len(rows) == size:
                break
            index = len(rows)
            rows.append(cand(f"kind:경로:{index}:stamp", rng.choice(KINDS), group,
                             rng.choice(ENGINES), rng.choice(TOOLS), f"rule {index}"))
    keys = [row["key"] for row in rows]
    picked = rng.sample(keys, rng.randrange(min(size, 200) + 1))
    key = rng.choice(keys) if keys else "kind:missing:stamp"
    files = [target(rng.choice(("claude", "codex", "other")), f"/path:{i}", bool(rng.randrange(2)))
             for i in range(rng.randrange(21))]
    return dict(candidates=rows, picked=picked, key=key, on=True, busy=False, targets=files,
                extraClaude=bool(rng.randrange(2)), extraCodex=bool(rng.randrange(2)))


def cases():
    yield from boundaries()
    rng = Random(0xba0065e5)
    for size in range(401):
        row = fixture(rng, size)
        row["busy"] = rng.random() < 0.2
        row["on"] = bool(rng.randrange(2))
        yield ["toggle", row]
        yield ["choice", row]
    row = fixture(rng, 400)
    row["picked"] = [candidate["key"] for candidate in row["candidates"][:200]]
    yield ["toggle", row]
    yield ["choice", row]
    for size in range(41):
        row = fixture(rng, size)
        yield ["name_of", row]
        yield ["name_of", dict(row, key=f"kind:missing:📁:{size}:stamp")]


def perf_rows(cell):
    if cell in ("toggle", "choice", "name_of"):
        rng = Random(9125)
        return [[cell, fixture(rng, size)] for size in range(41 if cell == "name_of" else 401)]
    return [row for row in boundaries() if row[0] == cell]


def replace(source, old, new, expected=1):
    if source.count(old) != expected:
        raise ValueError(f"stale mutation ({expected} occurrence(s) expected): {old}")
    return source.replace(old, new)


def mutants(source):
    for code, variant in CODES:
        old = f'if string_eq(code, "{code}") {{ return Some(RuleCode::{variant}); }}'
        yield f"code_{code}", replace(source, old, f'if string_eq(code, "{code}") {{ return None; }}')
    for variant, label in TOOL_NAMES:
        old = f'RuleTool::{variant} => {{ return "{label}"; }}'
        yield f"title_{variant}", replace(source, old, f'RuleTool::{variant} => {{ return ""; }}')
    for action in ("Create", "LinkCreate", "LinkAppend", "ReplaceLink", "Strip"):
        old = f'Action::{action} => {{ return ActionText::{action}; }}'
        yield f"action_{action}", replace(source, old, f'Action::{action} => {{ return ActionText::Unset; }}')
    swaps = (
        ("append_count_inverted", "if !has_lines { return ActionText::AppendPlain;",
         "if has_lines { return ActionText::AppendPlain;"),
        ("toggle_keep_group", "return conflicts(cands, chosen, cand.group, old);", "return false;"),
        ("toggle_remove_on", "if !on { return is_key; }", "if on { return is_key; }"),
        ("toggle_forget_add", "&& on && !kept_key {", "&& on && kept_key {"),
        ("toggle_empty_group", "if len(group) == 0 { return false; }", "if len(group) != 0 { return false; }"),
        ("toggle_repick_moves", "kept_key = kept_key || is_key;", "kept_key = false;"),
        ("choice_force_copy", "if cand.kind == CandKind::UserMove {", "if cand.kind == CandKind::UserCopy {"),
        ("choice_force_wrong_engine", "claude_forced || cand.source_engine == Engine::Claude",
         "claude_forced || cand.source_engine == Engine::Codex"),
        ("choice_include_consented", "if !target.consented &&", "if target.consented &&"),
        ("choice_ignore_users", "if any_user {", "if !any_user {"),
        ("choice_first_write_wrong_engine", "(codex_checked && target.engine == Engine::Codex)",
         "(codex_checked && target.engine == Engine::Claude)"),
        ("name_ignore_match", "return title_of(cand.tool, cand.display);", "return string_from(key);"),
        ("name_keep_stamp", "let hi: usize = end - 1;", "let hi: usize = n;"),
    )
    for name, old, new in swaps:
        yield name, replace(source, old, new)


def run(args, *, payload=None, check=True):
    result = subprocess.run(list(map(str, args)), input=payload, text=True, encoding="utf-8", capture_output=True)
    if check and result.returncode:
        raise RuntimeError(f"{args[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def judge(*args, **kwargs):
    return run(["node", HERE / "judge.mjs", *args], **kwargs)


def build(backend, folder, source=None):
    folder.mkdir()
    root = HERE / "root.pruv"
    if source is not None:
        root = folder / "root.pruv"
        root.write_text(source, encoding="utf-8")
        shutil.copyfile(HERE / "pruv.json", root.with_name("pruv.json"))
    compiler = os.environ.get("PRUVC_RS") or REPO / "pruvc-rs/target/release/pruvc"
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    clang = os.environ.get("CLANG", "clang")
    binding = folder / "solution.rs"
    ir = folder / "solution.ll"
    command = [compiler, root, "--manifest", root.with_name("pruv.json"), "--backend", backend]
    if backend == "llvm":
        command.extend(["--emit", "ll", "-o", ir, "--rust-bindings", binding])
    else:
        command.extend(["--emit", "rs", "-o", binding])
    run(command)

    extra = []
    cfg = []
    if backend == "llvm":
        plan = llvm_lto.plan(rustc, clang)
        mode = f"ThinLTO ({plan['clang']})" if "clang" in plan else f"objects ({plan['reason']})"
        print(f"rs/llvm link: {mode}", flush=True)
        extra = llvm_lto.bench_link_args(clang, ir, REPO / "pruvc/runtime.c", rustc=rustc)
        cfg = ["--cfg", "pruv_llvm"]

    main = folder / "main.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                    .replace("@SOL@", str(binding))
                    .replace("@HAND@", str(HERE / "hand/migrules.rs")), encoding="utf-8")
    executable = folder / "runner"
    run([rustc, "--edition=2021", "-O", *cfg, main, "-o", executable, *extra])
    return executable


def differential(mode, scratch, copy):
    inputs = scratch / "inputs.json"
    corpus = list(cases())
    inputs.write_text(json.dumps(corpus), encoding="utf-8")
    oracle = scratch / "oracle.json"
    oracle.write_text(judge("oracle", HERE / "lair-lines.json", copy, inputs).stdout, encoding="utf-8")
    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    failed = False
    for backend in BACKENDS:
        baseline = build(backend, scratch / backend)
        result = json.loads(judge("compare", oracle, baseline).stdout)
        print(f"rs/{backend}: {len(corpus)} cases, {result}", flush=True)
        if result["hand"] or result["pruv"]:
            failed = True
            continue
        if mode == "mutants":
            killed = total = 0
            for name, changed in mutants(source):
                total += 1
                try:
                    runner = build(backend, scratch / f"{backend}-{name}", changed)
                    result = json.loads(judge("compare", oracle, runner).stdout)
                    dead = result["pruv"] > 0 and result["hand"] == 0
                    status = f"killed by {result['pruv']} cases" if dead else f"unexpected result {result}"
                    killed += dead
                except (RuntimeError, OSError) as error:
                    status = f"build/runner error (uncounted): {error}"
                print(f"rs/{backend} {name}: {status}", flush=True)
            assert total >= 30
            print(f"rs/{backend}: {killed}/{total} judge kills", flush=True)
            failed |= killed != total
    return int(failed)


def smoke(runner, cell, lane, rounds, payload, rss):
    command = [runner, "perf", cell, lane, rounds]
    if rss:
        command = ["/usr/bin/time", "-v", *command]
    result = run(command, payload=payload)
    ns = int(result.stdout)
    resident = None
    if rss:
        resident = next(int(line.split()[-1]) for line in result.stderr.splitlines()
                        if "Maximum resident set size" in line)
    print(f"{cell} {lane}: {ns} ns median per sweep"
          + (f", max RSS={resident} KiB" if resident is not None else ""), flush=True)
    return ns, resident


def perf(args, scratch):
    for backend in (args.backend,) if args.backend else BACKENDS:
        runner = build(backend, scratch / backend)
        print(f"rs/{backend}, {args.rounds} rounds", flush=True)
        for cell in (args.cell,) if args.cell else CELLS:
            data = scratch / "perf.json"
            data.write_text(json.dumps(perf_rows(cell)), encoding="utf-8")
            payload = judge("pack", data).stdout
            lanes = (args.lane,) if args.lane else ("hand", "pruv")
            measurements = [smoke(runner, cell, lane, args.rounds, payload, args.rss) for lane in lanes]
            if len(measurements) == 2:
                (hand_ns, hand_rss), (port_ns, port_rss) = measurements
                gate = "off-gate" if backend == "llvm" and cell in ("toggle", "choice", "name_of") else "smoke"
                print(f"{backend}/{cell} {gate}: time {port_ns / max(hand_ns, 1):.2f}x"
                      + (f", RSS {port_rss / max(hand_rss, 1):.2f}x" if args.rss else ""), flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("cases", "mutants", "perf"))
    parser.add_argument("--lair-copy", type=Path, default=REPO / ".sub/sf")
    parser.add_argument("--rounds", type=int, default=7)
    parser.add_argument("--rss", action="store_true")
    parser.add_argument("--backend", choices=BACKENDS)
    parser.add_argument("--cell", choices=CELLS)
    parser.add_argument("--lane", choices=("hand", "pruv"))
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    if args.mode != "perf" and any((args.rss, args.backend, args.cell, args.lane)):
        parser.error("--rss, --backend, --cell and --lane select perf runs")
    if args.rss and not sys.platform.startswith("linux"):
        parser.error("--rss requires Linux /usr/bin/time -v")
    with tempfile.TemporaryDirectory(prefix=".migrules-", dir=HERE) as temp:
        scratch = Path(temp)
        os.environ["TMPDIR"] = temp
        os.environ["LC_ALL"] = "C"
        tempfile.tempdir = temp
        if args.mode == "perf":
            perf(args, scratch)
            return 0
        return differential(args.mode, scratch, args.lair_copy)


if __name__ == "__main__":
    sys.exit(main())
