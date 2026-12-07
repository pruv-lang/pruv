#!/usr/bin/env python3
"""Differential cases, judge-killed mutants and performance smoke for LMAP-SG."""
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

BACKENDS = ("rust", "llvm")
CELLS = ("bar", "apply_items", "snippet", "effective", "origin_text", "memory_code")
TABLES = {
  "memory_tool_name": [
    [
      "claude",
      "Claude Code"
    ],
    [
      "codex",
      "Codex"
    ],
    [
      "qwen",
      "Qwen Code"
    ],
    [
      "gemini",
      "Gemini CLI"
    ],
    [
      "grok",
      "Grok"
    ],
    [
      "windsurf",
      "Windsurf"
    ]
  ],
  "memory_app_name": [
    [
      "chatgpt",
      "ChatGPT"
    ],
    [
      "claude",
      "Claude"
    ],
    [
      "gemini",
      "Gemini"
    ],
    [
      "copilot",
      "Copilot"
    ],
    [
      "perplexity",
      "Perplexity"
    ],
    [
      "other",
      "migrate.mem.app.other"
    ]
  ],
  "memory_code": [
    [
      "memory-stale",
      "MemoryStale"
    ],
    [
      "sensitive",
      "Sensitive"
    ],
    [
      "limit",
      "Limit"
    ],
    [
      "too-long",
      "TooLong"
    ],
    [
      "empty",
      "Empty"
    ],
    [
      "project-unregistered",
      "ProjectUnregistered"
    ],
    [
      "write-failed",
      "WriteFailed"
    ]
  ]
}
GLOBAL = dict(scope="global", used=0)


def project(project_id, used=0):
    return dict(scope="project", projectId=project_id, used=used)


def row(key="a", scope_key="global", text="original", draft="", chars=8,
        state="ready", editing=False, sensitive=False):
    return dict(key=key, scopeKey=scope_key, text=text, draft=draft, chars=chars,
                state=state, editing=editing, sensitive=sensitive)


def batch(rows, picked, scopes=(), scope_max=2000, item_max=500, busy=False):
    return dict(rows=rows, picked=picked, scopes=scopes, scopeMax=scope_max, itemMax=item_max, busy=busy)


def row_case(entry, facts, maximum=500):
    return [entry, dict(row=facts, itemMax=maximum)]


def tables():
    for name, entries in TABLES.items():
        for value in [key for key, _ in entries] + ["", "unknown", "한글"]:
            yield [name, value]
    yield ["memory_code", None]


def origins():
    for tool, app, display, section in product(
        (None, "", "claude", "unknown"), (None, "", "other", "chatgpt"),
        (None, "", "경로"), (None, "", "제목"),
    ):
        yield ["origin_text", dict(tool=tool, app=app, display=display, section=section)]


