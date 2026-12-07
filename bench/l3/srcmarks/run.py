#!/usr/bin/env python3
"""Check the pinned Lair composer source table (composer-sources.ts) and run proof mutants and perf smoke."""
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
CELLS = ("set_source", "set_grow", "prune_sources", "prune_move", "tab_change", "tab_change_few", "prune_closed", "source_key")


def mutants(source):
    for name, old, new in (
        ("find_attachment_ignored", "&& string_eq(vec_get::<SourceRow>(rows, i).attachment, attachment) {", "&& true {"),
        ("find_session_ignored", "if string_eq(vec_get::<SourceRow>(rows, i).session, session)\n      && ", "if "),
        ("set_no_replace", 'requires len(s.rows) <= 1048576\n{\n  let mut v: Sources = move s;\n  match find_row(v.rows, session, attachment) {\n    Some(at) => ' + '{ if at >= 0 && at < i64(len(v.rows)) { vec_drain::<SourceRow>(inout v.rows, at, at + 1); } }', 'requires len(s.rows) <= 1048576\n{\n  let mut v: Sources = move s;\n  match find_row(v.rows, session, attachment) {\n    Some(at) => ' + "{}"),
        ("drop_noop", 'pub fn drop_source(take s: Sources, session: str, attachment: str) -> Sources {\n  let mut v: Sources = move s;\n  match find_row(v.rows, session, attachment) {\n    Some(at) => ' + '{ if at >= 0 && at < i64(len(v.rows)) { vec_drain::<SourceRow>(inout v.rows, at, at + 1); } }', 'pub fn drop_source(take s: Sources, session: str, attachment: str) -> Sources {\n  let mut v: Sources = move s;\n  match find_row(v.rows, session, attachment) {\n    Some(at) => ' + "{}"),
        ("set_mark_not_cleared", "mark: None });", "mark: Some(SourceMark::Changed) });"),
        ("set_kind_fixed", "attachment: copy_of(attachment), kind: kind,", "attachment: copy_of(attachment), kind: SourceKind::Tab,"),
        ("set_url_title_swapped", "url: copy_of(url), title: copy_of(title)", "url: copy_of(title), title: copy_of(url)"),
        ("set_tab_id_empty", "tab_id: copy_of(tab_id),", "tab_id: string_new(),"),
        ("prune_keeps_all", "|| listed(live, vec_get::<SourceRow>(v.rows, j).attachment) {", "|| true {"),
        ("prune_other_session_inverted", "if !string_eq(vec_get::<SourceRow>(v.rows, j).session, session)\n      ||", "if string_eq(vec_get::<SourceRow>(v.rows, j).session, session)\n      ||"),
        ("prune_live_inverted", "|| listed(live,", "|| !listed(live,"),
        ("prune_no_truncate", "  vec_truncate::<SourceRow>(inout v.rows, i64(w));\n  return move v;\n}\n\n// Rows of sessions", "  return move v;\n}\n\n// Rows of sessions"),
        ("prune_closed_no_truncate", "  vec_truncate::<SourceRow>(inout v.rows, i64(w));\n  return move v;\n}\n\n// One tab", "  return move v;\n}\n\n// One tab"),
        ("prune_closed_inverted", "if listed(live_sessions,", "if !listed(live_sessions,"),
        ("prune_closed_keeps_all", "if listed(live_sessions, vec_get::<SourceRow>(v.rows, j).session) {", "if true {"),
        ("prune_no_move", "vec_get::<SourceRow>(v.rows, j).attachment) {\n      if w < j { v.rows.swap(w, j); }", "vec_get::<SourceRow>(v.rows, j).attachment) {\n      if w < j { }"),
        ("prune_closed_no_move", "vec_get::<SourceRow>(v.rows, j).session) {\n      if w < j { v.rows.swap(w, j); }", "vec_get::<SourceRow>(v.rows, j).session) {\n      if w < j { }"),
        ("tab_kind_ignored", "slot.kind == SourceKind::Tab && string_eq(slot.tab_id, tab_id)", "string_eq(slot.tab_id, tab_id)"),
        ("tab_closed_reprocessed", "&& slot.mark != Some(SourceMark::Closed) {", "{"),
        ("tab_closed_marks_changed", "if closed { next = Some(SourceMark::Closed); }", "if closed { next = Some(SourceMark::Changed); }"),
        ("tab_title_ignored", "|| !string_eq(slot.title, title)", ""),
        ("tab_url_ignored", "!string_eq(slot.url, url) ||", ""),
        ("tab_always_changed", "if slot.mark != next {\n            slot.mark = next;\n            changed = true;\n          }", "slot.mark = next;\n          changed = true;"),
        ("tab_change_not_reported", "changed = true;", "changed = changed;"),
        ("tab_same_keeps_old_mark", "let mut next: Option<SourceMark> = None;", "let mut next: Option<SourceMark> = slot.mark;"),
        ("key_no_first_separator", "  out = pipe(move out);\n  out = append(move out, vec_get::<SourceRow>(rows, at).tab_id);", "  out = append(move out, vec_get::<SourceRow>(rows, at).tab_id);"),
        ("key_title_url_swapped", ".title);\n  out = pipe(move out);\n  out = append(move out, vec_get::<SourceRow>(rows, at).url);", ".url);\n  out = pipe(move out);\n  out = append(move out, vec_get::<SourceRow>(rows, at).title);"),
        ("key_changed_as_closed", "{ out = append(move out, \"changed\"); }", "{ out = append(move out, \"closed\"); }"),
        ("key_selection_as_pick", "{ out = append(move out, \"selection\"); }", "{ out = append(move out, \"pick\"); }"),
        ("key_missing_nonempty", "None => { return string_new(); }\n  }\n}", "None => { return copy_of(\"none\"); }\n  }\n}"),
        ("has_any_off_by_one", "return len(s.rows) > 0;", "return len(s.rows) > 1;"),
    ):
        yield name, old, new


