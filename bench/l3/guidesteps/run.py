#!/usr/bin/env python3
"""Check the pinned Lair guide and run proof mutants and perf smoke."""
import argparse
from collections import Counter
from itertools import product
import json
import os
from pathlib import Path
from random import Random
import re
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
GEOMETRY = frozenset(("W", "V"))
LG26 = "f64 (P18a) needs the Rust backend"
MUTANTS = (
    ("count_max", "{ return 6; }", "{ return 5; }"),
    ("count_min", "return n >= 1", "return n > 1"),
    ("text_max", "text_len > 160", "text_len > 161"),
    ("text_edge", "text_len > 160", "text_len >= 160"),
    ("keep_empty", "text_len != 0", "text_len == 0"),
    ("missing_id", '_ if string_eq(target, "settings.remote") => { return true; }', ""),
    ("accept_unknown", "_ => { return false; }", "_ => { return true; }"),
    ("validation_order",
     "  if !known_target(target) { return StepVerdict::UnknownTarget; }\n"
     "  if text == TextFact::NotString { return StepVerdict::Bad; }",
     "  if text == TextFact::NotString { return StepVerdict::Bad; }\n"
     "  if !known_target(target) { return StepVerdict::UnknownTarget; }"),
    ("window_right", "rect.left + rect.width > 0.0", "rect.left + rect.width >= 0.0"),
    ("window_bottom", "rect.top + rect.height > 0.0", "rect.top + rect.height >= 0.0"),
    ("view_window_edge", "x <= win_w", "x < win_w"),
    ("view_center", "rect.width / 2.0", "rect.width"),
    ("clip_left", "x >= bounds.left", "x > bounds.left"),
    ("clip_bottom", "y <= bounds.top + bounds.height", "y < bounds.top + bounds.height"),
    ("clip_ignored", "return x >= bounds.left && x <= bounds.left + bounds.width\n"
     "          && y >= bounds.top && y <= bounds.top + bounds.height;", "return true;"),
    ("no_clip", "None => { return true; }", "None => { return false; }"),
)


def run(command, *, payload=None, check=True):
    result = subprocess.run(list(map(str, command)), cwd=HERE, input=payload,
                            text=True, capture_output=True, timeout=240)
    if check and result.returncode:
        raise RuntimeError(f"{command}\n{result.stdout}\n{result.stderr}")
    return result


def generate():
    cases = []

    def add(op, *args):
        cases.append({"op": op, "args": args})

    pin = json.loads(PIN.read_text(encoding="utf-8"))
    table = pin["src/shared/guide-targets.ts"]["15:38"][1:-1]
    known = [re.match(r"  '([^']+)':", line)[1] for line in table]
    targets = [*known, "unknown", "", "constructor", "__proto__", "toString", "Settings",
               "settings ", "가이드", "settings\0"]
    facts = [None, False, "", "a", "a" * 160, "a" * 161, "😀" * 80, "😀" * 80 + "a"]

    add("B")
    for n in range(9):
        add("C", n)
    for target, extra, string, kind in product(targets, (False, True), (False, True), range(6)):
        record = {"target": target if string else 42}
        if extra:
            record["other"] = True
        if kind:
            record["text"] = facts[kind]
        add("S", record)
    for record in ({}, {"text": "hello"}, {"target": None}, {"target": []}, {"target": "send", "text": None},
                   {"target": "send", "text": facts[6]}, {"target": "send", "text": facts[7]},
                   {"target": "send", "text": "\ud800"}):
        add("S", record)

    clip = [2, 3, 5, 6]
    rects = (
        [-2, 4, 2, 1], [4, -2, 1, 2], [10, 4, 2, 1], [4, 10, 1, 2],
        [-2, 4, 3, 1], [9, 4, 3, 1], [4, -2, 1, 3], [4, 9, 1, 3],
        [0, 0, 0, 0], [10, 10, 0, 0], [4, 4, 0, 0], [5, 5, -2, -2],
        [2, 2, -3, 3], [1.75, 4.5, .5, 1], [6.75, 4.5, .5, 1],
        [3.5, 2.75, 1, .5], [3.5, 8.75, 1, .5], [1.5, 4, .5, 2],
        [7, 4, .5, 2], [4, 2.5, 2, .5], [4, 9, 2, .5], [1, 1, 2, 2],
    )
    for rect in rects:
        add("W", rect, None, 10, 10)
        for bounds in (None, clip, [-10, -10, 30, 30], [4, 4, 0, 0], [7, 9, -5, -6]):
            add("V", rect, bounds, 10, 10)
    rng = Random(514252)
    for _ in range(140):
        w, h = (rng.randrange(1, 81) / 4 for _ in range(2))
        rect = [rng.randrange(-24, 65) / 4 for _ in range(4)]
        bounds = rng.choice([None, [rng.randrange(-24, 65) / 4 for _ in range(4)]])
        add("W", rect, None, w, h)
        add("V", rect, bounds, w, h)
        target = rng.choice(targets + [rng.randrange(100), None])
        length = rng.choice([0, 1, 159, 160, 161, rng.randrange(210)])
        record = {"target": target, "text": rng.choice(["é" * length, "😀" * length, 0, {}, None])}
        if rng.randrange(5) == 0:
            record["extra"] = 0
        add("S", record)
    return cases


