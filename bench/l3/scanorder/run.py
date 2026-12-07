#!/usr/bin/env python3
"""Check the pinned Lair scan order and run proof mutants and perf smoke."""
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
# Not listed: flipping the row-versus-group branch of item_before. Groups are appended after every row, so the sort
# never compares a row against a later group and the mutant is equivalent (recorded in NOTES).
MUTANTS = (
    ("follow_gone", "if state == ScanState::Gone { return Follow::Stop; }", "if state == ScanState::Gone { return Follow::Idle; }"),
    ("follow_paused", "{ return Follow::Paused; }", "{ return Follow::Running; }"),
    ("follow_more", "if more { return Follow::FullPage; }", "if more && state != ScanState::Paused { return Follow::FullPage; }"),
    ("status_empty", "rows == 0 { return StatusKind::Empty; }", "rows <= 1 { return StatusKind::Empty; }"),
    ("status_pending", "!pending_more && rows == 0", "rows == 0"),
    ("status_error", "  if phase == Phase::Error { return StatusKind::Error; }\n  if phase == Phase::Starting",
     "  if phase == Phase::Starting"),
    ("status_cancelled", "{ return StatusKind::Cancelled; }", "{ return StatusKind::Done; }"),
    ("selectable_lair", "lair_count >= total", "lair_count > total"),
    ("selectable_automated", "other != Other::Normal && other != Other::Automated", "other != Other::Normal"),
    ("selectable_engines", "uninstalled == engines", "uninstalled > 0"),
    ("total_negative", "if c > 0 {", "if c > 1 {"),
    ("row_missing_stamp", "if has_ts[a] != has_ts[b] { return has_ts[a]; }", "if has_ts[a] != has_ts[b] { return has_ts[b]; }"),
    ("row_stamp_dir", "return ts[a] > ts[b]; }\n  return str_cmp", "return ts[a] < ts[b]; }\n  return str_cmp"),
    ("row_id_dir", "vec_get::<String>(ids, i64(b))) < 0;\n}\n\n/// Number", "vec_get::<String>(ids, i64(b))) > 0;\n}\n\n/// Number"),
    ("key_count_two", "key_count(repo_keys, has_repo, other, key) < 2", "key_count(repo_keys, has_repo, other, key) < 3"),
    ("children_other", "if !other[i] && has_repo[i] && string_eq(vec_get::<String>(repo_keys, i64(i)), key) {\n      out",
     "if has_repo[i] && string_eq(vec_get::<String>(repo_keys, i64(i)), key) {\n      out"),
    ("others_filter", "    if other[i] {\n      out", "    if !other[i] {\n      out"),
    ("group_two", "grouped = vec_get::<i64>(count, found) >= 2;", "grouped = vec_get::<i64>(count, found) >= 3;"),
    ("group_item_two", "if vec_get::<i64>(count, s) >= 2 {", "if vec_get::<i64>(count, s) >= 3 {"),
    ("head_newest", "if row_before(ids, ts, has_ts, i, usize(at)) {", "if !row_before(ids, ts, has_ts, i, usize(at)) {"),
    ("group_prefix", "id[1] != 58", "id[1] != 59"),
    ("group_group", "return str_cmp(vec_get::<String>(repo_keys, i64(ra)), vec_get::<String>(repo_keys, i64(rb))) < 0; }",
     "return str_cmp(vec_get::<String>(repo_keys, i64(ra)), vec_get::<String>(repo_keys, i64(rb))) > 0; }"),
    ("group_row", "return group_cmp(vec_get::<String>(repo_keys, i64(ra)), vec_get::<String>(ids, i64(rb))) < 0;",
     "return group_cmp(vec_get::<String>(repo_keys, i64(ra)), vec_get::<String>(ids, i64(rb))) > 0;"),
    ("item_stamp", "if has_ts[ra] && ts[ra] != ts[rb] { return ts[ra] > ts[rb]; }", "if has_ts[ra] && ts[ra] != ts[rb] { return ts[ra] < ts[rb]; }"),
)
STATES = ("running", "paused", "done", "cancelled", "gone")
PHASES = ("idle", "starting", "live", "error")
OTHERS = (None, "temporary", "missing", "automated", "unknown")


