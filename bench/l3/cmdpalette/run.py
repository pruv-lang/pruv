#!/usr/bin/env python3
"""Compare command palette decisions with pinned Lair and measure Linux smoke cells."""
import argparse
import importlib.util
import itertools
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
LAIR = Path("/Users/spica4345/Projects/lair")
COMMIT = "6fc47362c"
SOURCES = ("src/renderer/palette.ts",)
GROUPS = ("go", "chat", "pane", "view", "project", "settings", "help")
STATES = ("Top", "InGroup", "Legacy")
BITS = (False, True)
FIXED = ["stop-reply", "next-attention", "new-chat", "quick-open", "attention", "settings"]
HIDDEN = [*(f"workspace-{i}" for i in range(1, 10)), *(f"pane-set-{i}" for i in range(1, 10)),
          "workspace-next", "workspace-previous", "next-tab", "previous-tab", "close-tab", "close-window",
          "find-next", "find-previous"]
IDS = [*FIXED, *(f"cmd-{i}" for i in range(60)), "한글😀", "", "__proto__"]
KINDS = ("recent", "counts", "remember", "bump", "sessions", "sets", "matching",
         "legacy", "top", "browse", "render", "first", "notice", "keys")


def case(kind, **fields):
    return dict(k=kind, **fields)


def top_case(**fields):
    return case("top", **dict(dict(visible=FIXED, recent=[], counts=[], attention=False, groups=[]), **fields))


def render_case(**fields):
    defaults = dict(state="Top", group="go", query=False, attention=False, recent=[], counts=[],
                    groups=[(group, 0, 0) for group in GROUPS], cmds=[], sets=[], legacy=[],
                    sessions=[], legacyScore=None)
    return case("render", **dict(defaults, **fields))