def boundaries():
    yield from tables()
    yield from origins()
    yield ["origin_text", {"tool": "__proto__"}, "prototype-name"]
    yield [*row_case("effective", row(draft="\u00a0", editing=True)), "unicode-trim"]
    for text, maximum in product(("", "a", "📁", "📁📁", "a📁끝", "e\u0301", "a\0b", "끝" * 80), (0, 1, 2, 3, 80)):
        yield ["snippet", dict(text=text, max=maximum)]
    for scopes in ([], [GLOBAL], [project(""), project("α")],
                   [project("x", 1), GLOBAL, project("y", 2)],
                   [GLOBAL, dict(scope="global", used=12), project("x", 3), project("x", 4)]):
        yield ["scope_options", scopes]
    for editing, text, draft, state, sensitive, maximum in product(
        (False, True), ("original", "a@b.test"), ("", "original", "a@b.test", "  📁\t\r\n끝\u0085  ", "\t\0", "x\u2028z"),
        ("ready", "already", "too-long"), (False, True), (0, 3, 8),
    ):
        facts = row(text=text, draft=draft, state=state, sensitive=sensitive, editing=editing)
        yield row_case("effective", facts, maximum)
        if maximum == 3:
            yield row_case("sensitive_now", facts)

    mixed = [row("missing-scope", "unknown", text="📁" * 81),
             row("project", "p:x", draft=" \n a@b.test ", editing=True),
             row("plain", sensitive=True, draft="nonsensitive"),
             row("clear", draft="", editing=True, sensitive=True),
             row("empty-project", "p:y", chars=0),
             row("old", "p:x", chars=500),
             row("old", "p:x", chars=3)]
    scopes = [project("x", 3), GLOBAL, project("y", 8), project("x", 2)]
    for picked, limit, busy in product(
        ([], ["missing"], ["clear"], ["plain"], ["project"], ["old", "missing-scope", "clear", "project", "plain", "absent"]),
        (0, 8, 9, 10, 2000), (False, True),
    ):
        data = batch(mixed, picked, scopes, limit, busy=busy)
        yield ["bar", data]
        if limit == 8 and not busy:
            yield ["apply_items", data]
    yield ["apply_items", batch(mixed, ["missing-scope"], [project("x"), GLOBAL])]
    yield ["apply_items", batch([row("a", draft="  " + "📁" * 81 + "\n", editing=True)], ["a"])]
    yield ["apply_items", batch([row("a", text="same", draft="same", editing=True, sensitive=True)], ["a"])]
    yield ["bar", batch([row("a", chars=4294967295), row("b", chars=4294967295)], ["a", "b"], [GLOBAL], 4294967295)]
    for count, limit in product((59, 60, 61), (0, 2000)):
        yield ["bar", batch([row()], ["a", *(str(i) for i in range(count - 1))], [GLOBAL], limit)]


def random_text(rng, size):
    return "".join(rng.choices(("a", "b", " ", "📁", "한", "\t", "\r", "\n", "\0", "\u2028"), k=size))