def tokens(case):
    op, args = case["op"], case["args"]
    if op == "B":
        return op
    if op == "C":
        return f"{op}\t{args[0]}"
    if op == "S":
        record = args[0]
        target = record.get("target")
        text = record.get("text")
        kind = "absent" if "text" not in record else "string" if isinstance(text, str) else "nonstring"
        length = len(text.encode("utf-16-le", errors="surrogatepass")) // 2 if kind == "string" else 0
        extra = bool(record.keys() - {"target", "text"})
        is_string = isinstance(target, str)
        return "\t".join((op, str(extra).lower(), str(is_string).lower(), kind, str(length),
                          target if is_string else ""))
    rect, clip, w, h = args
    fields = [op, w, h, *rect]
    if op == "V":
        fields.extend(["no-clip"] if clip is None else ["clip", *clip])
    return "\t".join(map(str, fields))


def oracle(scratch, lair_copy):
    cases = generate()
    path = scratch / "cases.json"
    path.write_text(json.dumps(cases, allow_nan=False), encoding="utf-8")
    lines = run(["node", HERE / "judge.mjs", PIN, lair_copy, path]).stdout.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"Judge returned {len(lines)} results for {len(cases)} cases")
    pinned, expected = [], []
    for case, line in zip(cases, lines):
        if case["op"] == "V":
            original, spec = line.split("\t")
        else:
            original = spec = line
        pinned.append(original)
        expected.append(spec)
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

    def compile_pruv(path):
        command = [compiler, path, "--manifest", path.with_name("pruv.json"), "--backend", backend]
        if backend == "llvm":
            command.extend(["--emit", "ll", "-o", ir, "--rust-bindings", binding])
        else:
            command.extend(["--emit", "rs", "-o", binding])
        return run(command, check=False)

    geometry = True
    result = compile_pruv(root)
    if result.returncode and backend == "llvm" and any(
        item.get("stage") == "codegen" and item.get("code") == "unsupported_type"
        and item.get("message") == LG26 for item in diagnostics(result.stderr + result.stdout)
    ):
        print(f"rs/llvm geometry hand-only (LG-26): {result.stderr.strip() or result.stdout.strip()}",
              flush=True)
        geometry = False
        scalar, marker, _ = root.read_text(encoding="utf-8").partition("\npub struct Rect ")
        if not marker:
            raise RuntimeError("Geometry section marker is missing")
        root = folder / "root.pruv"
        root.write_text(scalar + "\n", encoding="utf-8")
        shutil.copyfile(HERE / "pruv.json", root.with_name("pruv.json"))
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
                    .replace("@HAND@", str(HERE / "hand/guidesteps.rs")), encoding="utf-8")
    executable = folder / "runner"
    cfg = ["--cfg", "pruv_geometry"] if geometry else []
    run([rustc, "--edition=2021", "-O", *cfg, main, "-o", executable, *extra])
    return executable, geometry, ""


