#!/usr/bin/env python3
"""LMAP-RF Node oracle, two rs backends, proof/output mutants and Linux smoke."""
import argparse
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import statistics
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto

COMMIT = "5f14b25b"
LAIR = Path(os.environ.get("LAIR_REPO", Path.home() / "Projects/lair"))
RANGES = {
    "src/shared/automation-ops.ts": [(6, 6), (15, 19), (21, 21)],
    "src/shared/browser-site-data.ts": [(2, 2)],
    "src/desktop/browser/task-ops.ts": [(31, 34), (36, 68), (100, 105), (166, 167), (303, 311)],
}
LOCAL_COPIES = {
    "src/shared/automation-ops.ts": "AUTOMATION_OPS_SRC.ts",
    "src/desktop/browser/task-ops.ts": "TASKOPS_SRC.ts",
}
BACKENDS = ("rust", "llvm")
MUTANTS = [
    ("selector_count", "selectors.count <= 200", "selectors.count < 200"),
    ("selector_length", "selectors.max_len <= 1000", "selectors.max_len < 1000"),
    ("attribute_count", "attrs.count <= 20", "attrs.count < 20"),
    ("attribute_length", "attrs.max_len <= 100", "attrs.max_len < 100"),
    ("read_limit", "count(limit, 500)", "count(limit, 501)"),
    ("click_index", "equal(index, -1)", "equal(index, -2)"),
    ("zero_wait", "&& !equal(timeout, 0)", ""),
    ("fetch_body", "return n <= 1048576;", "return n < 1048576;"),
    ("result_size", "return size <= 262144;", "return size < 262144;"),
    ("outcome_match", "return Outcome::Ambiguous(n);", "return Outcome::NotFound;"),
    ("fixed_deadline", "i64(f64_floor(deadline))", "0"),
]


def run(argv, *, data=None, check=True):
    result = subprocess.run(list(map(str, argv)), input=data, text=True,
                            capture_output=True, timeout=240, cwd=HERE)
    if check and result.returncode:
        raise SystemExit(f"exit {result.returncode}: {argv}\n{result.stdout}{result.stderr}")
    return result


def source_text(source, lair_copy):
    if lair_copy:
        return (lair_copy / source).read_text(encoding="utf-8")
    if source in LOCAL_COPIES:
        return (HERE / LOCAL_COPIES[source]).read_text(encoding="utf-8")
    return run(["git", "-C", LAIR, "show", f"{COMMIT}:{source}"]).stdout


def oracle_file(out, lair_copy):
    pins = json.loads((HERE / "source-lines.json").read_text(encoding="utf-8"))
    pieces = []
    for source, ranges in RANGES.items():
        lines = source_text(source, lair_copy).split("\n")
        for start, end in ranges:
            assert end <= len(lines), (source, end)
            picked = lines[start-1:end]
            for number, line in enumerate(picked, start):
                digest = hashlib.sha256(line.encode("utf-8")).hexdigest()
                if digest != pins[source][str(number)]:
                    raise SystemExit(f"{source}:{number} differs from Lair {COMMIT}")
            pieces.extend(picked)
    oracle = out / "lair.ts"
    oracle.write_text("\n".join(pieces) + "\n"
                      "export { validOp, fitResult, guard, outcomeOf, OpFailure };\n",
                      encoding="utf-8")
    return oracle


