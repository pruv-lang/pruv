#!/usr/bin/env python3
"""Differential cases, judge-killed mutants and performance smoke for LMAP-SE."""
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

KINDS = ("project", "thread", "mcp", "rule-file", "common-rule", "memory")
STATES = ("planned", "done")
OUTCOMES = (None, "imported", "already", "needs_action", "failed", "skipped")
UNDO_MARKS = (None, "undone", "skipped")
RUN_STATES = ("running", "done", "failed", "cancelled", "undone")
RUN_KINDS = ("work", "mcp", "rules", "memory")
BACKENDS = ("rust", "llvm")
CELLS = ("result_plan", "target_of", "card_of", "need_reason", "fail_reason")
CODE_TABLES = {
    "undo_reason": (
        ("gone", "Gone"),
        ("running", "Running"),
        ("thread-requests", "ThreadRequests"),
        ("thread-draft", "ThreadDraft"),
        ("thread-attachments", "ThreadAttachments"),
        ("thread-changed", "ThreadChanged"),
        ("thread-linked", "ThreadLinked"),
        ("project-existed", "ProjectExisted"),
        ("project-chats", "ProjectChats"),
        ("project-sources", "ProjectSources"),
        ("project-folders", "ProjectFolders"),
        ("project-rules", "ProjectRules"),
        ("project-changed", "ProjectChanged"),
        ("project-linked", "ProjectLinked"),
        ("mcp-applied", "McpApplied"),
        ("mcp-called", "McpCalled"),
        ("mcp-changed", "McpChanged"),
        ("rule-changed", "RuleChanged"),
        ("common-changed", "CommonChanged"),
        ("memory-changed", "MemoryChanged"),
    ),
    "need_reason": (
        ("engine-missing", "EngineMissing"),
        ("folder-broad", "FolderBroad"),
        ("folder-outside", "FolderOutside"),
        ("project-limit", "ProjectLimit"),
        ("no-workspace", "NoWorkspace"),
        ("codex-unsupported", "CodexUnsupported"),
        ("mcp-secret-failed", "McpSecretFailed"),
    ),
    "fail_reason": (
        ("folder-missing", "FolderMissing"),
        ("folder-refused", "FolderRefused"),
        ("not-found", "NotFound"),
        ("read-failed", "ReadFailed"),
        ("timeout", "Timeout"),
        ("grok-exists", "GrokExists"),
        ("grok-load-failed", "GrokLoadFailed"),
        ("busy", "Busy"),
        ("open-failed", "OpenFailed"),
        ("interrupted", "Interrupted"),
        ("cancelled", "Cancelled"),
        ("mcp-not-found", "McpNotFound"),
        ("mcp-limit", "McpLimit"),
        ("mcp-overlap", "McpOverlap"),
        ("mcp-invalid", "McpInvalid"),
        ("mcp-refused", "McpRefused"),
        ("mcp-secret-failed", "McpSecretFailed"),
    ),
    "refused_reason": (
        ("gone", "Gone"),
        ("running", "Running"),
        ("busy", "Busy"),
        ("nothing", "Nothing"),
    ),
}


def item(kind, state="done", outcome=None, omitted=False, undo=None, copy=False):
    return dict(kind=kind, state=state, outcome=outcome, omittedBefore=omitted, undo=undo, copyLeft=copy)


def summary(state="done", kind="work", folders=0, undone=0, undoable=0):
    return dict(state=state, kind=kind, folders=folders, counts=dict(undone=undone, undoable=undoable))


def in_map_order(rows, seqs=None):
    if seqs is None:
        seqs = range(1, 3 * len(rows) + 1, 3)
    return [dict(row, seq=seq) for row, seq in zip(rows, seqs)]


def random_items(rng, size):
    rows = [
        item(rng.choice(KINDS), rng.choice(STATES), rng.choice(OUTCOMES),
             rng.random() < 0.3, rng.choice(UNDO_MARKS), rng.random() < 0.2)
        for _ in range(size)
    ]
    rows = in_map_order(rows)
    rng.shuffle(rows)
    return rows


def random_path(rng, size):
    # Each chosen character occupies one UTF-8 byte.
    return "".join(rng.choices("abcXYZ./\\", k=size))


def reason_tables():
    for name, table in CODE_TABLES.items():
        codes = [key for key, _ in table] + ["", "unknown", "missing-code", " GONE ", "잘못된 코드"]
        if name in ("need_reason", "fail_reason"):
            for kind, code, rule, memory in product(KINDS, codes, (False, True), (False, True)):
                yield [name, dict(kind=kind, code=code, knownRule=rule, knownMemory=memory)]
        else:
            for code in codes:
                yield [name, code]