def run(command, *, payload=None, check=True):
    result = subprocess.run(list(map(str, command)), cwd=HERE, input=payload,
                            text=True, capture_output=True, timeout=1500)
    if check and result.returncode:
        raise RuntimeError(f"{command}\n{result.stdout}\n{result.stderr}")
    return result


SESSIONS = ["s1", "s2", "s3", "", "\u00e9", "a|b", "\u65e5\u672c"]
ATTACHMENTS = ["a1", "a2", "a3", "a4", "", "\u00e9", "\u65e5", "x y", "a|b", "a1 "]
TABS = ["t1", "t2", "t3", "", "\u00e9"]
URLS = ["https://a.example/", "https://a.example/#x", "https://b.example/", "", "https://\u00e9.example/p?q=1", "a|b"]
TITLES = ["A", "B", "", "\u00e9 \u65e5", "A|B", "a"]


def token(text):
    return "s" + text


def op_fields(op):
    code = op[0]
    if code == "S":
        return ["S", token(op[1]), token(op[2]), op[3], token(op[4]), token(op[5]), token(op[6])]
    if code in "DK":
        return [code, token(op[1]), token(op[2])]
    if code == "P":
        return ["P", token(op[1]), len(op) - 2, *map(token, op[2:])]
    if code == "C":
        return ["C", len(op) - 1, *map(token, op[1:])]
    return ["T", token(op[1]), op[2], token(op[3]), token(op[4])]


def random_op(rng, pools):
    sessions, attachments, tabs, urls, titles = pools
    roll = rng.random()
    if roll < 0.42:
        return ["S", rng.choice(sessions), rng.choice(attachments), rng.choice((0, 0, 0, 1, 2)), rng.choice(tabs), rng.choice(urls), rng.choice(titles)]
    if roll < 0.50:
        return ["D", rng.choice(sessions), rng.choice(attachments)]
    if roll < 0.60:
        return ["P", rng.choice(sessions), *rng.sample(attachments, rng.randrange(0, len(attachments) + 1))]
    if roll < 0.66:
        return ["C", *rng.sample(sessions, rng.randrange(0, len(sessions) + 1))]
    if roll < 0.88:
        return ["T", rng.choice(tabs), 1 if rng.random() < 0.2 else 0, rng.choice(urls), rng.choice(titles)]
    return ["K", rng.choice(sessions), rng.choice(attachments)]


