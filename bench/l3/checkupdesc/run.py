#!/usr/bin/env python3
"""Check the pinned Lair checkup description builders and run proof mutants and perf smoke."""
import argparse
from collections import Counter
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

PIN = HERE / "lair-lines.json"
OUTIMPL = "impl Bytes for sol::pruv_owned::PruvOwned<u8> { fn bytes(&self) -> &[u8] { self.as_slice() } }"
MUTANTS = (
    ("fd_broken_link", "kind: DescKind::Broken, extra: false, link: false", "kind: DescKind::Broken, extra: false, link: link"),
    ("fd_toolarge_link", "kind: DescKind::TooLarge, extra: false, link: linked", "kind: DescKind::TooLarge, extra: false, link: false"),
    ("fd_default", "if states[i] == 1 { defaulted = true; }", "if states[i] == 2 { defaulted = true; }"),
    # Not listed: dropping the `default` state from the extra-accounts check. A default state returns the Default
    # description first, so the check never sees it and the mutant is equivalent (recorded in NOTES).
    ("fd_user_extra", "kind: DescKind::User, extra: extra_reads", "kind: DescKind::User, extra: false"),
    ("fd_shadowed", "if verdict == Verdict::Shadowed {", "if verdict == Verdict::Used {"),
    ("fd_unknown", "if verdict == Verdict::Unknown {", "if verdict == Verdict::Unread {"),
    ("fd_scope", "if scope == Scope::User { return", "if scope == Scope::Project { return"),
    ("fd_in_folder", "if in_folder { return", "if above { return"),
    ("fd_above", "if above { return", "if in_folder { return"),
    ("ef_claude", "kind == Source::ClaudeUser || kind == Source::ClaudeProject", "kind == Source::ClaudeUser"),
    ("ef_codex", "return kind == Source::CodexUser; }", "return kind == Source::CodexUser || kind == Source::QwenUser; }"),
    ("ff_path", "kind == want && string_eq(path, want_path)", "kind == want"),
    ("or_all", "imported >= count;", "imported > count;"),
    ("or_more", "{ more = count - names_len; }", "{ more = count; }"),
    ("or_own", "source == Source::OpencodeUser || source == Source::OpencodeProject", "source == Source::OpencodeUser"),
    ("or_remote", "remote: !failed && locked && !all", "remote: !failed && locked"),
    ("or_button", "button: !locked && !failed && !all", "button: !locked && !all"),
    ("or_imported", "imported_part: !failed && imported > 0", "imported_part: imported > 0"),
    ("or_tag", "else if all { tag = OtherTag::Imported; }", "else if count > 0 { tag = OtherTag::Imported; }"),
    ("ek_problem", "if problem != Problem::Fine { return ExtText", "if problem == Problem::Unreadable { return ExtText"),
    ("ek_more", "if count_more { return", "if !count_more { return"),
    ("em_hook", "if kind != ExtKind::Hook && count > names_len", "if count > names_len"),
    ("en_sep", 'string_push_str(move out, ", ")', 'string_push_str(move out, ",")'),
    ("en_space", "if len(out) > 0 { out = string_push_char(move out, 32); }", "if len(out) >= 0 { out = string_push_char(move out, 32); }"),
    ("jt_sep", "if !first { out = string_push_char(move out, 32); }", "if !first { out = string_push_char(move out, 44); }"),
    ("ed_unreadable", "if problem == Problem::Unreadable { out = push_flag(move out, 1); }", "if problem == Problem::Unreadable { out = push_flag(move out, 2); }"),
    ("ed_hook_runs", "push_named(move out, 4, states, 0)", "push_named(move out, 4, states, 1)"),
    ("ed_hook_off", "if verdict == ExtVerdict::Off { out = push_flag(move out, 5); }", "if verdict == ExtVerdict::Unknown { out = push_flag(move out, 5); }"),
    ("ed_skill_scope", "if scope == Scope::User {\n      let mut readers", "if scope == Scope::Project {\n      let mut readers"),
    ("ed_readers", "if states[i] == 0 { readers = true; }", "if states[i] == 1 { readers = true; }"),
    ("ed_why_code", "push_named(move out, 10 + w - 1, why, w)", "push_named(move out, 10 + w, why, w)"),
    ("ed_extra", "if extra { out = push_flag(move out, 20); }", "if !extra { out = push_flag(move out, 20); }"),
    ("ed_register", "if register { out = push_flag(move out, 21); }", "if extra { out = push_flag(move out, 21); }"),
)
FILE_STATES = ("reads", "default", "shadowed", "unknown", "unread")
EXT_STATES = ("reads", "off", "unknown", "unread")
WHYS = (None, "trust", "app-home", "legacy", "settings", "parent", "app-off")
SOURCES = ("claude-user", "claude-project", "codex-user", "cursor-user", "cursor-project", "windsurf-user", "devin-user",
           "devin-project", "gemini-user", "gemini-project", "copilot-user", "copilot-project", "vscode-user", "vscode-project",
           "cline-user", "roo-user", "roo-project", "claude-desktop", "opencode-user", "opencode-project", "qwen-user",
           "qwen-project", "kiro-user", "kiro-project", "agy-user", "agy-project")