def boundaries():
    for n in range(53):
        valid = IDS[:n]
        yield case("recent", known=IDS, raw=[None, "unknown", 1, {}, ["cmd-1"], *valid])
        yield case("recent", known=IDS, raw=["cmd-0"] * n)
        yield case("remember", known=IDS, recent=valid[:50], id="cmd-0")
    for text in ("null", "{", "{}", "42", '"cmd-0"'):
        yield case("recent", known=IDS, recentJSON=text)
    for text in ("null", "{", "[]", "42", '"cmd-0"'):
        yield case("counts", known=IDS, countJSON=text)
    yield case("counts", known=IDS, rawCounts={})
    yield case("counts", known=IDS, rawCounts=dict(zip(
        [*IDS[:10], "unknown"], [0, 1, 2, 3, -4, 1.5, "2", True, None, {}, 7])))
    yield case("counts", known=IDS, countJSON='{"cmd-0":1,"cmd-0":3,"cmd-1":2}')
    yield case("counts", known=IDS, rawCounts={"__proto__": 2, "한글😀": 3, "": 1})
    yield case("remember", known=IDS, recent=["cmd-1", "cmd-0", "cmd-1", "cmd-0"], id="cmd-0")
    for counts, id in [([], "cmd-0"), ([("cmd-0", 1), ("cmd-1", 2)], "cmd-0"),
                       ([("cmd-0", 2), ("cmd-1", 3)], "cmd-2"),
                       ([("cmd-0", 2), ("cmd-1", 3)], "cmd-1"),
                       ([("cmd-0", 2**53 - 1)], "cmd-0")]:
        yield case("bump", known=IDS, counts=counts, id=id)

    sessions = [(f"s{i}", i % 3, (i // 2 % 4) * 1000 - 2000) for i in range(31)]
    sessions += [("miss", None, 0), ("negative", -1, 0), ("first", 5, -1000)]
    for n, current, offline, creating in itertools.product(
            (0, 1, 7, 8, 9, len(sessions)), (None, "s0", "first"), BITS, BITS):
        yield case("sessions", sessions=sessions[:n], current=current, offline=offline, creating=creating)
    yield case("sessions", sessions=[("a", 0, 0), ("zero", 0, 0), ("b", 0, 0)], current="zero")
    sets = [("a", False, 2, 1), ("b", False, 1, 1), ("tie", False, 1, 1),
            ("c", True, 0, 19), ("none", False, 2, None), ("neg", False, 2, -1), ("zero", False, 1, 0)]
    for rows, offline in itertools.product(([], sets, sets[:1]), BITS):
        yield case("sets", sets=rows, offline=offline)
    cmds = [(str(i), "go", True, label, kw) for i, (label, kw) in enumerate(
        itertools.product((None, -1, 0, 1, 3), repeat=2))]
    for rows in ([], cmds, cmds[::-1]):
        yield case("matching", cmds=rows)
    for rows, query in itertools.product(([], [("zero", 0), ("negative", -1), ("unmatched", None), ("yes", 2)]), BITS):
        yield case("legacy", legacy=rows, query=query)

    for attention, n in itertools.product(BITS, range(7)):
        visible = FIXED[:n] + IDS[6:13]
        yield top_case(visible=visible, attention=attention)
        yield top_case(visible=visible, recent=visible[::-1], attention=attention,
                       counts=[(id, i % 4) for i, id in enumerate(visible)])
    a, b, c, d, e, f, g = IDS[6:13]
    yield top_case()
    yield top_case(visible=[], groups=[("go", 0, 1)])
    yield top_case(visible=[a, b, c, d, e, f, g], recent=[d, d, e, c, a, b, f, g, a],
                   counts=[(a, 3), (b, 2), (c, 2), (d, 2)])
    yield top_case(visible=["stop-reply", a, b, c, d], recent=[d, c, b, a, "stop-reply"],
                   counts=[("stop-reply", 3), (a, 2), (b, 2), (c, 2), (d, 2)])
    yield top_case(visible=[a, b, c, d], counts=[(id, 2) for id in (a, b, c, d)])
    yield top_case(visible=[a, b], recent=[b, b, a], counts=[(a, 1)])
    yield top_case(visible=[a, b, c, d, e, f, g], recent=[a, b, c, d, e, f, g])
    for n, legacy in itertools.product((0, 1, 4), repeat=2):
        groups = [("chat", n, legacy), ("go", n, legacy), ("pane", 1, legacy)]
        yield case("browse", groups=groups)
        yield top_case(groups=groups)

    for state, group, query, offline in itertools.product(STATES, ("go", "chat"), BITS, BITS):
        yield render_case(state=state, group=group, query=query, offline=offline, attention=True,
                          cmds=[("find-next", "go", True, 5, 0), ("new-chat", "chat", True, 4, 1),
                                ("stop-reply", "go", True, 2, 1), ("not-shown", "go", False, 6, 8)],
                          legacy=[("old", 3), ("lost", None)], legacyScore=0,
                          sets=[("set", False, 2, 2)], sessions=[("session", 2, 0)])
    yield render_case(state="InGroup", group="go", query=False,
                      cmds=[(id, "go", True, 0, 0) for id in HIDDEN])
    yield render_case(state="InGroup", group="go", query=True,
                      cmds=[(id, "go", True, 0, 0) for id in HIDDEN])
    for state, query, back in itertools.product(STATES, BITS, ([], [True], [False], [True, False], [True, True, False])):
        yield case("first", state=state, query=query, back=back)
        yield case("notice", state=state, query=query, back=back)
    for length in (0, 1, 2, 5):
        for active, down in itertools.product([None, *range(length)], BITS):
            yield case("keys", length=length, active=active, down=down)


def random_cases(seed, count):
    rng = random.Random(seed)
    pick = rng.choice

    def score():
        return pick([None, -1, 0, 0, 1, 2, 3, 7])

    def groups():
        return [(g, rng.randrange(4), rng.randrange(4)) for g in rng.sample(GROUPS, rng.randrange(8))]

    def commands(ids):
        return [(id, pick(GROUPS), pick(BITS), score(), score()) for id in ids]

    def sessions(n):
        return [(f"s{i}", score(), rng.randrange(-5, 6) * 1000) for i in range(n)]

    def sets(n):
        return [(f"set{i}", rng.randrange(6) == 0, rng.randrange(10), score()) for i in range(n)]

    for _ in range(count):
        k = pick(KINDS)
        n = rng.randrange(36)
        if k == "recent":
            yield case(k, known=rng.sample(IDS, n), raw=rng.choices([*IDS, "unknown", 3, None, {}], k=rng.randrange(72)))
        elif k == "counts":
            yield case(k, known=rng.sample(IDS, n),
                       rawCounts={id: pick([None, -3, -1, 0, 1, 2, 3, 2.5, "3", False, [], {}])
                                  for id in rng.sample(IDS + ["unknown"], rng.randrange(len(IDS)))})
        elif k == "remember":
            yield case(k, known=IDS, recent=rng.choices(IDS, k=rng.randrange(51)), id=pick(IDS))
        elif k == "bump":
            yield case(k, known=IDS, counts=[(id, rng.randrange(1, 10)) for id in rng.sample(IDS, n)], id=pick(IDS[:-1]))
        elif k == "sessions":
            yield case(k, sessions=sessions(n), current=pick([None, "s0", "s1", "absent"]),
                       offline=rng.randrange(9) == 0, creating=rng.randrange(9) == 0)
        elif k == "sets":
            yield case(k, sets=sets(n), offline=rng.randrange(9) == 0)
        elif k == "matching":
            yield case(k, cmds=commands(rng.sample(IDS, n)))
        elif k == "legacy":
            yield case(k, legacy=[(f"legacy{i}", score()) for i in range(n)], query=pick(BITS))
        elif k == "top":
            yield top_case(visible=rng.sample(IDS, n), recent=rng.choices(IDS, k=rng.randrange(51)),
                           counts=[(id, rng.randrange(4)) for id in rng.sample(IDS, n)],
                           attention=pick(BITS), groups=groups())
        elif k == "browse":
            yield case(k, groups=groups())
        elif k == "render":
            yield render_case(state=pick(STATES), group=pick(GROUPS), query=pick(BITS), attention=pick(BITS),
                              cmds=commands(rng.sample(IDS + HIDDEN, n)), sets=sets(n // 3),
                              sessions=sessions(n // 3), current=pick([None, "s0"]),
                              legacy=[(f"legacy{i}", score()) for i in range(n // 4)],
                              legacyScore=score(), offline=pick(BITS), recent=rng.choices(IDS, k=n),
                              counts=[(id, rng.randrange(4)) for id in rng.sample(IDS, n)])
        elif k in ("first", "notice"):
            yield case(k, state=pick(STATES), query=pick(BITS), back=rng.choices(BITS, k=n))
        else:
            yield case(k, length=n, active=pick([None, *range(n)]), down=pick(BITS))


def structure():
    pattern = r"^(pub )?fn (\w+)"
    pruv = re.findall(pattern, (HERE / "root.pruv").read_text(), re.M)
    hand = re.findall(pattern, (HERE / "hand/cmdpalette.rs").read_text(), re.M)
    print(f"structure: {len(pruv)} functions, {sum(bool(pub) for pub, _ in pruv)} pub, diff = {int(pruv != hand)}")
    if pruv != hand:
        print(f"pruv {pruv}\nhand {hand}")
    return pruv != hand


def source_text(copy, source):
    if copy:
        return (copy / source).read_text(encoding="utf-8")
    return subprocess.run(["git", "-C", LAIR, "show", f"{COMMIT}:{source}"],
                          check=True, capture_output=True, encoding="utf-8").stdout


def judge(copy, cases, name):
    payload = WORK / f"{name}.json"
    payload.write_text(json.dumps(cases), encoding="utf-8")
    result = subprocess.run(["node", HERE / "judge.mjs", copy or "-", payload],
                            check=True, capture_output=True, text=True)
    rows = [row.split("\t") for row in result.stdout.splitlines()]
    if len(rows) != len(cases) or any(len(row) != 3 for row in rows):
        raise RuntimeError("malformed judge output")
    for item, (spec, lair, _) in zip(cases, rows):
        if spec != lair:
            raise RuntimeError(f"unexpected oracle difference: {item}\nspec {spec}\nLair {lair}")
    print(f"{name}: {len(cases)} cases, KD=0, unexplained=0")
    packets = WORK / f"{name}.txt"
    packets.write_text("".join(packet + "\n" for _, _, packet in rows), encoding="ascii")
    return packets, [spec for spec, _, _ in rows]


def check_cuts(copy):
    result = subprocess.run(["node", HERE / "judge.mjs", copy or "-", "-", "--print-cuts"],
                            check=True, capture_output=True, text=True)
    cuts = json.loads(result.stdout)
    sources = [source_text(copy, path).split("\n") for path in SOURCES]
    for piece in cuts:
        lines = piece.split("\n")
        assert any(source[i:i + len(lines)] == lines for source in sources for i in range(len(source))), lines[0]
    print(f"LMAP-O: {len(cuts)} cuts of consecutive lines at {COMMIT}")


def build(g, backend, root, tag):
    import llvm_lto

    folder = WORK / tag
    folder.mkdir(exist_ok=True)
    built = g.compile_pruv("rs", str(root), str(folder), backend, ["--manifest", str(root.with_name("pruv.json"))])
    if built["rc"] < 0:
        raise RuntimeError(f"compiler failed to complete for {tag}: {built['stderr']}")
    if built["rc"]:
        return None, built["errors"] or built["stderr"]
    llvm_args = []
    if backend == "llvm":
        clang = os.environ.get("CLANG") or shutil.which("clang") or "clang"
        llvm_args = ["--cfg", "llvm", *llvm_lto.bench_link_args(
            clang, built["ll"], REPO / "pruvc/runtime.c", rustc=g.RUSTC)]
    main = folder / "main.rs"
    main.write_text((HERE / "harness.rs").read_text().replace("@SOL@", built["rs"])
                    .replace("@HAND@", str(HERE / "hand/cmdpalette.rs")))
    binary = folder / "runner"
    subprocess.run([g.RUSTC, "-O", "--edition", "2021", main, "-o", binary, *llvm_args],
                   check=True, timeout=240)
    return binary, None


def compare(binary, packets, expected, lanes=(0, 1)):
    result = subprocess.run([binary, "cases", packets], capture_output=True, text=True, timeout=600)
    if result.returncode:
        raise RuntimeError(result.stderr[-2000:])
    rows = [line.split("|") for line in result.stdout.splitlines()]
    if len(rows) != len(expected) or any(len(row) != 2 for row in rows):
        raise RuntimeError("wrong number or shape of harness answers")
    return [(i, ("hand", "pruv")[lane], want, row[lane])
            for i, (row, want) in enumerate(zip(rows, expected))
            for lane in lanes if row[lane] != want]


MUTANTS = (
    ("recent_cap_49", "i < len(raw) && len(out) < 50", "i < len(raw) && len(out) < 49"),
    ("recent_accept_unknown", "vec_get::<RawRecent>(raw, i).is_str && contains(known, vec_get::<RawRecent>(raw, i).s)", "vec_get::<RawRecent>(raw, i).is_str"),
    ("counts_accept_zero", "vec_get::<RawCount>(raw, i).n > 0 && contains", "vec_get::<RawCount>(raw, i).n >= 0 && contains"),
    ("remember_keep_duplicates", "if !string_eq(vec_get::<String>(recent, i), id) {", "if true {"),
    ("bump_add_two", "if n < 9223372036854775807 { next = n + 1; }", "if n < 9223372036854775806 { next = n + 2; }"),
    ("sessions_include_current", "if !has_current || !string_eq(vec_get::<Sess>(rows, i).id, current) {", "if true {"),
    ("sessions_date_order", "if b.updated_ms > a.updated_ms { return 1; }\n  if b.updated_ms < a.updated_ms { return -1; }",
     "if b.updated_ms > a.updated_ms { return -1; }\n  if b.updated_ms < a.updated_ms { return 1; }"),
    ("sessions_cap_seven", "while k < len(kept) && k < 8", "while k < len(kept) && k < 7"),
    ("sets_include_current", "if !vec_get::<SetRow>(rows, i).current {", "if true {"),
    ("sets_reverse_number", "if a.number > b.number { return 1; }\n  if a.number < b.number { return -1; }",
     "if a.number > b.number { return -1; }\n  if a.number < b.number { return 1; }"),
    ("matching_worse_keyword", "if other > score { return Some(other); }", "if other < score && other >= 0 { return Some(other); }"),
    ("legacy_skip_empty_query", "if !query || matched(vec_get::<Scored>(rows, i).score) {", "if matched(vec_get::<Scored>(rows, i).score) {"),
    ("top_ignore_attention", "if input.attention { now_len = 2; }", "if false { now_len = 2; }"),
    ("top_frequent_one", "if n >= 2 {", "if n >= 1 {"),
    ("top_frequent_limit", "frequent < 3", "frequent < 2"),
    ("top_ignore_recency", "if a.recent_at > b.recent_at { return 1; }\n  if a.recent_at < b.recent_at { return -1; }", ""),
    ("top_repeat_frequent", "if !chosen(out, after_now, key.id) {", "if true {"),
    ("top_recent_limit", "recent < 5 - frequent", "recent < 4 - frequent"),
    ("top_start_without_recent_check", "if frequent == 0 && recent == 0 {", "if frequent == 0 {"),
    ("browse_legacy_for_all", "if row.group == Group::Go {", "if true {"),
    ("render_hidden_in_group", "input.query || !hidden_in_browse(cmd.id)", "true"),
    ("render_no_go_launcher", "if input.group == Group::Go { out = append_rows(move out, input.legacy, Section::Legacy); }",
     "if false { out = append_rows(move out, input.legacy, Section::Legacy); }"),
    ("first_select_back", "return Sel::At(i64(i));", "return Sel::At(0);"),
    ("keys_down_stuck", "if at + 1 < length { return Sel::At(i64(at + 1)); }",
     "if at + 1 < length { return Sel::At(i64(at)); }"),
)


def mutants(g, packets, expected):
    baseline, error = build(g, "rust", HERE / "root.pruv", "rs_rust")
    if error:
        raise RuntimeError(f"baseline compile/verify failed: {error}")
    if compare(baseline, packets, expected):
        raise RuntimeError("baseline differs from oracle")
    source = (HERE / "root.pruv").read_text()
    survivors = []
    results = {}
    for name, old, new in MUTANTS:
        assert source.count(old) == 1, (name, source.count(old))
        folder = WORK / "mutants" / name
        folder.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(HERE / "pruv.json", folder / "pruv.json")
        root = folder / "root.pruv"
        root.write_text(source.replace(old, new))
        binary, error = build(g, "rust", root, f"mut_{name}")
        if error:
            result = f"rejected ({str(error)[:220]})"
        else:
            differences = compare(binary, packets, expected, lanes=(1,))
            result = f"detected ({len(differences)} differences)" if differences else "SURVIVED"
            if not differences:
                survivors.append(name)
        results[name] = result
        print(f"{name}: {result}")
    print("survivors:", survivors)
    (WORK / "mutants.json").write_text(json.dumps(dict(results=results, survivors=survivors), indent=2))
    return bool(survivors)



def perf_cells():
    rng = random.Random(28)
    ids = [f"perf-{i}" for i in range(256)]
    return {
        "read_counts-S": [case("counts", known=ids, rawCounts={id: i % 5 - 1 for i, id in enumerate(ids[:n])})
                          for n in (0, 1, 8, 32, 64, 128, 192, 256)],
        "session_picks-S": [case("sessions", sessions=[(f"s{i}", i % 6 - 1, (i % 4) * 1000)
                                                       for i in range(n)], current="s2")
                            for n in (0, 1, 8, 32, 128, 512, 1024, 2000)],
        "matching-S": [case("matching", cmds=[(id, "go", True, rng.choice([None, 0, 1, 2, 3]),
                                               rng.choice([None, 0, 1, 2, 3])) for id in ids[:180]])
                       for _ in range(12)],
        "top_entries-grid": [top_case(visible=ids[:180], counts=[(id, 1 + i % 4) for i, id in enumerate(ids[:n])],
                                     recent=ids[20:20 + r][::-1], groups=[("go", 1, 1), ("chat", 4, 0)])
                             for n, r in itertools.product((0, 1, 3, 8, 20, 50), repeat=2)],
    }


def measure(binary, rounds, calls, cell, lane):
    output = WORK / "perf-result.json"
    with output.open("w") as stream:
        pid = os.fork()
        if pid == 0:
            try:
                os.chdir(WORK)
                os.dup2(stream.fileno(), 1)
                os.execv(binary, [str(binary), "perf", str(rounds), str(calls), cell, lane])
            finally:
                os._exit(127)
        _, status, usage = os.wait4(pid, 0)
    if os.waitstatus_to_exitcode(status):
        raise RuntimeError(f"smoke child failed: {cell}/{lane}, status {status}")
    rss = usage.ru_maxrss // 1024 if sys.platform == "darwin" else usage.ru_maxrss
    return dict(json.loads(output.read_text()), max_rss_kib=rss)


def perf(g, copy, rounds, calls):
    if not (sys.platform.startswith("linux") or sys.platform == "darwin"):
        raise RuntimeError("smoke RSS measurement supports Linux and macOS")
    binaries = {}
    for backend in ("rust", "llvm"):
        binary, error = build(g, backend, HERE / "root.pruv", f"rs_{backend}")
        if error:
            raise RuntimeError(f"rs/{backend}: {error}")
        binaries[backend] = binary
    machine = "PC Linux" if sys.platform.startswith("linux") else "local macOS (off-gate)"
    print(f"smoke, {machine} (rs/llvm record-Vec cells off-gate)")
    rows = {}
    over = []
    failed = False
    for cell, cases in perf_cells().items():
        judge(copy, cases, f"perf-{cell}")
        hand = measure(binaries["rust"], rounds, calls, cell, "hand")
        rows[cell] = {"hand": hand}
        print(cell, "hand", json.dumps(hand))
        for backend, binary in binaries.items():
            lane = f"rs/{backend}"
            row = measure(binary, rounds, calls, cell, "pruv")
            keys = ("median_ns", "allocs_per_round", "max_rss_kib")
            ratios = {key: row[key] / hand[key] if hand[key] else (None if row[key] else 1.0)
                      for key in keys}
            match = row["check"] == hand["check"]
            failed |= not match
            exceeded = [key for key, ratio in ratios.items()
                        if (ratio is not None and ratio > 1.0) or (ratio is None and row[key] > 0)]
            if exceeded:
                over.append((cell, lane, exceeded))
            rows[cell][lane] = dict(row, ratios=ratios, check_matches=match)
            print(cell, lane, json.dumps(rows[cell][lane]))
    print("over 1.0x:", over)
    (WORK / "perf.json").write_text(json.dumps(dict(cells=rows, over=over), indent=2))
    return failed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("structure", "cases", "mutants", "perf"))
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=4000)
    parser.add_argument("--rounds", type=int, default=9)
    parser.add_argument("--calls", type=int, default=10000)
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1 or args.calls < 1:
        parser.error("--random must be nonnegative, --rounds and --calls positive")
    failed = structure() if args.only in (None, "structure") else False
    if args.only == "structure":
        return failed

    sys.path.insert(0, str(REPO / "tests"))
    spec = importlib.util.spec_from_file_location("super_common", HERE.parent / "supervisor/common.py")
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    g, _ = common.configure(WORK)
    copy = args.lair_copy.resolve() if args.lair_copy else None
    check_cuts(copy)
    if args.only in (None, "cases", "mutants"):
        fixtures = list(boundaries())
        print(f"fixtures: {len(fixtures)} boundary, {args.random} random (seed {args.seed})")
        cases = fixtures + list(random_cases(args.seed, args.random))
        packets, expected = judge(copy, cases, "cases")
        if args.only in (None, "cases"):
            for _, backend in common.PAIRS:
                binary, error = build(g, backend, HERE / "root.pruv", f"rs_{backend}")
                if error:
                    print(f"rs/{backend}: compile/verify failed: {error}")
                    failed = True
                    continue
                differences = compare(binary, packets, expected)
                print(f"rs/{backend}: {len(cases)} cases, {len(differences)} differences")
                for i, lane, want, got in differences[:12]:
                    print(lane, cases[i], "expected", want, "got", got)
                failed |= bool(differences)
        if args.only in (None, "mutants"):
            failed |= mutants(g, packets, expected)
    if args.only in (None, "perf"):
        failed |= perf(g, copy, args.rounds, args.calls)
    return failed


if __name__ == "__main__":
    try:
        sys.exit(main())
    except subprocess.CalledProcessError as error:
        if error.stderr:
            print(error.stderr, file=sys.stderr)
        raise
