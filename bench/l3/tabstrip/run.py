#!/usr/bin/env python3
"""Compare the tab-strip port with pinned Lair cuts and exercise decision mutants."""
import argparse
from collections import Counter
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
COMMIT = "6fc47362c"
SOURCE = "src/renderer/browser-tab-strip.ts"
BITS = (False, True)
TITLES = ("", "about:blank", "Window", "한글 😀", "browser.panel.newTab")
URLS = ("", "about:blank", "https://EXAMPLE.test:443/app", "https://[::1]:8443",
        "not a URL", "file:///local", "https://bücher.test", "browser.panel.newTab")
ICONS = ("", "data:", "data:image/png;base64,AA", "https://example.test/icon", "Data:", "data", "☃data:")
TAB_FLAGS = ("pinned", "suspended", "keep", "muted", "audible", "agentActive", "loading", "permission", "dialog")
DEP_FLAGS = ("host", "offer", "closeBlock", "canMove", "canMute", "grouped")
CHATS = {key: {"title": "Chat " + key, "engine": engine}
         for key, engine in zip(("a", "b", "c", "d"), ("claude", "codex", "grok", "other"))}


def case(kind, **fields):
    return dict(k=kind, **fields)


def tab(id="tab", **fields):
    return dict(dict(id=id, title="", url="", lastUsed=0), **fields)


def look(item, **fields):
    return case("look", **dict(dict(tab=item, chats=CHATS, active=None), **fields))


def rows(own, remote, active=None, collapsed=()):
    return case("rows", own=own, remote=remote, active=active, collapsed=collapsed)


def handoff(id):
    return None if id is None else dict(sessionId=id, reason="Manual input")


def takeover(id, state="starting"):
    return None if id is None else dict(sessionId=id, state=state)


def look_grid():
    # Fully cross tooltip prefixes and suffixes, with owner, sharer and chat misses.
    for owner, shared, host, pinned, suspended, keep, active in itertools.product(
            (None, "", "a", "missing"), (None, "", "b", "c", "d", "missing"), *([BITS] * 5)):
        yield look(tab(ownerSessionId=owner, sharedSessionId=shared, pinned=pinned,
                       suspended=suspended, keep=keep, agentActive=True),
                   host=host, active="tab" if active else None, canMove=True)
    # Cross independent badges, sound controls, media, and the takeover state.
    for hd, state, icon, mask in itertools.product(
            (None, ""), (None, "starting", "held"), ICONS, range(128)):
        flags = dict(zip(("muted", "audible", "agentActive", "loading", "permission", "dialog", "keep"),
                         (bool(mask & (1 << i)) for i in range(7))))
        item = tab(handoff=handoff(hd), takeover=takeover("x", state) if state else None,
                   favicon=icon, sharedSessionId="b", **flags)
        yield look(item, **dict(zip(DEP_FLAGS, (bool(mask & (1 << i)) for i in range(6)))))
    for audible, muted, can_mute in itertools.product(BITS, repeat=3):
        yield look(tab(audible=audible, muted=muted), canMute=can_mute)


def boundaries():
    for title, url in itertools.product(TITLES, URLS):
        yield case("name", tab=tab(title=title, url=url))
    for h, t, o, s in itertools.product(range(3), repeat=4):
        yield case("owners", tab=tab(handoff=handoff((None, "", "h")[h]),
                                     takeover=takeover((None, "", "t")[t]),
                                     ownerSessionId=(None, "", "o")[o], sharedSessionId=(None, "", "s")[s]))
    yield case("owners", tab=tab(handoff=handoff("dup"), takeover=takeover("dup"), ownerSessionId="dup"))
    yield case("last", tabs=[])
    for a, b in itertools.product((-9007199254740991, -1, 0, 9007199254740991), repeat=2):
        yield case("last", tabs=[tab("first", lastUsed=a), tab("second", lastUsed=b)])
    excluded = [tab("owner", ownerSessionId="a"), tab("shared", sharedSessionId="a"),
                tab("handoff", handoff=handoff("a")), tab("takeover", takeover=takeover("a"))]
    yield case("last", tabs=excluded)
    yield case("last", tabs=[*excluded, tab("", lastUsed=-3, ownerSessionId="")])
    yield from look_grid()
    yield look(tab(""), active="")
    yield look(tab(ownerSessionId="a", sharedSessionId="b", agentActive=True), canMove=True)
    part = [tab("zero", ownerSessionId="a"), tab("plain", ownerSessionId=""),
            tab("two", ownerSessionId="b"), tab("three", ownerSessionId="a", permission=True),
            tab("four", ownerSessionId="c"), tab("five", ownerSessionId="b")]
    other = [tab("remote", ownerSessionId="a"), tab("last", ownerSessionId="a")]
    for own, remote, active, collapsed in itertools.product(
            ([], part), ([], other), (None, "missing", "plain", "three", "remote"),
            ([], ["a"], ["a", "b"], ["c", "a", "b", "a"])):
        yield rows(own, remote, active, collapsed)
    yield rows([tab("", ownerSessionId="a"), tab("", ownerSessionId="a")], [], "", ["a"])
    large_group = [tab(f"grouped-{i}", ownerSessionId="a", permission=i == 499) for i in range(500)]
    large_plain = [tab(f"plain-{i}") for i in range(500)]
    yield rows(large_group, large_plain, "grouped-499", ["a"])
    yield rows(large_plain, large_group)
    yield case("last", tabs=[tab(f"negative-{i}", lastUsed=-1) for i in range(500)])


