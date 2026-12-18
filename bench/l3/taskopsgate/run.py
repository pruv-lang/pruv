#!/usr/bin/env python3
"""LMAP-RF / LMAP-ADY Node oracle, two rs backends, proof/output mutants, structure check and Linux smoke."""
import argparse
from collections import Counter
import hashlib
import itertools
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

COMMIT = "fc7754176"
LAIR = Path(os.environ.get("LAIR_REPO", Path.home() / "Projects/lair"))
# Judged lines at COMMIT: (first line, last line, sha256 of those lines joined by '\n').
RANGES = {
    "src/shared/automation-ops.ts": [
        (6, 6, "905421625ae86dd5708672032a7b7d78cb9adfcd1ffcdd74115c109661bb892c"),
        (15, 19, "43a183c573214a1c92bab783f51426f4bb8ebdd0a11e279939a013ad18239e5c"),
        (21, 21, "ce150f74693bc3e7237bf58b11b288ce06f7731d9678ae80a065c8e68688d941"),
    ],
    "src/shared/browser-site-data.ts": [(2, 2, "34cd78d556181065165dd85cdce1d5d395dc32d1aaad2c53f66abe84978233ca")],
    "src/desktop/browser/task-ops.ts": [
        (31, 34, "a38b9b3ef3848b9fc60babdb5eb5dc1ea566a05e5c73bc1c4922308b990eaf02"),
        (36, 68, "565739df6591fc3cb49c8d8451b99265533e94d24703ecedac2563df1c98ebad"),
        (100, 105, "4738e91c727345a4547ea39c850b32b17cb3500063cb25be86bc8945996fc0c7"),
        (180, 181, "edd42d1a70781d98ee6fa179d8537d24e57910e695ccb67b724d942c2181ddea"),
        (319, 327, "d5944af3c09dacf89d15eaca998b66c69aca52813c4e0b147d9c717311947daa"),
    ],
}
# Pruv-only helpers the language forces: `is_some` is contract-only in bodies (LMAPAAS-L1), so the hand
# `is_some` / `is_none_or` / `== Some(n)` expressions are `match` fns in root.pruv.
PRUV_ONLY = {"present", "given", "equal", "body_fits"}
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
    ("label_cap", "return 60;", "return 61;"),
    ("label_on_fail", "return Outcome::Ambiguous(n);", "return Outcome::Ambiguous(label);"),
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
    return run(["git", "-C", LAIR, "show", f"{COMMIT}:{source}"]).stdout


def oracle_file(out, lair_copy):
    pieces = []
    for source, ranges in RANGES.items():
        lines = source_text(source, lair_copy).split("\n")
        for start, end, digest in ranges:
            picked = "\n".join(lines[start-1:end])
            if hashlib.sha256(picked.encode("utf-8")).hexdigest() != digest:
                raise SystemExit(f"{source}:{start}-{end} differs from Lair {COMMIT}")
            pieces.append(picked)
    print(f"source: {sum(map(len, RANGES.values()))} ranges match Lair {COMMIT} (number, sha256)", flush=True)
    oracle = out / "lair.ts"
    oracle.write_text("\n".join(pieces) + "\n"
                      "export { validOp, fitResult, guard, outcomeOf, OpFailure };\n",
                      encoding="utf-8")
    return oracle


def structure():
    """Every fn (name, parameter names, order) and type (fields / variants with payload arity) of both files."""
    def shapes(file):
        src = (HERE / file).read_text(encoding="utf-8")
        fns = [(name, re.findall(r"(?:^|,)\s*(?:(?:mut|take|inout) )?(\w+)\s*:", params))
               for name, params in re.findall(r"^(?:pub )?fn (\w+)\(([^)]*)\)", src, re.M)]
        types = []
        for kind, name, body in re.findall(r"^pub (enum|struct) (\w+)\s*\{([^}]*)}", src, re.M):
            if kind == "struct":
                members = re.findall(r"(\w+)\s*:", body)
            else:
                members = [(v, len(payload.split(",")) if payload else 0)
                           for v, payload in re.findall(r"(\w+)\s*(?:\(([^)]*)\))?\s*(?:,|$)", body.strip())]
            types.append((kind, name, members))
        return fns, types
    hand, port = shapes("hand/taskopsgate.rs"), shapes("root.pruv")
    helpers = {name for name, _ in port[0]} & PRUV_ONLY
    fns = [f for f in port[0] if f[0] not in PRUV_ONLY]
    differences = [pair for index in (0, 1)
                   for pair in itertools.zip_longest(hand[index], (fns, port[1])[index])
                   if pair[0] != pair[1]]
    print(f"structure: {len(fns)} fns, {len(port[1])} types, differences={len(differences)}; "
          f"language-forced Pruv helpers={sorted(helpers)} (LMAPAAS-L1)")
    for hand_item, port_item in differences[:4]:
        print(f"  hand {hand_item}\n  pruv {port_item}")
    return bool(differences)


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
    cfg = ["--cfg", "pruv_llvm"] if llvm else []
    result = run([rustc, "--edition=2021", "-O", main, "-o", exe, *cfg, *link], check=False)
    if result.returncode:
        return None, result.stdout + result.stderr
    return exe, ""


def compare(exe, cases):
    output = run([exe], data="".join(case[1] + "\n" for case in cases)).stdout.splitlines()
    if len(output) != len(cases):
        raise SystemExit(f"expected {len(cases)} lines; got {len(output)}")
    differences = Counter()
    for number, ((kind, _, expected), actual) in enumerate(zip(cases, output), 1):
        hand, port = actual.split("|")
        for lane, value in [("hand", hand), ("pruv", port)]:
            if value != expected:
                differences[lane] += 1
                if sum(differences.values()) <= 4:
                    print(f"DIFF case={number} kind={kind} lane={lane} expected={expected[:100]} actual={value[:100]}")
    return differences


def proof_rejected(error):
    for line in error.splitlines():
        try:
            diagnostic = json.loads(line)
        except ValueError:
            continue
        if isinstance(diagnostic, dict) and diagnostic.get("stage") == "verify":
            if diagnostic.get("code") not in {"verify_unknown", "verify_resource_limit", "verify_timeout", "timeout"}:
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


def perf(exe, backend, rounds):
    print("| cell | backend | time ns hand/port | allocs hand/port | peak heap B hand/port | max RSS KiB hand/port |")
    print("|---|---|---|---|---|---|")
    maximum = 0.0
    for cell in ("read_op_valid", "outcome_of", "guard_script"):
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
    parser.add_argument("--only", choices=["cases", "mutants", "structure", "perf"])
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
    if args.only in (None, "structure") and structure():
        return 1
    if args.only == "structure":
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
            print(next(line for line in result.stderr.splitlines() if line.startswith("fixed label cases:")))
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
            builds[backend] = exe
            if args.only in (None, "cases", "mutants"):
                diffs = compare(exe, cases)
                print(f"rs/{backend}: hand={len(cases)} Pruv={len(cases)}, "
                      f"unexplained differences={sum(diffs.values())}")
                failed |= bool(diffs)
        if failed:
            return 1
        if args.only in (None, "mutants") and mutants(root, out, cases):
            return 1
        if args.only in (None, "perf"):
            for backend, exe in builds.items():
                perf(exe, backend, args.rounds)
    return 0


if __name__ == "__main__":
    sys.exit(main())
