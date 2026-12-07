#!/usr/bin/env python3
"""Check the pinned Lair suspendBlock (tab-revive.ts) and run proof mutants and perf smoke."""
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
CELLS = ("suspend_block", "gone_tiny")
FIELDS = [["closed", "b"], ["suspended", "b"], ["contents_gone", "b"], ["shown", "b"], ["visible", "b"], ["last_shown", "b"], ["starting", "b"], ["reviving", "b"], ["opening", "b"], ["not_web_url", "b"], ["calls", "n"], ["active", "n"], ["running", "n"], ["has_run", "b"], ["has_guard", "b"], ["human", "b"], ["takeover", "b"], ["user_turn", "b"], ["handoff", "b"], ["dialog", "b"], ["dialog_callback", "b"], ["certificate", "b"], ["picking", "b"], ["pick_busy", "b"], ["pick_timer", "b"], ["board_area", "b"], ["remote_lease", "b"], ["parked", "b"], ["parking", "b"], ["capturing", "n"], ["downloads", "n"], ["loading", "b"], ["contents_loading", "b"], ["audible", "b"], ["contents_audible", "b"], ["media", "b"], ["dispatching", "n"], ["focused", "b"], ["has_typed", "b"], ["typed_doc", "n"], ["doc", "n"]]
BOOLS = [n for n, k in FIELDS if k == "b"]
COUNTS = [n for n, k in FIELDS if k == "n"]


def group_mutants(source):
    """Every adjacent swap of two check groups: the check order is the meaning."""
    start = source.index("pub fn suspend_block")
    body = source.index("  if f.closed", start)
    end = source.index("  return None::<SuspendBlock>;", body)
    lines = source[body:end].rstrip("\n").split("\n")
    groups, current = [], []
    for line in lines:
        current.append(line)
        if line.rstrip().endswith("}"):
            groups.append("\n".join(current))
            current = []
    assert not current and len(groups) == 9, len(groups)
    names = ("gone", "visible", "opening", "agent_call", "human_turn", "remote_lease", "capture", "page_busy", "input")
    for i in range(8):
        old = groups[i] + "\n" + groups[i + 1]
        new = groups[i + 1] + "\n" + groups[i]
        yield f"swap_{names[i]}_{names[i + 1]}", old, new


OPERANDS = (
    ("drop_suspended", "f.closed || f.suspended || f.contents_gone", "f.closed || f.contents_gone"),
    ("drop_last_shown", "f.shown || f.visible || f.last_shown", "f.shown || f.visible"),
    ("not_web_url_is_gone", "f.starting || f.reviving || f.opening || f.not_web_url", "f.starting || f.reviving || f.opening"),
    ("calls_over_one", "f.calls > 0 ||", "f.calls > 1 ||"),
    ("running_ignored", " || f.running > 0", ""),
    ("drop_guard", " || f.has_guard", ""),
    ("pick_timer_ignored", "|| f.pick_timer ||", "||"),
    ("capturing_over_one", "f.capturing > 0", "f.capturing > 1"),
    ("audible_ignored", "|| f.audible ||", "||"),
    ("media_is_input", "|| f.contents_audible || f.media {", "|| f.contents_audible {"),
    ("typed_unequal", "f.typed_doc == f.doc", "f.typed_doc != f.doc"),
    ("typed_without_flag", "(f.has_typed && f.typed_doc == f.doc)", "f.typed_doc == f.doc"),
    ("dispatching_over_one", "f.dispatching > 0", "f.dispatching > 1"),
    ("none_is_input", "return None::<SuspendBlock>;", "return Some::<SuspendBlock>(SuspendBlock::Input);"),
)


def mutants(source):
    yield from group_mutants(source)
    yield from OPERANDS


def run(command, *, payload=None, check=True):
    result = subprocess.run(list(map(str, command)), cwd=HERE, input=payload,
                            text=True, capture_output=True, timeout=240)
    if check and result.returncode:
        raise RuntimeError(f"{command}\n{result.stdout}\n{result.stderr}")
    return result