def boundaries():
    paths = ("", "/", "\\", "\\\\", "/\\/\\", "a", "a/b/", "C:\\x\\y", "g//h\\\\",
             "/한글/📁\\\\", "a/./", "a/../", "a/ \t\n", "a/\0", "0123456789/" + "x" * 249)
    yield from (["base_name", path] for path in paths)
    for kind, title, display, origin in product(
        KINDS, (None, "", "제목", "migrate.run.commonName"),
        (None, "", "규칙"), (None, "", "출처"),
    ):
        yield ["target_of", dict(kind=kind, folder="a\\끝/", title=title, display=display, origin=origin)]
    for state, outcome in product(STATES, OUTCOMES):
        yield ["card_of", dict(state=state, outcome=outcome)]
    yield from reason_tables()
    yield ["done_folders", []]
    for kind, state, outcome in product(KINDS, STATES, OUTCOMES):
        yield ["done_folders", in_map_order([item(kind, state, outcome)])]

    # Index 0 is copy-only, 1 belongs to both lists, and 2 is skip-only.
    # A planned project still contributes to moved; a done thread never does.
    mixed = in_map_order([
        item("thread", outcome="imported", undo="undone", copy=True),
        item("project", "planned", "imported", True, "skipped", True),
        item("memory", outcome="needs_action", undo="skipped"),
        item("project", outcome="already"),
        item("project", outcome="failed", omitted=True),
        item("common-rule", outcome="skipped"),
        item("project", outcome=None),
    ])
    yield ["done_folders", mixed]
    for state, kind, undone, undoable, folders in product(RUN_STATES, RUN_KINDS, (0, 3), (0, 7), (0, 1, 2, 3)):
        yield ["result_plan", summary(state, kind, folders, undone, undoable), mixed]
    for rows in ([], mixed, [mixed[0]], in_map_order([item("thread", copy=True)])):
        yield ["result_plan", dict(state="done", kind="work", folders=1), rows]
    # Distinct cards and undo flags expose both card and undo ordering.
    yield ["result_plan", summary(), in_map_order([
        item("thread", outcome="imported", undo="skipped"),
        item("project", outcome="failed", copy=True),
        item("memory", outcome="needs_action", undo="skipped", copy=True),
    ], [4294967295, 0, 2147483648])]
    yield ["result_plan", summary(folders=4294967295, undone=4294967295, undoable=4294967295), []]


def cases():
    yield from boundaries()
    rng = Random(0xba0065e5)
    for size in range(401):
        rows = random_items(rng, size)
        run = summary(rng.choice(RUN_STATES), rng.choice(RUN_KINDS), rng.randrange(401),
                      rng.randrange(8), rng.randrange(8))
        yield ["result_plan", run, rows]
    for _ in range(199):
        rows = random_items(rng, rng.randrange(401))
        yield ["result_plan", summary(folders=rng.randrange(401)), rows]
    for _ in range(400):
        path = random_path(rng, rng.randrange(261))
        yield ["base_name", path]
        yield ["target_of", dict(kind=rng.choice(KINDS), folder=path, title=rng.choice(("", "제목")),
                                 display=rng.choice(("", "규칙")), origin=rng.choice(("", "출처")))]
    for _ in range(200):
        yield ["done_folders", random_items(rng, rng.randrange(51))]
        reason = rng.choice(("need_reason", "fail_reason"))
        yield [reason, dict(kind=rng.choice(KINDS), code=rng.choice(CODE_TABLES[reason])[0],
                            knownRule=bool(rng.randrange(2)), knownMemory=bool(rng.randrange(2)))]