ENGINES = ("claude", "codex", "grok", "opencode", "qwen")
EXT_KINDS = ("skill", "command", "agent", "hook")
U32 = 2 ** 32 - 1


def run(command, *, payload=None, check=True):
    result = subprocess.run(list(map(str, command)), cwd=HERE, input=payload,
                            text=True, capture_output=True, timeout=600)
    if check and result.returncode:
        raise RuntimeError(f"{command}\n{result.stdout}\n{result.stderr}")
    return result


def generate():
    cases = []

    def add(op, *args):
        cases.append({"op": op, "args": args})

    rng = Random(20261207)
    words = ["a", "b", "", "migrate", "é", "\U0001f600", "x y", "￿", "long-" + "z" * 300, " "]
    for parts in ([], [""], ["a"], ["a", "b"], ["", "a", "", "b", ""], ["é", "", "\U0001f600"], [""] * 5, ["a"] * 50):
        add("J", parts)
    for _ in range(80):
        add("J", [rng.choice(words) for _ in range(rng.randrange(12))])

    engine_sets = ([], [("reads", False)], [("reads", True)], [("default", False)], [("default", True)],
                   [("shadowed", True), ("reads", False)], [("unknown", True), ("unread", True)],
                   [("reads", False), ("reads", True), ("unread", False)], [("shadowed", False), ("unknown", False)],
                   [("unread", True), ("default", False), ("reads", True)])
    for problem in (None, "broken", "too-large"):
        for verdict in ("used", "only", "shadowed", "unknown", "unread"):
            for scope in ("project", "user"):
                for in_folder in (False, True):
                    for above in (False, True):
                        for link in (False, True):
                            for states in engine_sets:
                                add("D", problem, verdict, scope, in_folder, above, link,
                                    [{"state": s, "extra": e} for s, e in states])
    for _ in range(300):
        add("D", rng.choice((None, "broken", "too-large")), rng.choice(("used", "only", "shadowed", "unknown", "unread")),
            rng.choice(("project", "user")), rng.random() < .5, rng.random() < .5, rng.random() < .5,
            [{"state": rng.choice(FILE_STATES), "extra": rng.random() < .5} for _ in range(rng.randrange(6))])

    for engine in range(len(ENGINES)):
        for kind in SOURCES:
            add("E", ENGINES[engine], kind)
    for want in SOURCES:
        for kind in SOURCES:
            for path in ("/a/b.json", "/a/c.json", ""):
                add("F", want, "/a/b.json", kind, path)
    for want_path, path in (("é", "é"), ("é", "e"), ("\U0001f600", "\U0001f600"), ("/a", "/a/"), ("", "")):
        add("F", "claude-user", want_path, "claude-user", path)

    triples = ((0, 0, 0), (1, 0, 0), (1, 1, 1), (3, 2, 1), (3, 3, 3), (3, 5, 3), (5, 9, 2), (2, 0, 5), (0, 3, 0), (U32, U32, 0),
               (U32, 1, U32), (7, 7, 0), (1, 2, 0))
    for problem in (None, "unreadable", "sensitive"):
        for source in SOURCES:
            for count, imported, names in triples:
                for locked in (False, True):
                    add("M", problem, source, count, imported, names, locked)

    for kind in EXT_KINDS:
        for problem in (None, "unreadable", "sensitive"):
            for count_more in (False, True):
                for count in (0, 1, 7, 5000, U32):
                    add("K", kind, problem, count_more, count)

    name_sets = ([], [""], ["", ""], ["a"], ["a", "b"], ["é", "", "x"], ["a"] * 20, ["\U0001f600", "z y"], ["n" * 200] * 4)
    for kind in EXT_KINDS:
        for count in (0, 1, 2, 3, 10, 5000, U32):
            for names in name_sets:
                add("N", kind, count, names)

    ext_sets = ([], [("reads", None)], [("off", "trust")], [("unknown", "app-home")], [("unread", "legacy")],
                [("reads", "settings"), ("reads", "parent")], [("off", "app-off"), ("reads", None), ("unread", "trust")],
                [("reads", "trust"), ("reads", "trust"), ("off", "trust"), ("reads", "legacy")],
                [(s, w) for s in EXT_STATES for w in WHYS][:16], [("reads", None)] * 5)
    for kind in EXT_KINDS:
        for scope in ("project", "user"):
            for problem in (None, "unreadable", "sensitive"):
                for verdict in ("used", "only", "off", "unknown", "unread"):
                    for extra in (False, True):
                        for register in (False, True):
                            for states in ext_sets:
                                add("X", kind, scope, problem, verdict, extra, register,
                                    [{"state": s, "why": w} for s, w in states])
    for _ in range(300):
        add("X", rng.choice(EXT_KINDS), rng.choice(("project", "user")), rng.choice((None, "unreadable", "sensitive")),
            rng.choice(("used", "only", "off", "unknown", "unread")), rng.random() < .5, rng.random() < .5,
            [{"state": rng.choice(EXT_STATES), "why": rng.choice(WHYS)} for _ in range(rng.randrange(17))])
    return cases