def compare(executable, geometry, data, *, mutant=False):
    cases, _, expected, payload = data
    actual = run([executable, "cases"], payload=payload).stdout.splitlines()
    if len(actual) != len(cases):
        raise RuntimeError(f"Runner returned {len(actual)} results for {len(cases)} cases")
    differences = []
    for case, want, line in zip(cases, expected, actual):
        hand, pruv = line.split("\t")
        if not mutant and hand != want:
            differences.append(("hand", case, want, hand))
        port = want if geometry or case["op"] not in GEOMETRY else "-"
        if pruv != port:
            differences.append(("pruv", case, port, pruv))
    return differences


def cases_mode(scratch, data):
    cases, pinned, expected, _ = data
    counts = Counter(case["op"] for case in cases)
    known = sum(a != b for a, b in zip(pinned, expected))
    failed = False
    for backend in ("rust", "llvm"):
        executable, geometry, error = build(backend, scratch / backend)
        if error:
            raise RuntimeError(error)
        diff = compare(executable, geometry, data)
        skipped = 0 if geometry else sum(counts[op] for op in GEOMETRY)
        print(f"rs/{backend}: {len(cases)} hand, {len(cases) - skipped} port, {skipped} hand-only, "
              f"{len(diff)} unexplained differences, {known} known Lair inView differences "
              f"({known if geometry else 0} Pruv)", flush=True)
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
    print(f"Mutants killed: {killed}/{len(MUTANTS)}")
    return killed != len(MUTANTS)


def ratio(hand, pruv):
    return f"{pruv / hand:.6f}x" if hand else "1.000000x (0/0)" if not pruv else "inf"


def smoke_sample(executable, cell, lane, rounds):
    return tuple(map(int, run([executable, "perf", cell, lane, rounds]).stdout.split()))


def perf_mode(scratch, rounds):
    print(f"Perf smoke: {rounds} rounds, 1M calls/round; Pruv/hand; ns and Rust allocation count")
    for backend in ("rust", "llvm"):
        executable, geometry, error = build(backend, scratch / backend)
        if error:
            raise RuntimeError(error)
        for cell in ("step_verdict", "in_view", "steps_count_ok"):
            h_ns, h_alloc, h_check = smoke_sample(executable, cell, "hand", rounds)
            if cell == "in_view" and not geometry:
                print(f"rs/{backend} {cell}: hand={h_ns} ns/{h_alloc} allocs, Pruv hand-only (LG-26)")
                continue
            p_ns, p_alloc, p_check = smoke_sample(executable, cell, "pruv", rounds)
            if h_check != p_check:
                raise RuntimeError(f"Smoke checksum mismatch: {backend}/{cell}: {h_check} != {p_check}")
            print(f"rs/{backend} {cell}: time={ratio(h_ns, p_ns)} ({h_ns}/{p_ns} ns hand/Pruv), "
                  f"memory={ratio(h_alloc, p_alloc)} ({h_alloc}/{p_alloc} allocs hand/Pruv)", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("cases", "mutants", "perf"))
    parser.add_argument("--lair-copy", type=lambda value: Path(value).resolve(), default=HERE / "_lair")
    parser.add_argument("--rounds", type=int, default=7)
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    with tempfile.TemporaryDirectory(prefix=".guidesteps-", dir=HERE) as temp:
        scratch = Path(temp)
        os.environ["TMPDIR"] = temp
        os.environ["LC_ALL"] = "C"
        tempfile.tempdir = temp
        if args.mode == "perf":
            return perf_mode(scratch, args.rounds)
        data = oracle(scratch, args.lair_copy)
        return cases_mode(scratch, data) if args.mode == "cases" else mutants_mode(scratch, data)


if __name__ == "__main__":
    sys.exit(main())