def build(root, backend, out):
    out.mkdir()
    llvm = backend == "llvm"
    binding = out / "solution.rs"
    ir = out / "solution.ll"
    compiler = os.environ.get("PRUVC_RS", REPO / "pruvc-rs/target/release/pruvc")
    cmd = [compiler, root, "--manifest", root.with_name("pruv.json"), "--backend", backend,
           "--proof-cache", out.parent / "proof", "--module-cache", out.parent / "modules",
           "--emit", "ll" if llvm else "rs", "-o", ir if llvm else binding]
    if llvm:
        cmd += ["--rust-bindings", binding]
    result = run(cmd, check=False)
    if llvm and result.returncode and "f64 (P18a) needs the Rust backend" in (result.stdout + result.stderr):
        print("rs/llvm full root: LG-26; retrying without guard_script", flush=True)
        subset = out / "root.pruv"
        before, marker, _ = root.read_text(encoding="utf-8").partition("\npub fn guard_script(")
        assert marker, "guard_script must be the final declaration"
        subset.write_text(before + "\n", encoding="utf-8")
        shutil.copyfile(root.with_name("pruv.json"), out / "pruv.json")
        cmd[1:4] = [subset, "--manifest", out / "pruv.json"]
        result = run(cmd, check=False)
    if result.returncode:
        return None, result.stdout + result.stderr
    print(f"rs/{backend}: compiler emitted {'IR and Rust bindings' if llvm else 'Rust'}", flush=True)
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    try:
        link = llvm_lto.bench_link_args(os.environ.get("CLANG", "clang"), ir,
                                       REPO / "pruvc/runtime.c", rustc=rustc) if llvm else []
    except RuntimeError as error:
        return None, str(error)
    main = out / "main.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                    .replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/taskopsgate.rs")),
                    encoding="utf-8")
    exe = out / "runner"
    cfg = ["--cfg", "pruv_guard"] if not (out / "root.pruv").exists() else []
    cfg += ["--cfg", "pruv_llvm"] if llvm else []
    result = run([rustc, "--edition=2021", "-O", main, "-o", exe, *cfg, *link], check=False)
    if result.returncode:
        return None, result.stdout + result.stderr
    return exe, ""


def compare(exe, cases, *, skip_guard=False):
    output = run([exe], data="".join(case[1] + "\n" for case in cases)).stdout.splitlines()
    if len(output) != len(cases):
        raise SystemExit(f"expected {len(cases)} lines; got {len(output)}")
    differences = Counter()
    for number, ((kind, _, expected), actual) in enumerate(zip(cases, output), 1):
        hand, port = actual.split("|")
        for lane, value in [("hand", hand), ("pruv", port)]:
            target = "unported" if kind == "guard" and lane == "pruv" and skip_guard else expected
            if value != target:
                differences[lane] += 1
                if sum(differences.values()) <= 4:
                    print(f"DIFF case={number} kind={kind} lane={lane} expected={target[:100]} actual={value[:100]}")
    return differences


def proof_rejected(error):
    for line in error.splitlines():
        try:
            diagnostic = json.loads(line)
        except ValueError:
            continue
        if isinstance(diagnostic, dict) and diagnostic.get("stage") == "verify":
            if diagnostic.get("code") not in {"verify_unknown", "timeout"}:
                return True
    return False


def mutants(root, out, cases):
    survivors = []
    source = root.read_text(encoding="utf-8")
    for name, old, new in MUTANTS:
        before, found, after = source.rpartition(old)
        assert found, name
        folder = out / name
        folder.mkdir()
        changed = folder / root.name
        changed.write_text(before + new + after, encoding="utf-8")
        shutil.copyfile(root.with_name("pruv.json"), folder / "pruv.json")
        exe, error = build(changed, "rust", folder / "build")
        if exe is None and proof_rejected(error):
            print(f"mutant {name}: killed by proof")
            continue
        if exe is not None:
            diffs = compare(exe, cases)
            if diffs["pruv"] and not diffs["hand"]:
                print(f"mutant {name}: killed by Node cases")
                continue
        survivors.append(name)
        print(f"mutant {name}: unresolved\n{error}")
    print(f"mutants: {len(MUTANTS) - len(survivors)}/{len(MUTANTS)} killed; unresolved={survivors}")
    return bool(survivors)