def random_cases(seed, count):
    rng = random.Random(seed)
    draw = rng.choice
    owners = [None, "", "a", "b", "c", "d", "missing", "묶음", "😀"]

    def item(id):
        return tab(id, title=draw(TITLES), url=draw(URLS), favicon=draw(ICONS),
                   lastUsed=rng.randrange(-8, 9), handoff=handoff(draw(owners)),
                   takeover=takeover(draw(owners), draw(("starting", "held"))),
                   ownerSessionId=draw(owners), sharedSessionId=draw(owners),
                   **{key: draw(BITS) for key in TAB_FLAGS})

    for _ in range(count):
        kind = draw(("name", "owners", "look", "last", "rows"))
        if kind in ("name", "owners"):
            yield case(kind, tab=item(""))
        elif kind == "look":
            yield look(item("tab"), active=draw([None, "tab", "other"]),
                       **{key: draw(BITS) for key in DEP_FLAGS})
        else:
            own = [item(f"own-{i}") for i in range(rng.randrange(25))]
            if kind == "last":
                for entry in own:
                    if draw(BITS):
                        entry.update(handoff=None, takeover=None, ownerSessionId="", sharedSessionId=None)
                yield case("last", tabs=own)
            else:
                remote = [item(f"remote-{i}") for i in range(rng.randrange(25))]
                yield rows(own, remote, draw([None, "", *(entry["id"] for entry in own + remote)]),
                           [owner for owner in owners if owner and draw(BITS)])