def fact_set(rng, **on):
    f = {name: 0 for name, _ in FIELDS}
    f.update(on)
    f["gone_style"] = rng.randrange(2)
    return f


def generate():
    rng = Random(918273)
    sets = [fact_set(rng)]
    # every single fact alone, with the value classes of a count
    for name in BOOLS:
        sets.append(fact_set(rng, **{name: 1}))
    for name in COUNTS:
        for value in (1, 2, 7, 2**32 - 1):
            sets.append(fact_set(rng, **{name: value}))
    # a typed document equal to / different from the document, with and without the flag
    for has, typed, doc in ((1, 5, 5), (1, 5, 6), (0, 5, 5), (1, 0, 0), (0, 0, 0), (1, 2**32 - 1, 2**32 - 1), (1, 0, 2**32 - 1)):
        sets.append(fact_set(rng, has_typed=has, typed_doc=typed, doc=doc))
    # every pair of facts: this is where a swapped check order shows
    for a in range(len(FIELDS)):
        for b in range(a + 1, len(FIELDS)):
            on = {}
            for index in (a, b):
                name, kind = FIELDS[index]
                on[name] = 1 if kind == "b" else rng.choice((1, 3))
            sets.append(fact_set(rng, **on))
    # random sets: each fact on with a probability that moves between sets
    for _ in range(4000):
        p = rng.choice((0.02, 0.05, 0.1, 0.3))
        on = {}
        for name, kind in FIELDS:
            if rng.random() < p:
                on[name] = 1 if kind == "b" else rng.choice((1, 2, 5, 2**32 - 1))
        if rng.random() < 0.3:
            on["typed_doc"] = on["doc"] = rng.randrange(4)
            on["has_typed"] = 1
        sets.append(fact_set(rng, **on))
    return [{"f": {k: (bool(v) if k in BOOLS else v) for k, v in f.items() if k != "gone_style"} | {"gone_style": bool(f["gone_style"])},
             "line": "\t".join(str(f[name]) for name, _ in FIELDS)} for f in sets]


def oracle(scratch, lair_copy):
    cases = generate()
    path = scratch / "cases.json"
    path.write_text(json.dumps(cases, allow_nan=False), encoding="utf-8")
    expected = run(["node", HERE / "judge.mjs", PIN, lair_copy, path]).stdout.splitlines()
    if len(expected) != len(cases):
        raise RuntimeError(f"Judge returned {len(expected)} results for {len(cases)} cases")
    return cases, expected, "\n".join(case["line"] for case in cases) + "\n"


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
                    .replace("@HAND@", str(HERE / "hand/suspendblock.rs")), encoding="utf-8")
    executable = folder / "runner"
    cfg = []
    run([rustc, "--edition=2021", "-O", *cfg, main, "-o", executable, *extra])
    return executable, geometry, ""


def compare(executable, geometry, data, *, mutant=False):
    cases, expected, payload = data
    actual = run([executable, "cases"], payload=payload).stdout.splitlines()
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
    counts = Counter(expected)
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
    print("Cases by result:", dict(sorted(counts.items())))
    return failed


def mutants_mode(scratch, data):
    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    killed = total = 0
    for name, old, new in mutants(source):
        total += 1
        if source.count(old) != 1:
            raise RuntimeError(f"Stale mutant {name}")
        executable, geometry, error = build("rust", scratch / name, source.replace(old, new, 1))
        if any(d.get("stage") == "verify" and d.get("code") == "ensures" for d in diagnostics(error)):
            status = "killed by postcondition"
            killed += 1
        elif error:
            status = f"build failure (uncounted): {error}"
        else:
            diff = compare(executable, geometry, data, mutant=True)
            status = f"killed by {len(diff)} cases" if diff else "SURVIVED"
            killed += bool(diff)
        print(f"{name}: {status}", flush=True)
    print(f"Mutants killed: {killed}/{total}")
    return killed != total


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
    print(f"Perf smoke: {rounds} rounds, 1M calls/round; Pruv/hand; ns and Rust allocation count")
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
    with tempfile.TemporaryDirectory(prefix=".suspendblock-", dir=HERE) as temp:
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