def random_batch(rng, size):
    scopes = [dict(scope="global", used=rng.randrange(2001))]
    scopes += [project(str(i), rng.randrange(2001)) for i in range(rng.randrange(8))]
    keys = ["global", *["p:" + item["projectId"] for item in scopes[1:]], "missing-scope"]
    rows = [row(str(i), rng.choice(keys), "original", random_text(rng, rng.randrange(32)),
                rng.randrange(501), rng.choice(("ready", "already", "too-long")),
                bool(rng.randrange(2)), bool(rng.randrange(2))) for i in range(size)]
    picked = rng.sample([facts["key"] for facts in rows], size // 2)
    return batch(rows, picked, scopes, busy=bool(rng.randrange(2)))


def cases():
    yield from boundaries()
    rng = Random(0xba0065e5)
    for size in range(401):
        data = random_batch(rng, size)
        yield ["bar", data]
        yield ["apply_items", data]
        yield ["snippet", dict(text=random_text(rng, size), max=rng.randrange(401))]
    for _ in range(200):
        facts = row(draft=random_text(rng, rng.randrange(2001)), editing=True)
        yield row_case("effective", facts, rng.randrange(501))


def perf_rows(cell):
    rng = Random(89)
    if cell in ("bar", "apply_items"):
        return [[cell, random_batch(rng, size)] for size in range(0, 401, 10)]
    if cell == "snippet":
        return [[cell, dict(text=random_text(rng, size), max=size // 2)] for size in range(0, 401, 5)]
    if cell == "effective":
        return [row_case(cell, row(draft=random_text(rng, size), editing=True)) for size in range(0, 2001, 25)]
    if cell == "origin_text":
        return list(origins())[:16]
    return [case for case in tables() if case[0] == cell]


def replace(source, old, new, expected=1):
    if source.count(old) != expected:
        raise ValueError(f"stale mutation ({expected} occurrence(s) expected): {old}")
    return source.replace(old, new)


def mutants(source):
    for name, param in (("memory_tool_name", "tool"), ("memory_app_name", "app")):
        for raw, shown in TABLES[name]:
            old = f'if string_eq({param}, "{raw}") {{ return "{shown}"; }}'
            new = f'if string_eq({param}, "{raw}") {{ return {param}; }}'
            yield f"{name}_{raw}", replace(source, old, new)
    for raw, variant in TABLES["memory_code"]:
        old = f'if string_eq(code, "{raw}") {{ return Some(MemoryCode::{variant}); }}'
        new = f'if string_eq(code, "{raw}") {{ return None; }}'
        yield f"code_{raw}", replace(source, old, new)

    swaps = [
        ("origin_separator", '" · "', '" / "'),
        ("origin_display_missing", "match display {", "match None::<String> {"),
        ("origin_section_missing", "match section {", "match None::<String> {"),
        ("origin_app_missing", "match app {", "match None::<String> {"),
        ("origin_tool_ignored", "if !who_from_tool {", "if true {"),
        ("snippet_no_ellipsis", 'out = push_text(move out, "…");', 'out = push_text(move out, "");'),
        ("utf8_counts_bytes", "byte < 128 || byte >= 192", "true"),
        ("global_default_used", "project_id: string_new(), used: 0", "project_id: string_new(), used: 1"),
        ("project_key_prefix", 'string_from("p:")', 'string_from("project:")'),
        ("project_blank_kept", "else if len(vec_get::<ScopeIn>(scopes, i).project_id) != 0 {", "else {"),
        ("edited_always_false", "editing && !string_eq(draft, text)", "false"),
        ("edited_even_unchanged", "editing && !string_eq(draft, text)", "editing"),
        ("apply_raw_title", "return snippet(norm, 80);", "return snippet(draft, 80);"),
        ("apply_short_title", "return snippet(text, 80);", "return snippet(text, 79);"),
        ("apply_drop_project", "project_id = Some(copy_text(vec_get::<ScopeOpt>(options, opt).project_id));", "project_id = None;"),
        ("apply_drop_edit", "if changed { text = Some(copy_text(vec_get::<RowFacts>(rows, at).draft)); }", ""),
        ("bar_loses_global_zero", 'add != 0 || string_eq(vec_get::<ScopeOpt>(options, j).key, "global")', "add != 0"),
        ("bar_counts_all_scopes", "if string_eq(vec_get::<ScopeAdd>(adds, i).key, key) {", "if true {"),
        ("apply_wrong_fallback", "  return 0;\n}\n\nfn title_of", "  if n > 1 { return 1; }\n  return 0;\n}\n\nfn title_of"),
    ]
    for name, old, new in swaps:
        yield name, replace(source, old, new)

    # Move the corresponding contract with each deliberately altered decision.
    changed = replace(source, "u64(used) + add > u64(scope_max)", "u64(used) + add >= u64(scope_max)")
    changed = replace(changed, " > i64(scope_max))", " >= i64(scope_max))", expected=2)
    yield "bar_inclusive_limit", changed
    yield "bar_ignores_busy", replace(source, "busy || picked == 0 || over", "picked == 0 || over", expected=2)
    yield "bar_allows_empty", replace(source, "busy || picked == 0 || over", "busy || over", expected=2)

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
        import llvm_lto

        plan = llvm_lto.plan(rustc, clang)
        mode = f"ThinLTO ({plan['clang']})" if "clang" in plan else f"objects ({plan['reason']})"
        print(f"rs/llvm link: {mode}", flush=True)
        extra = llvm_lto.bench_link_args(clang, ir, REPO / "pruvc/runtime.c", rustc=rustc)
        cfg = ["--cfg", "pruv_llvm"]

    main = folder / "main.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                    .replace("@SOL@", str(binding))
                    .replace("@HAND@", str(HERE / "hand/migmemlist.rs")), encoding="utf-8")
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
            payload = judge("pack", HERE / "lair-lines.json", args.lair_copy, data).stdout
            lanes = (args.lane,) if args.lane else ("hand", "pruv")
            checks = [smoke(runner, cell, lane, args.rounds, payload, args.rss) for lane in lanes]
            if len(set(checks)) != 1:
                raise RuntimeError(f"checksum mismatch for {backend}/{cell}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("cases", "mutants", "perf"))
    parser.add_argument("--lair-copy", type=Path, default=REPO / ".sub/sg")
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
    with tempfile.TemporaryDirectory(prefix=".migmemlist-", dir=HERE) as temp:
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