def hexed(text):
    return "x" + text.encode("utf-8").hex()


def tokens(case):
    op, a = case["op"], case["args"]
    flag = lambda value: str(int(bool(value)))
    if op == "J":
        return "\t".join(["J", str(len(a[0])), *map(hexed, a[0])])
    if op == "D":
        problem, verdict, scope, in_folder, above, link, engines = a
        return "\t".join(["D", problem or "fine", verdict, scope, flag(in_folder), flag(above), flag(link), str(len(engines)),
                          *(f"{FILE_STATES.index(e['state'])}:{flag(e['extra'])}" for e in engines)])
    if op == "E":
        return f"E\t{a[0]}\t{a[1]}"
    if op == "F":
        return f"F\t{a[0]}\t{hexed(a[1])}\t{a[2]}\t{hexed(a[3])}"
    if op == "M":
        return f"M\t{a[0] or 'fine'}\t{a[1]}\t{a[2]}\t{a[3]}\t{a[4]}\t{flag(a[5])}"
    if op == "K":
        return f"K\t{a[0]}\t{a[1] or 'fine'}\t{flag(a[2])}\t{a[3]}"
    if op == "N":
        return "\t".join(["N", a[0], str(a[1]), str(len(a[2])), *map(hexed, a[2])])
    kind, scope, problem, verdict, extra, register, engines = a
    return "\t".join(["X", kind, scope, problem or "fine", verdict, flag(extra), flag(register), str(len(engines)),
                      *(f"{EXT_STATES.index(e['state'])}:{WHYS.index(e['why'])}" for e in engines)])


def oracle(scratch, lair_copy):
    cases = generate()
    path = scratch / "cases.json"
    path.write_text(json.dumps(cases, allow_nan=False), encoding="utf-8")
    lines = run(["node", HERE / "judge.mjs", PIN, lair_copy, path]).stdout.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"Judge returned {len(lines)} results for {len(cases)} cases")
    return cases, lines, "\n".join(map(tokens, cases)) + "\n"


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
    command = [compiler, root, "--manifest", root.with_name("pruv.json"), "--backend", backend,
               "--proof-cache", folder.parent / "proof", "--module-cache", folder.parent / "modules"]
    if backend == "llvm":
        command.extend(["--emit", "ll", "-o", ir, "--rust-bindings", binding])
    else:
        command.extend(["--emit", "rs", "-o", binding])
    result = run(command, check=False)
    if result.returncode:
        return None, result.stdout + result.stderr
    extra = []
    if backend == "llvm":
        plan = llvm_lto.plan(rustc, clang)
        print("rs/llvm link: " + (f"ThinLTO ({plan['clang']})" if "clang" in plan
                                 else f"objects ({plan['reason']})"), flush=True)
        extra = llvm_lto.bench_link_args(clang, ir, REPO / "pruvc/runtime.c", rustc=rustc)
    main = folder / "main.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                    .replace("@SOL@", str(binding))
                    .replace("@HAND@", str(HERE / "hand/checkupdesc.rs"))
                    .replace("@OUTIMPL@", OUTIMPL if backend == "llvm" else ""), encoding="utf-8")
    executable = folder / "runner"
    run([rustc, "--edition=2021", "-O", main, "-o", executable, *extra])
    return executable, ""


def compare(executable, data, *, mutant=False):
    cases, expected, payload = data
    result = run([executable, "cases"], payload=payload, check=not mutant)
    if mutant and result.returncode:
        return [("pruv", "crash", "", result.stderr[-200:], "")]
    actual = result.stdout.splitlines()
    if len(actual) != len(cases):
        raise RuntimeError(f"Runner returned {len(actual)} results for {len(cases)} cases")
    differences = []
    for case, want, line in zip(cases, expected, actual):
        hand, pruv = line.split("\t")
        if not mutant and hand != want:
            differences.append(("hand", case["op"], want, hand, tokens(case)[:300]))
        if pruv != want:
            differences.append(("pruv", case["op"], want, pruv, tokens(case)[:300]))
    return differences