def run(command, *, payload=None, check=True):
    result = subprocess.run(list(map(str, command)), cwd=HERE, input=payload,
                            text=True, capture_output=True, timeout=600)
    if check and result.returncode:
        raise RuntimeError(f"{command}\n{result.stdout}\n{result.stderr}")
    return result


def row(id, ts=None, other=None, repo=None):
    return {"id": id, "ts": ts, "other": other, "repo": None if repo is None else {"key": repo}}


def generate():
    cases = []

    def add(op, *args):
        cases.append({"op": op, "args": args})

    for state in STATES:
        for more in (False, True):
            add("F", state, more)
    for phase in PHASES:
        for state in (None, *STATES):
            for more in (False, True):
                for size in (0, 1, 3):
                    add("K", phase, state, more, size)
    engine_sets = (
        [], [(2, True)], [(2, False)], [(2, None)], [(1, True), (1, False)], [(0, False)],
        [(3, False), (3, False)], [(5, True), (5, None)], [(0, True)], [(4, None), (0, False), (1, False)],
    )
    for other in OTHERS:
        for lair in (0, 1, 2, 3, 5):
            for engines in engine_sets:
                add("L", other, lair, [{"count": c, "installed": i} for c, i in engines])
    for counts in ([], [0], [7], [1, 2, 3], [0, 0, 0], [2 ** 40], [2 ** 40, 2 ** 40, 1], list(range(100)),
                   [10 ** 6] * 1024):
        add("T", counts)
    rng = Random(20261207)
    for _ in range(20):
        add("T", [rng.choice([0, 1, rng.randrange(10 ** 9), rng.randrange(2 ** 40)]) for _ in range(rng.randrange(40))])

    ts_pool = [None, 0, 1, 5, 5, 9, 10 ** 12, 2 ** 53 - 1, -7]
    ids_pool = ["a", "b", "ab", "B", "é", "z", "Z", "0", "", "g:", "g:/r1", "g:/r2", "g", "\uffff", "\U0001f600", "\u00e9a",
                "a\U0001f600", "a\uffff", "\U00010000", "\ue000", "g:/r1\u0000", "s p"]
    repos = ["/r1", "/r2", "/r3", "/r1\u0000", "é", "\uffff", "\U0001f600", "", "/"]
    fixed = (
        [],
        [row("a")],
        [row("a", 1, "unknown")],
        [row("a", 1, None, "/r1"), row("b", 2, None, "/r1")],
        [row("a", 1, None, "/r1"), row("b", 2, None, "/r2")],
        [row("a", 1, None, "/r1"), row("b", 1, None, "/r1"), row("c", 1, None, "/r1")],
        [row("a", None, None, "/r1"), row("b", None, None, "/r1")],
        [row("g:/r1", 5), row("x", 5, None, "/r1"), row("y", 5, None, "/r1")],
        [row("g:/r1", 5), row("g:/r1\u0000", 5), row("x", 5, None, "/r1"), row("y", 5, None, "/r1\u0000"),
         row("z", 5, None, "/r1\u0000")],
        [row("g:/r0", 5), row("g:/r2", 5), row("x", 5, None, "/r1"), row("y", 5, None, "/r1"),
         row("g;", 5), row("g", 5), row("h", 5)],
        [row("\U0001f600", 3), row("\uffff", 3)],
        [row("a", 3, None, "\U0001f600"), row("b", 3, None, "\U0001f600"), row("c", 3, None, "\uffff"),
         row("d", 3, None, "\uffff"), row("g:\uffff", 3), row("g:\U0001f600", 3)],
        [row("o1", 1, "temporary", "/r1"), row("o2", 2, "missing", "/r1"), row("m", 3, None, "/r1"),
         row("n", 1, None, "/r1"), row("o0", None, "automated"), row("o3", 2, "unknown")],
    )
    for rows in fixed:
        add("O", rows)
    for _ in range(300):
        n = rng.choice([0, 1, 2, 3, 5, 8, 12, 20])
        ids = rng.sample(ids_pool, min(n, len(ids_pool)))
        ids += [f"x{rng.randrange(1000)}" for _ in range(n - len(ids))]
        rows = [row(id, rng.choice(ts_pool), rng.choice([None, None, None, "temporary", "missing", "automated", "unknown"]),
                    rng.choice([None, *repos])) for id in ids]
        add("O", rows)
    for n in (100, 200):
        add("O", [row(f"s{rng.randrange(10 ** 6):06}-{k}", rng.choice(ts_pool), rng.choice([None] * 8 + ["missing"]),
                      rng.choice([None, "/r1", "/r2", "/r3", "/r4"])) for k in range(n)])
    return cases