def generate():
    rng = Random(7120456)
    cases = []
    # one op on an empty table, every kind
    cases.append([])
    for kind in (0, 1, 2):
        cases.append([["S", "s1", "a1", kind, "t1", "https://a.example/", "A"], ["K", "s1", "a1"]])
        cases.append([["S", "s1", "a1", kind, "t1", "https://a.example/", "A"], ["T", "t1", 0, "https://b.example/", "A"], ["K", "s1", "a1"]])
        cases.append([["S", "s1", "a1", kind, "t1", "https://a.example/", "A"], ["T", "t1", 1, "", ""], ["K", "s1", "a1"]])
    cases.append([["T", "t1", 0, "u", "t"], ["T", "t1", 1, "", ""], ["D", "s1", "a1"], ["P", "s1"], ["C"], ["K", "s1", "a1"]])
    # the mark sequence of a tab copy: changed, back to unmarked, closed, a later change keeps closed
    seq = [["S", "s1", "a1", 0, "t1", "https://a.example/", "A"]]
    for step in ([["T", "t1", 0, "https://b.example/", "A"]], [["T", "t1", 0, "https://b.example/", "A"]], [["T", "t1", 0, "https://a.example/", "B"]],
                 [["T", "t1", 0, "https://a.example/", "A"]], [["T", "t1", 1, "", ""]], [["T", "t1", 0, "https://a.example/", "A"]], [["T", "t1", 1, "", ""]]):
        seq = seq + step + [["K", "s1", "a1"]]
        cases.append(list(seq))
    # a copy replaced by the same attachment id loses its mark and moves to the end of its session
    cases.append([["S", "s1", "a1", 0, "t1", "u", "T"], ["S", "s1", "a2", 0, "t1", "u", "T"], ["T", "t1", 1, "", ""], ["S", "s1", "a1", 0, "t1", "u", "T"], ["K", "s1", "a1"], ["K", "s1", "a2"]])
    # prune boundaries: nothing live, everything live, one session only, closed sessions
    base = [["S", s, a, 0, "t1", "u", "T"] for s in ("s1", "s2") for a in ("a1", "a2", "a3")]
    for tail in ([["P", "s1"]], [["P", "s1", "a1", "a2", "a3"]], [["P", "s2", "a2"]], [["P", "s3", "a1"]], [["C"]], [["C", "s1"]], [["C", "s1", "s2"]], [["C", "s3"]],
                 [["P", "s1", "a2"], ["C", "s1"]], [["P", "s1"], ["P", "s2"]], [["C", "s2"], ["S", "s2", "a9", 1, "", "", ""]]):
        cases.append(base + tail + [["K", "s1", "a1"], ["K", "s2", "a2"]])
    # random scripts: small pools force collisions; non-ASCII and empty texts everywhere
    for n in range(1, 41):
        for _ in range(12):
            pools = (SESSIONS[:rng.randrange(1, 8)], ATTACHMENTS[:rng.randrange(1, 11)], TABS[:rng.randrange(1, 6)], URLS[:rng.randrange(1, 7)], TITLES[:rng.randrange(1, 7)])
            cases.append([random_op(rng, pools) for _ in range(n)])
    for _ in range(150):
        pools = (SESSIONS[:3], ATTACHMENTS[:5], TABS[:3], URLS[:3], TITLES[:3])
        cases.append([random_op(rng, pools) for _ in range(rng.randrange(60, 301))])
    return cases