def cases_mode(scratch, data):
    cases = data[0]
    counts = Counter(case["op"] for case in cases)
    failed = False
    for backend in ("rust", "llvm"):
        executable, error = build(backend, scratch / backend)
        if error:
            raise RuntimeError(error)
        diff = compare(executable, data)
        print(f"rs/{backend}: {len(cases)} hand, {len(cases)} port, {len(diff)} unexplained differences", flush=True)
        for item in diff[:8]:
            print(item, flush=True)
        failed |= bool(diff)
    print("Cases by entry:", dict(sorted(counts.items())))
    return failed


def diagnostics(error):
    for line in error.splitlines():
        try:
            item = json.loads(line)
        except ValueError:
            continue
        if isinstance(item, dict):
            yield item


def mutants_mode(scratch, data):
    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    killed = 0
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise RuntimeError(f"Stale mutant {name}: {source.count(old)} matches")
        executable, error = build("rust", scratch / name, source.replace(old, new, 1))
        if any(d.get("stage") == "verify" and d.get("code") == "ensures" for d in diagnostics(error)):
            status = "killed by postcondition"
            killed += 1
        elif error:
            status = f"build failure (uncounted): {error[:300]}"
        else:
            diff = compare(executable, data, mutant=True)
            status = f"killed by {len(diff)} cases" if diff else "SURVIVED"
            killed += bool(diff)
        print(f"{name}: {status}", flush=True)
    print(f"Mutants killed: {killed}/{len(MUTANTS)}")
    return killed != len(MUTANTS)


CELLS = ("file_desc", "other_row", "engine_first", "join_text", "join_names", "ext_desc")


def ratio(hand, pruv):
    return f"{pruv / hand:.6f}x" if hand else "1.000000x (0/0)" if not pruv else "inf"


def smoke_sample(executable, cell, lane, rounds):
    return tuple(map(int, run([executable, "perf", cell, lane, rounds]).stdout.split()))


def alternate_mode(scratch, rounds, cell, times):
    """Alternate hand and Pruv `times` times for one cell and print the per-pair time ratios."""
    print(f"Alternating {cell}: {times} pairs of {rounds} rounds each (Pruv/hand time)")
    for backend in ("rust", "llvm"):
        executable, error = build(backend, scratch / backend)
        if error:
            raise RuntimeError(error)
        ratios = []
        for _ in range(times):
            hand = smoke_sample(executable, cell, "hand", rounds)
            pruv = smoke_sample(executable, cell, "pruv", rounds)
            ratios.append(pruv[0] / hand[0])
        ordered = sorted(ratios)
        print(f"rs/{backend} {cell}: " + " ".join(f"{r:.2f}" for r in ratios) + f" median={ordered[len(ordered) // 2]:.3f}x",
              flush=True)


def perf_mode(scratch, rounds):
    print(f"Perf smoke: {rounds} rounds; Pruv/hand; ns, Rust allocation count, VmHWM kB (one process per sample)")
    for backend in ("rust", "llvm"):
        executable, error = build(backend, scratch / backend)
        if error:
            raise RuntimeError(error)
        for cell in CELLS:
            h_ns, h_alloc, h_check, h_rss = smoke_sample(executable, cell, "hand", rounds)
            p_ns, p_alloc, p_check, p_rss = smoke_sample(executable, cell, "pruv", rounds)
            if h_check != p_check:
                raise RuntimeError(f"Smoke checksum mismatch: {backend}/{cell}: {h_check} != {p_check}")
            print(f"rs/{backend} {cell}: time={ratio(h_ns, p_ns)} ({h_ns}/{p_ns} ns hand/Pruv), "
                  f"allocs={ratio(h_alloc, p_alloc)} ({h_alloc}/{p_alloc}), "
                  f"rss={ratio(h_rss, p_rss)} ({h_rss}/{p_rss} kB)", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("cases", "mutants", "perf"))
    parser.add_argument("--lair-copy", type=lambda value: Path(value).resolve(), default=HERE / "_lair")
    parser.add_argument("--rounds", type=int, default=7)
    parser.add_argument("--alternate", metavar="CELL", help="perf: alternate hand/Pruv for one cell")
    parser.add_argument("--pairs", type=int, default=9)
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    with tempfile.TemporaryDirectory(prefix=".checkupdesc-", dir=HERE) as temp:
        scratch = Path(temp)
        os.environ["TMPDIR"] = temp
        os.environ["LC_ALL"] = "C"
        tempfile.tempdir = temp
        if args.mode == "perf":
            if args.alternate:
                return alternate_mode(scratch, args.rounds, args.alternate, args.pairs)
            return perf_mode(scratch, args.rounds)
        data = oracle(scratch, args.lair_copy)
        return cases_mode(scratch, data) if args.mode == "cases" else mutants_mode(scratch, data)


if __name__ == "__main__":
    sys.exit(main())
