#!/usr/bin/env python3
"""LMAP-RG Node oracle, two rs backends, proof/output mutants and Linux smoke."""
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
SOURCE = Path("src/renderer/link-prefill.ts")
RANGES = [(24, 26), (96, 98), (311, 347)]
BACKENDS = ("rust", "llvm")
MUTANTS = [
    ("skip_terminal_guard", "if facts.pane_terminal || facts.key", "if facts.key"),
    ("skip_missing_slot_guard", "KeyKind::Missing || !facts.has_slot", "KeyKind::Missing"),
    ("hide_folder_hold", "if hold { footer = Some(LineTextKind::PickFolder); }", ""),
    ("reverse_prompt_test", "if incoming.has_prompt {", "if !incoming.has_prompt {"),
    ("swap_shown_sources", "if shown.cli { LineTextKind::FromCli", "if !shown.cli { LineTextKind::FromCli"),
    ("skip_discard", "secondary = Some(ActionKind::Discard);", ""),
    ("close_nonempty", "if shown.has_text && facts.text_empty {", "if shown.has_text && !facts.text_empty {"),
    ("ignore_notes", "note_count = shown.note_count;", ""),
    ("ignore_ticket", "if shown.has_ticket { ActionKind::DontSend", "if !shown.has_ticket { ActionKind::DontSend"),
    ("wrong_prefix", "bytes[3] == 58;", "bytes[3] == 59;"),
    ("ignore_hold_terminal", "return pane_matches && showing_new && !terminal;", "return pane_matches && showing_new;"),
]

ORACLE_HOST = """
const slots = new Map();
const composerText = key => key;
let draft, pending, closed;
const textOf = () => draft;
const queueMicrotask = work => pending.push(work);
const closeShown = () => { closed = true; };
const replaceIncoming = () => { throw new Error('Unexpected action execution'); };
const discardIncoming = replaceIncoming;
const chooseHoldFolder = replaceIncoming;
function resetOracle(text) {
    slots.clear();
    draft = text;
    pending = [];
    closed = false;
}
function flushOracle() {
    for (const work of pending) work();
    return closed;
}
export { slots, resetOracle, flushOracle, linePlan, newKey, isNewKey, holdActive };
"""


def run(argv, *, data=None, check=True):
    result = subprocess.run(list(map(str, argv)), input=data, text=True,
                            capture_output=True, timeout=240, cwd=HERE)
    if check and result.returncode:
        raise SystemExit(f"exit {result.returncode}: {argv}\n{result.stdout}{result.stderr}")
    return result


def pinned_lines(text):
    pins = json.loads((HERE / "source-lines.json").read_text(encoding="utf-8"))[SOURCE.as_posix()]
    lines = text.split("\n")
    pieces = []
    for start, end in RANGES:
        if end > len(lines):
            raise SystemExit(f"{SOURCE}: expected line {end} at Lair {COMMIT}")
        for number in range(start, end + 1):
            line = lines[number - 1]
            digest = hashlib.sha256(line.encode("utf-8")).hexdigest()
            if digest != pins[str(number)]:
                raise SystemExit(f"{SOURCE}:{number} differs from Lair {COMMIT}")
            pieces.append(line)
    return pieces


def oracle_file(out, lair_copy):
    source = lair_copy / SOURCE if lair_copy else HERE / "LINKPREFILL_SRC.ts"
    pieces = pinned_lines(source.read_bytes().decode("utf-8"))
    oracle = out / "lair.ts"
    oracle.write_text(ORACLE_HOST + "\n".join(pieces) + "\n", encoding="utf-8")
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
    if result.returncode:
        return None, result.stdout + result.stderr
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    try:
        link = llvm_lto.bench_link_args(os.environ.get("CLANG", "clang"), ir,
                                       REPO / "pruvc/runtime.c", rustc=rustc) if llvm else []
    except RuntimeError as error:
        return None, str(error)
    main = out / "main.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                    .replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/linkline.rs")),
                    encoding="utf-8")
    exe = out / "runner"
    cfg = ["--cfg", "linkline_llvm"] if llvm else []
    result = run([rustc, "--edition=2021", "-O", *cfg, main, "-o", exe, *link], check=False)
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
        assert source.count(old) == 1, name
        folder = out / name
        folder.mkdir()
        changed = folder / root.name
        changed.write_text(source.replace(old, new), encoding="utf-8")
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
    for cell in ("line_plan", "is_new_key", "hold_active"):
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
    parser.add_argument("--random", type=int, default=1024, help="random strings, each judged for both key operations")
    parser.add_argument("--rounds", type=int, default=7)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--stage-lair", type=Path, help="copy pinned inputs for a Linux lane")
    args = parser.parse_args()
    if args.rounds < 3 or args.random < 0:
        parser.error("need at least 3 rounds and a nonnegative random count")
    if args.stage_lair:
        stage = args.stage_lair.resolve()
        if not stage.is_relative_to(HERE):
            parser.error("stage directory must be inside the benchmark folder")
        source = HERE / "LINKPREFILL_SRC.ts"
        pinned_lines(source.read_bytes().decode("utf-8"))
        target = stage / SOURCE
        if not target.resolve().is_relative_to(HERE):
            parser.error("staged source must resolve inside the benchmark folder")
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source, target)
        return 0
    root = HERE / "root.pruv"
    os.environ.setdefault("LC_ALL", "C")
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as folder:
        out = Path(folder)
        os.environ["TMPDIR"] = folder
        cases = []
        if args.only != "perf":
            oracle = oracle_file(out, args.lair_copy)
            node = os.environ.get("NODE", "node")
            result = run([node, HERE / "judge.mjs", oracle, args.seed, args.random])
            cases = [json.loads(line) for line in result.stdout.splitlines()]
            print(f"Node oracle: {len(cases)} cases {dict(Counter(case[0] for case in cases))}", flush=True)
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
                print(f"rs/{backend}: {len(cases)} cases per implementation, {sum(diffs.values())} unexplained differences")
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