def oracle(scratch, lair_copy):
    cases = generate()
    path = scratch / "cases.json"
    path.write_text(json.dumps(cases, allow_nan=False), encoding="utf-8")
    judged = [json.loads(line) for line in run(["node", HERE / "judge.mjs", PIN, lair_copy, path]).stdout.splitlines()]
    if len(judged) != len(cases):
        raise RuntimeError(f"Judge returned {len(judged)} results for {len(cases)} cases")
    expected, lines = [], []
    for ops, item in zip(cases, judged):
        expected.append(item["out"])
        fields = [len(ops)]
        for op in ops:
            fields += op_fields(op)
        lines.append("\t".join(map(str, fields)))
    return [{"ops": ops, "line": line} for ops, line in zip(cases, lines)], expected, "\n".join(lines) + "\n"


def diagnostics(error):
    for line in error.splitlines():
        try:
            item = json.loads(line)
        except ValueError:
            continue
        if isinstance(item, dict):
            yield item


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

    def compile_pruv(path):
        command = [compiler, path, "--manifest", path.with_name("pruv.json"), "--backend", backend]
        if backend == "llvm":
            command.extend(["--emit", "ll", "-o", ir, "--rust-bindings", binding])
        else:
            command.extend(["--emit", "rs", "-o", binding])
        return run(command, check=False)

    geometry = True
    result = compile_pruv(root)
    if result.returncode:
        return None, geometry, result.stdout + result.stderr

    extra = []
    if backend == "llvm":
        plan = llvm_lto.plan(rustc, clang)
        print("rs/llvm link: " + (f"ThinLTO ({plan['clang']})" if "clang" in plan
                                 else f"objects ({plan['reason']})"), flush=True)
        extra = llvm_lto.bench_link_args(clang, ir, REPO / "pruvc/runtime.c", rustc=rustc)
    main = folder / "main.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                    .replace("@SOL@", str(binding))
                    .replace("@HAND@", str(HERE / "hand/srcmarks.rs")), encoding="utf-8")
    executable = folder / "runner"
    cfg = ["--cfg", "pruv_llvm"] if backend == "llvm" else []
    run([rustc, "--edition=2021", "-O", *cfg, main, "-o", executable, *extra])
    return executable, geometry, ""


def compare(executable, geometry, data, *, mutant=False):
    cases, expected, payload = data
    result = run([executable, "cases"], payload=payload, check=not mutant)
    if result.returncode:
        return [("crash", "runner stopped (harness consistency assert)", "", "")]
    actual = result.stdout.splitlines()
    if len(actual) != len(cases):
        raise RuntimeError(f"Runner returned {len(actual)} results for {len(cases)} cases")
    differences = []
    for case, want, line in zip(cases, expected, actual):
        hand, pruv = line.split("\t")
        if not mutant and hand != want:
            differences.append(("hand", case["line"], want, hand))
        if pruv != want:
            differences.append(("pruv", case["line"], want, pruv))
    return differences


def cases_mode(scratch, data):
    cases, expected, _ = data
    counts = Counter(op[0] for case in cases for op in case['ops'])
    failed = False
    for backend in ("rust", "llvm"):
        executable, geometry, error = build(backend, scratch / backend)
        if error:
            raise RuntimeError(error)
        diff = compare(executable, geometry, data)
        print(f"rs/{backend}: {len(cases)} hand, {len(cases)} port, 0 hand-only, {len(diff)} unexplained differences", flush=True)
        for item in diff[:8]:
            print(item, flush=True)
        failed |= bool(diff)
    print("Ops by code (S set, D drop, P prune, C prune closed, T tab change, K key):", dict(sorted(counts.items())))
    print("Scripts:", len(cases), "; with a changed tab report:", sum(1 for e in expected if "T1" in e.split("\u001f")), "; non-empty final table:", sum(1 for e in expected if not e.endswith("N0")))
    return failed