def hexed(text):
    return "x" + text.encode("utf-8").hex()


def tokens(case):
    op, args = case["op"], case["args"]
    if op == "F":
        return f"F\t{args[0]}\t{int(args[1])}"
    if op == "K":
        phase, state, more, size = args
        return f"K\t{phase}\t{int(state is not None)}\t{state or 'done'}\t{int(more)}\t{size}"
    if op == "L":
        other, lair, engines = args
        total = sum(e["count"] for e in engines)
        gone = sum(e["installed"] is False for e in engines)
        return f"L\t{other or 'normal'}\t{lair}\t{total}\t{len(engines)}\t{gone}"
    if op == "T":
        return "\t".join(["T", *map(str, args[0])])
    rows = args[0]
    fields = ["O", str(len(rows))]
    for r in rows:
        fields += [hexed(r["id"]), "-" if r["repo"] is None else hexed(r["repo"]["key"]),
                   str(int(r["other"] is not None)), "-" if r["ts"] is None else str(r["ts"])]
    return "\t".join(fields)


def oracle(scratch, lair_copy):
    cases = generate()
    path = scratch / "cases.json"
    path.write_text(json.dumps(cases, allow_nan=False), encoding="utf-8")
    lines = run(["node", HERE / "judge.mjs", PIN, lair_copy, path]).stdout.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"Judge returned {len(lines)} results for {len(cases)} cases")
    pinned, expected = [], []
    for case, line in zip(cases, lines):
        if case["op"] == "O":
            original, spec = line.split("\t")
        else:
            original = spec = line.lower() if case["op"] == "K" else line
        pinned.append(original)
        expected.append(spec if case["op"] != "K" else spec)
    return cases, pinned, expected, "\n".join(map(tokens, cases)) + "\n"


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
                    .replace("@HAND@", str(HERE / "hand/scanorder.rs")), encoding="utf-8")
    executable = folder / "runner"
    run([rustc, "--edition=2021", "-O", main, "-o", executable, *extra])
    return executable, ""


def compare(executable, data, *, mutant=False):
    cases, _, expected, payload = data
    actual = run([executable, "cases"], payload=payload).stdout.splitlines()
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
    cases, pinned, expected, _ = data
    counts = Counter(case["op"] for case in cases)
    known = sum(a != b for a, b in zip(pinned, expected))
    failed = False
    for backend in ("rust", "llvm"):
        executable, error = build(backend, scratch / backend)
        if error:
            raise RuntimeError(error)
        diff = compare(executable, data)
        print(f"rs/{backend}: {len(cases)} hand, {len(cases)} port, {len(diff)} unexplained differences, "
              f"{known} known Lair UTF-16 id-order differences", flush=True)
        for item in diff[:8]:
            print(item, flush=True)
        failed |= bool(diff)
    print("Cases by entry:", dict(sorted(counts.items())))
    return failed


def mutants_mode(scratch, data):
    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    killed = 0
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise RuntimeError(f"Stale mutant {name}")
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
        for cell in ("rebuild_order", "follow_delay", "selectable", "status_kind", "total_of"):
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
    with tempfile.TemporaryDirectory(prefix=".scanorder-", dir=HERE) as temp:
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