def perf_rows(cell):
    rng = Random(9125)
    if cell == "result_plan":
        return [[cell, summary(folders=size // 2, undoable=3), random_items(rng, size)]
                for size in range(401)]
    if cell == "target_of":
        return [[cell, dict(kind=KINDS[size % len(KINDS)], folder=random_path(rng, size),
                            title="title" if size % 4 == 0 else "",
                            display="display" if size % 5 == 0 else "",
                            origin="origin" if size % 3 == 0 else "")] for size in range(261)]
    if cell == "card_of":
        return [[cell, dict(state=state, outcome=outcome)]
                for state, outcome in product(STATES, OUTCOMES)]
    return [
        [cell, dict(kind=kind, code=code, knownRule=rule, knownMemory=memory)]
        for kind, code, rule, memory in (
            ("project", CODE_TABLES[cell][0][0], False, False),
            ("thread", CODE_TABLES[cell][-1][0], False, False),
            ("rule-file", "unknown", True, False),
            ("memory", "unknown", False, True),
            ("project", "unknown", True, True),
        )
    ]


def replace(source, old, new, expected=1):
    if source.count(old) != expected:
        raise ValueError(f"stale mutation ({expected} occurrence(s) expected): {old}")
    return source.replace(old, new)


def mutants(source):
    # Changes at code-dispatch leaves affect translation choice only.
    types = dict(undo_reason="UndoReason", refused_reason="Refused", need_reason="NeedReason", fail_reason="FailReason")
    for function, table in CODE_TABLES.items():
        ty = types[function]
        for code, variant in table:
            yield f"{function}_{code}", replace(source, f'if string_eq(code, "{code}") {{ return {ty}::{variant}; }}',
                                                f'if string_eq(code, "{code}") {{ return {ty}::Unknown; }}')
    swaps = [
        ("seq_sort_missing", "  vec_sort_by_key::<RunItem>(inout sorted, seq_key);\n", ""),
        ("seq_sort_descending", "return i64(item.seq);", "return -i64(item.seq);"),
        ("base_slash_missing", "byte == 47 || byte == 92", "byte == 92"),
        ("base_backslash_missing", "byte == 47 || byte == 92", "byte == 47"),
        ("target_origin_ignored", "return Target::Text(move origin);", "return Target::MemoryFallback;"),
        ("target_display_ignored", "if len(facts.display) != 0", "if len(facts.display) == 0"),
        ("target_project_title", "facts.kind != ItemKind::Project && len(facts.title) != 0", "len(facts.title) != 0"),
        ("target_common_marker_missing", "return Target::CommonMarker;", "return Target::Text(base_name(facts.folder));"),
        ("card_needs_action_fail", "Outcome::NeedsAction => { return Some(Card::Need); }",
         "Outcome::NeedsAction => { return Some(Card::Fail); }"),
        ("moved_excludes_already", "item.outcome == Some(Outcome::Imported) || item.outcome == Some(Outcome::Already)",
         "item.outcome == Some(Outcome::Imported)"),
        ("moved_includes_nonproject", "item.kind == ItemKind::Project && (item.outcome",
         "(item.outcome"),
        ("moved_requires_done", "item.kind == ItemKind::Project && (item.outcome",
         "item.state == ItemState::Done && item.kind == ItemKind::Project && (item.outcome"),
        ("undo_order_reversed", "  return ResultPlan {", "  vec_reverse::<Placed>(inout undo_list);\n  return ResultPlan {"),
        ("undo_list_card_fail", "card: Card::UndoList, index: u32(", "card: Card::Fail, index: u32("),
    ]
    for name, old, new in swaps:
        yield name, replace(source, old, new, 2 if name == "undo_list_card_fail" else 1)

    # Update the counting predicate and its proof occurrences together. The oracle
    # still expects omittedBefore, independent of the mutant's interpretation.
    omitted = replace(source, "items[k].omitted_before", "items[k].copy_left", 2)
    yield "omitted_counts_copies", replace(omitted, "if item.omitted_before", "if item.copy_left")

    heading = [line for line in source.splitlines() if "if " in line and "return Heading {" in line]
    for left, right in ((0, 1), (1, 2), (1, 3), (2, 4), (3, 5), (3, 6), (4, 7), (5, 7), (6, 7)):
        a, b = heading[left], heading[right]
        swapped = replace(replace(replace(source, a, "@SWAP@"), b, a), "@SWAP@", b)
        yield f"heading_swap_{left}_{right}", swapped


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
                    .replace("@HAND@", str(HERE / "hand/migrunview.rs")), encoding="utf-8")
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
    ns, checksum = map(int, result.stdout.split())
    resident = None
    if rss:
        resident = next(int(line.split()[-1]) for line in result.stderr.splitlines()
                        if "Maximum resident set size" in line)
    print(f"{cell} {lane}: {ns} ns median, checksum={checksum}"
          + (f", max RSS={resident} KiB" if resident is not None else ""), flush=True)
    return checksum


def perf(args, scratch):
    for backend in (args.backend,) if args.backend else BACKENDS:
        runner = build(backend, scratch / backend)
        print(f"rs/{backend}, {args.rounds} rounds", flush=True)
        for cell in (args.cell,) if args.cell else CELLS:
            data = scratch / "perf.json"
            data.write_text(json.dumps(perf_rows(cell)), encoding="utf-8")
            payload = judge("pack", data).stdout
            lanes = (args.lane,) if args.lane else ("hand", "pruv")
            checks = [smoke(runner, cell, lane, args.rounds, payload, args.rss) for lane in lanes]
            if len(set(checks)) != 1:
                raise RuntimeError(f"checksum mismatch for {backend}/{cell}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("mode", nargs="?", choices=("cases", "mutants", "perf"))
    parser.add_argument("--lair-copy", type=Path, default=REPO / ".sub/se")
    parser.add_argument("--rounds", type=int, default=7)
    parser.add_argument("--rss", action="store_true")
    parser.add_argument("--backend", choices=BACKENDS)
    parser.add_argument("--cell", choices=CELLS)
    parser.add_argument("--lane", choices=("hand", "pruv"))
    args = parser.parse_args()
    if (args.mode is None) == (args.only is None):
        parser.error("Choose one mode as a positional argument or with --only.")
    args.mode = args.only or args.mode
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    if args.mode != "perf" and any((args.rss, args.backend, args.cell, args.lane)):
        parser.error("--rss, --backend, --cell and --lane select perf runs")
    if args.rss and not sys.platform.startswith("linux"):
        parser.error("--rss requires Linux /usr/bin/time -v")
    with tempfile.TemporaryDirectory(prefix=".migrunview-", dir=HERE) as temp:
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