def mutants_mode(scratch, data):
    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    failed = False
    for backend in ("rust", "llvm"):
        killed = total = 0
        for name, old, new in mutants(source):
            total += 1
            if source.count(old) != 1:
                raise RuntimeError(f"Stale mutant {name}")
            executable, geometry, error = build(backend, scratch / f"{backend}-{name}", source.replace(old, new, 1))
            if any(d.get("stage") == "verify" and d.get("code") == "ensures" for d in diagnostics(error)):
                status = "killed by postcondition"
                killed += 1
            elif error:
                status = f"build failure (uncounted): {error}"
            else:
                diff = compare(executable, geometry, data, mutant=True)
                status = f"killed by {len(diff)} cases" if diff else "SURVIVED"
                killed += bool(diff)
            print(f"rs/{backend} {name}: {status}", flush=True)
        print(f"rs/{backend} mutants killed: {killed}/{total}")
        failed |= killed != total
    return failed


def ratio(hand, pruv):
    return f"{pruv / hand:.6f}x" if hand else "1.000000x" if not pruv else "inf"


def smoke_sample(executable, cell, lane, rounds):
    command = [executable, "perf", cell, lane, rounds]
    if RSS:
        command = ["/usr/bin/time", "-v", *command]
    result = run(command)
    if RSS:
        rss = [l.split()[-1] for l in result.stderr.splitlines() if "Maximum resident" in l]
        print(f"{cell} {lane}: max RSS {rss[0]} KB", flush=True)
    return tuple(map(int, result.stdout.split()))


def perf_mode(scratch, rounds, selected_backend, selected_cell, selected_lane):
    print(f"Perf smoke: {rounds} rounds, Pruv/hand; ns and Rust allocation count")
    for backend in (selected_backend,) if selected_backend else ("rust", "llvm"):
        executable, geometry, error = build(backend, scratch / backend)
        if error:
            raise RuntimeError(error)
        for cell in (selected_cell,) if selected_cell else CELLS:
            if selected_lane:
                ns, allocs, checksum = smoke_sample(executable, cell, selected_lane, rounds)
                print(f"rs/{backend} {cell} {selected_lane}: {ns} ns/{allocs} allocs; checksum={checksum}")
                continue
            h_ns, h_alloc, h_check = smoke_sample(executable, cell, "hand", rounds)
            p_ns, p_alloc, p_check = smoke_sample(executable, cell, "pruv", rounds)
            if h_check != p_check:
                raise RuntimeError(f"Smoke checksum mismatch: {backend}/{cell}: {h_check} != {p_check}")
            print(f"rs/{backend} {cell}: time={ratio(h_ns, p_ns)} ({h_ns}/{p_ns} ns hand/Pruv), "
                  f"memory={ratio(h_alloc, p_alloc)} ({h_alloc}/{p_alloc} allocs hand/Pruv)", flush=True)


RSS = False


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("cases", "mutants", "perf"))
    parser.add_argument("--lair-copy", type=lambda value: Path(value).resolve(), default=HERE / "_lair")
    parser.add_argument("--rounds", type=int, default=7)
    parser.add_argument("--backend", choices=("rust", "llvm"))
    parser.add_argument("--cell", choices=CELLS)
    parser.add_argument("--lane", choices=("hand", "pruv"))
    parser.add_argument("--rss", action="store_true", help="measure the harness with GNU /usr/bin/time -v")
    args = parser.parse_args()
    global RSS
    RSS = args.rss
    if args.mode != "perf" and any((args.backend, args.cell, args.lane, args.rss)):
        parser.error("--backend, --cell and --lane select perf runs")
    if args.lane and not (args.backend and args.cell):
        parser.error("--lane requires --backend and --cell")
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    with tempfile.TemporaryDirectory(prefix=".srcmarks-", dir=HERE) as temp:
        scratch = Path(temp)
        os.environ["TMPDIR"] = temp
        os.environ["LC_ALL"] = "C"
        tempfile.tempdir = temp
        if args.mode == "perf":
            return perf_mode(scratch, args.rounds, args.backend, args.cell, args.lane)
        data = oracle(scratch, args.lair_copy)
        return cases_mode(scratch, data) if args.mode == "cases" else mutants_mode(scratch, data)


if __name__ == "__main__":
    sys.exit(main())