def perf_cells():
    sizes = (0, 1, 8, 32, 64, 128, 256, 500)

    def strip(n, groups):
        tabs = [tab(f"tab-{i}", ownerSessionId=f"group-{i % groups}" if groups and i % 5 else None,
                    permission=i % 11 == 0) for i in range(n)]
        collapsed = [f"group-{i}" for i in range(0, groups, 2)]
        return rows(tabs[:n // 2], tabs[n // 2:], "tab-2", collapsed)

    return {
        "strip_rows-S": [strip(n, groups) for n in sizes for groups in (0, 1, 4)],
        "strip_rows-M": [strip(n, groups) for n in sizes for groups in (8, 20, 40)],
        "last_user_tab-S": [case("last", tabs=[tab(str(i), lastUsed=i // 2 - n) for i in range(n)])
                            for n in sizes],
        "look_of-grid": list(look_grid()),
    }


def judge_command(copy, *args):
    return ["node", HERE / "judge.mjs", *(["--lair-copy", copy] if copy else []), *args]


def source_text(copy):
    if copy:
        return (copy / SOURCE).read_text(encoding="utf-8")
    return subprocess.check_output(["git", "-C", os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")), "show",
                                    f"{COMMIT}:{SOURCE}"], text=True)


def check_cuts(copy):
    cuts = json.loads(subprocess.check_output(judge_command(copy, "--print-cuts"), text=True))
    source = source_text(copy).split("\n")
    for piece in cuts:
        lines = piece.split("\n")
        assert lines and any(source[i:i + len(lines)] == lines for i in range(len(source))), lines[0]
    print(f"LMAP-O: {len(cuts)} cuts of consecutive lines at {COMMIT}")


def judge(copy, cases, name):
    payload = WORK / f"{name}.json"
    payload.write_text(json.dumps(cases), encoding="utf-8")
    result = subprocess.check_output(judge_command(copy, payload), text=True)
    answers = [row.split("\t") for row in result.splitlines()]
    if len(answers) != len(cases) or any(len(row) != 3 for row in answers):
        raise RuntimeError("malformed judge output")
    if any(spec != lair for spec, lair, _ in answers):
        raise RuntimeError("unexpected oracle difference")
    print(f"{name}: {len(cases)} cases, KD=0", flush=True)
    packets = WORK / f"{name}.txt"
    packets.write_text("".join(packet + "\n" for _, _, packet in answers), encoding="ascii")
    return packets, [spec for spec, _, _ in answers]


MUTANTS = (
    ("blank_title", "!string_eq(tab.title, \"about:blank\") {", "true {"),
    ("url_instead_of_host", "Name::Host(copy_text(tab.host))", "Name::Host(copy_text(tab.url))"),
    ("owners_skip_shared", "ids = append_owner(move ids, tab.shared);", ""),
    ("owners_swap", "ids = append_owner(move ids, tab.handoff);\n  ids = append_owner(move ids, tab.takeover);", "ids = append_owner(move ids, tab.takeover);\n  ids = append_owner(move ids, tab.handoff);"),
    ("owners_keep_empty", "if len(text) > 0 { return vec_push", "if len(text) >= 0 { return vec_push"),
    ("last_tie_last", "later = tab.last_used > used", "later = tab.last_used >= used"),
    ("last_as_owner", "return !nonempty(tab.handoff) && !nonempty(tab.takeover)", "return !nonempty(tab.handoff)"),
    ("look_sharer_over_owner", "let sharer: bool = !owner &&", "let sharer: bool ="),
    ("look_drag_owner", "draggable: deps.can_move && !nonempty(tab.owner)", "draggable: deps.can_move"),
    ("look_favicon_prefix", "text[4] == 58", "text[4] != 58"),
    ("look_handoff_precedence", "take_badge: !handoff && tab.has_take", "take_badge: tab.has_take"),
    ("look_ignore_muted", "sound: deps.can_mute && (tab.audible || tab.muted)", "sound: deps.can_mute && tab.audible"),
    ("look_engine_colour", "if tab.agent_active { ec = who.sharer_engine; }", "if tab.agent_active { ec = Engine::Other; }"),
    ("head_perm_first_only", "perm = perm || member.permission;", "perm = perm;"),
    ("head_count_first_only", "n = n + 1;", "n = n;"),
    ("collapsed_drop_active", "(!folded || id_is(active, member.id))", "!folded"),
    ("part_separator_or", "if len(own) > 0 && len(remote) > 0 {", "if len(own) > 0 || len(remote) > 0 {"),
    ("visible_skip_groups", "if row.kind == EKind::TabAt { out", "if row.kind == EKind::TabAt && !row.grouped { out"),
)

def structure():
    pattern = r"^(pub )?fn (\w+)"
    pruv = re.findall(pattern, (HERE / "root.pruv").read_text(), re.M)
    hand = re.findall(pattern, (HERE / "hand/tabstrip.rs").read_text(), re.M)
    print(f"structure: {len(pruv)} functions, {sum(bool(pub) for pub, _ in pruv)} pub, diff = {int(pruv != hand)}")
    if pruv != hand:
        print(f"pruv {pruv}\nhand {hand}")
    return pruv != hand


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
                    .replace("@HAND@", str(HERE / "hand/tabstrip.rs")))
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


def measure(binary, rounds, calls, packets, lane):
    output = WORK / "perf-result.json"
    with output.open("w") as stream:
        pid = os.fork()
        if pid == 0:
            try:
                os.chdir(WORK)
                os.dup2(stream.fileno(), 1)
                os.execv(binary, [str(binary), "perf", str(packets), str(rounds), str(calls), lane])
            finally:
                os._exit(127)
        _, status, usage = os.wait4(pid, 0)
    if os.waitstatus_to_exitcode(status):
        raise RuntimeError(f"smoke child failed: {packets.stem}/{lane}, status {status}")
    rss = usage.ru_maxrss // 1024 if sys.platform == "darwin" else usage.ru_maxrss
    return dict(json.loads(output.read_text()), max_rss_kib=rss)


def perf(g, copy, rounds, calls):
    binaries = {}
    for backend in ("rust", "llvm"):
        binary, error = build(g, backend, HERE / "root.pruv", f"rs_{backend}")
        if error:
            raise RuntimeError(f"rs/{backend}: {error}")
        binaries[backend] = binary
    print(f"smoke, platform={sys.platform}, rounds={rounds}, calls={calls}")
    rows = {}
    over = []
    failed = False
    for cell, cases in perf_cells().items():
        packets, expected = judge(copy, cases, f"perf-{cell}")
        for backend, binary in binaries.items():
            differences = compare(binary, packets, expected)
            if differences:
                raise RuntimeError(f"{cell}/rs/{backend}: {len(differences)} differences")
        hand = measure(binaries["rust"], rounds, calls, packets, "hand")
        rows[cell] = {"hand": hand}
        print(cell, "hand", json.dumps(hand))
        for backend, binary in binaries.items():
            lane = f"rs/{backend}"
            row = measure(binary, rounds, calls, packets, "pruv")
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
        boundary = list(boundaries())
        cases = boundary + list(random_cases(args.seed, args.random))
        counts = Counter(case["k"] for case in cases)
        print(f"{len(boundary)} boundary + {args.random} random (seed {args.seed}): {dict(counts)}")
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