def perf(exe, backend, rounds, *, skip_guard):
    print("| cell | backend | time ns hand/port | allocs hand/port | peak heap B hand/port | max RSS KiB hand/port |")
    print("|---|---|---|---|---|---|")
    maximum = 0.0
    cells_to_measure = ["read_op_valid", "outcome_of"]
    if not skip_guard:
        cells_to_measure.append("guard_script")
    for cell in cells_to_measure:
        samples = {"hand": [], "pruv": []}
        for index in range(rounds):
            for lane in (("hand", "pruv") if index % 2 == 0 else ("pruv", "hand")):
                result = run(["/usr/bin/time", "-v", exe, "perf", lane, cell])
                rss = int(re.search(r"Maximum resident set size \(kbytes\):\s*(\d+)", result.stderr)[1])
                samples[lane].append([*map(int, result.stdout.split()), rss])
        metrics = ["time", "alloc", "heap", "rss"]
        cells = []
        over = []
        for metric, hand_values, port_values in zip(metrics, zip(*samples["hand"]), zip(*samples["pruv"])):
            hand = max(hand_values) if metric == "rss" else statistics.median(hand_values)
            port = max(port_values) if metric == "rss" else statistics.median(port_values)
            ratio = port / hand if hand else (float("inf") if port else 1.0)
            maximum = max(maximum, ratio)
            cells.append(f"{hand:g}/{port:g} ({ratio:.6f}x)")
            if ratio > 1:
                over.append(f"{metric} {ratio:.6f}x")
        print(f"| {cell} | rs/{backend} | " + " | ".join(cells) + " |")
        if over:
            print(f"OVER rs/{backend} {cell}: {', '.join(over)}")
    print(f"rs/{backend} smoke max ratio: {maximum:.6f}x")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=["cases", "mutants", "perf"])
    parser.add_argument("--seed", type=int, default=20261207)
    parser.add_argument("--random", type=int, default=1024, help="random cases per group (validation, fit, outcome, guard)")
    parser.add_argument("--rounds", type=int, default=7)
    parser.add_argument("--lair-copy", type=lambda path: Path(path).resolve())
    parser.add_argument("--stage-lair", type=Path, help="copy pinned inputs for a Linux lane")
    args = parser.parse_args()
    if args.rounds < 3 or args.random < 0:
        parser.error("need at least 3 rounds and a nonnegative random count")
    if args.stage_lair:
        stage = args.stage_lair.resolve()
        if not stage.is_relative_to(HERE):
            parser.error("stage directory must be inside the benchmark folder")
        for source in RANGES:
            target = stage / source
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(source_text(source, None), encoding="utf-8")
        return 0
    root = HERE / "root.pruv"
    os.environ.setdefault("LC_ALL", "C")
    with tempfile.TemporaryDirectory(prefix="run-", dir=HERE) as folder:
        out = Path(folder)
        os.environ["TMPDIR"] = folder
        cases = []
        if args.only != "perf":
            oracle = oracle_file(out, args.lair_copy)
            node = os.environ.get("NODE", "node")
            result = run([node, HERE / "judge.mjs", oracle, args.seed, args.random])
            cases = [json.loads(line) for line in result.stdout.splitlines()]
            print(f"Node oracle: {len(cases)} cases {dict(Counter(case[0] for case in cases))}", flush=True)
        if args.only == "mutants":
            return int(mutants(root, out, cases))
        builds = {}
        failed = False
        for backend in BACKENDS:
            exe, error = build(root, backend, out / backend)
            if exe is None:
                print(f"rs/{backend} build failed:\n{error}", flush=True)
                failed = True
                continue
            skip_guard = (out / backend / "root.pruv").exists()
            builds[backend] = exe, skip_guard
            if args.only in (None, "cases", "mutants"):
                diffs = compare(exe, cases, skip_guard=skip_guard)
                skipped = sum(case[0] == "guard" for case in cases) if skip_guard else 0
                print(f"rs/{backend}: hand={len(cases)} Pruv={len(cases) - skipped}, "
                      f"unported={skipped}, unexplained differences={sum(diffs.values())}")
                failed |= bool(diffs)
        if failed:
            return 1
        if args.only in (None, "mutants") and mutants(root, out, cases):
            return 1
        if args.only in (None, "perf"):
            for backend, (exe, skip_guard) in builds.items():
                perf(exe, backend, args.rounds, skip_guard=skip_guard)
    return 0


if __name__ == "__main__":
    sys.exit(main())
