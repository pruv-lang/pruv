#!/usr/bin/env python3
"""Check Lair 5f14b25b policy decisions against a pinned Node oracle."""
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
VIEW = "src/renderer/role-policy-view.ts"
RANGES = {
    "src/shared/role-policy.ts": [(9, 9), (81, 81)],
    "src/shared/contracts.ts": [(469, 469), (471, 471)],
    VIEW: [(77, 93), (196, 200), (257, 261), (263, 268), (270, 273), (275, 282)],
}
OFF_GATE = {"policy_diff"}
BACKENDS = ("rust", "llvm")
MUTANTS = [
    ("ignore_layer", "if layer == Layer::Session && has_session", "if has_session"),
    ("ignore_session", "if layer == Layer::Session && has_session", "if layer == Layer::Session"),
    ("ignore_run_as", "&& !run_as && chat_matches {", "&& chat_matches {"),
    ("ignore_engine", "&& !run_as && chat_matches {", "&& !run_as {"),
    ("inherit_rep_default_as_name", 'if string_eq(rep, "default") {', 'if string_eq(rep, "other") {'),
    ("inherit_chat_over_rep", 'if len(rep) != 0 { return AccountRef::Named', 'if len(rep) == 0 { return AccountRef::Named'),
    ("global_is_default", "return EmptyAccountKind::Main;", "return EmptyAccountKind::Default;"),
    ("chat_default_is_plain_default", "return EmptyAccountKind::ChatDefault;", "return EmptyAccountKind::Default;"),
    ("empty_effort_separator", "if len(effort) != 0 {", "if len(effort) == 0 {"),
    ("drop_speed", "if len(speed) != 0 {", "if false {"),
    ("swap_engine_label", 'return "Codex";', 'return "Claude";'),
]

FAKES = '''
let merged, renderData, scoped, speeds, name;
const scopeData = () => scoped;
const speedsFor = () => speeds;
const accountsOf = () => [merged?.rules.delegationAccounts?.codex, scoped?.fullSession?.account]
    .map(id => ({ id, name: id }));
const t = (key, args) => { name = args?.name; return key; };
export const accountName = () => name;
export const setSpeeds = value => { speeds = value; };
export function setContext(rules, data, useScope) {
    merged = rules;
    scoped = data;
    renderData = useScope ? undefined : data;
}
'''
EXPORTS = "export { canon, inheritedAccount, emptyAccountText, targetText, policyDiff };\n"


def run(argv, *, data=None, check=True):
    result = subprocess.run(list(map(str, argv)), input=data, text=True,
                            capture_output=True, timeout=240, cwd=HERE)
    if check and result.returncode:
        raise RuntimeError(f"exit {result.returncode}: {argv}\n{result.stdout}{result.stderr}")
    return result


def source_text(path, staged=None):
    if staged is not None:
        return (staged / path).read_bytes().decode("utf-8")
    if path == VIEW:
        return (HERE / "ROLEPOLICY_SRC.ts").read_bytes().decode("utf-8")
    return run(["git", "-C", LAIR, "show", f"{COMMIT}:{path}"]).stdout


def verified_lines(path, source, pins):
    lines = source.split("\n")
    for first, last in RANGES[path]:
        for number in range(first, last + 1):
            if number > len(lines):
                raise RuntimeError(f"{path}:{number} is missing")
            line = lines[number - 1]
            if hashlib.sha256(line.encode("utf-8")).hexdigest() != pins[path][str(number)]:
                raise RuntimeError(f"{path}:{number} differs from the {COMMIT} pin")
            yield line


def stage_sources(directory, pins):
    for path in RANGES:
        source = source_text(path)
        list(verified_lines(path, source, pins))
        target = directory / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(source.encode("utf-8"))


def oracle_file(out, staged, pins):
    lines = [FAKES]
    for path in RANGES:
        lines.extend(verified_lines(path, source_text(path, staged), pins))
    oracle = out / "lair.ts"
    oracle.write_text("\n".join([*lines, EXPORTS]), encoding="utf-8")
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
    print(f"rs/{backend}: Pruv compilation passed", flush=True)
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    try:
        link = llvm_lto.bench_link_args(os.environ.get("CLANG", "clang"), ir,
                                       REPO / "pruvc/runtime.c", rustc=rustc) if llvm else []
        main = out / "main.rs"
        main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                        .replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/policydiff.rs")),
                        encoding="utf-8")
        exe = out / "runner"
        config = ["--cfg", "policydiff_llvm"] if llvm else []
        run([rustc, "--edition=2021", "-O", *config, main, "-o", exe, *link])
    except (OSError, RuntimeError) as error:
        return None, str(error)
    return exe, ""


def compare(exe, cases):
    result = run([exe], data="".join(packet + "\n" for _, packet, _ in cases))
    output = result.stdout.splitlines()
    if len(output) != len(cases):
        raise RuntimeError(f"expected {len(cases)} output lines, got {len(output)}")
    differences = Counter()
    for index, ((kind, _, expected), actual) in enumerate(zip(cases, output), 1):
        hand, port = actual.split("|")
        expected_port = "-" if kind in OFF_GATE else expected
        for lane, value, wanted in (("hand", hand, expected), ("pruv", port, expected_port)):
            if value != wanted:
                differences[lane] += 1
                if sum(differences.values()) <= 4:
                    print(f"DIFF {index} {kind} {lane}: {value[:100]} != {wanted[:100]}")
    return differences


def proof_rejected(error):
    for line in error.splitlines():
        try:
            diagnostic = json.loads(line)
        except ValueError:
            continue
        if isinstance(diagnostic, dict) and diagnostic.get("stage") == "verify":
            return diagnostic.get("code") not in {"verify_unknown", "timeout"}
    return False


def check_mutants(root, out, cases):
    source = root.read_text(encoding="utf-8")
    unresolved = []
    for name, before, after in MUTANTS:
        assert source.count(before) == 1, name
        folder = out / name
        folder.mkdir()
        mutant = folder / root.name
        mutant.write_text(source.replace(before, after), encoding="utf-8")
        shutil.copyfile(root.with_name("pruv.json"), folder / "pruv.json")
        exe, error = build(mutant, "rust", folder / "build")
        if exe is None and proof_rejected(error):
            print(f"{name}: killed by proof")
            continue
        if exe is not None:
            differences = compare(exe, cases)
            if differences["pruv"] and not differences["hand"]:
                print(f"{name}: killed by Node cases")
                continue
        print(f"{name}: unresolved {error}")
        unresolved.append(name)
    print(f"mutants: {len(MUTANTS) - len(unresolved)}/{len(MUTANTS)} killed")
    return bool(unresolved)


def perf(exe, backend, rounds):
    print("| cell | backend | time ns hand/port | allocs hand/port | peak heap B hand/port | max RSS KiB hand/port |")
    print("|---|---|---|---|---|---|")
    for cell, size in (("target_text", "M"), ("policy_diff", "M"), ("inherited_account", "tiny")):
        hand_only = cell in OFF_GATE
        samples = {"hand": [], "pruv": []}
        for index in range(rounds):
            lanes = ("hand", "pruv") if index % 2 == 0 else ("pruv", "hand")
            for lane in lanes:
                if hand_only and lane == "pruv":
                    continue
                result = run(["/usr/bin/time", "-v", exe, "perf", lane, cell])
                rss = int(re.search(r"Maximum resident set size \(kbytes\):\s*(\d+)", result.stderr)[1])
                samples[lane].append([*map(int, result.stdout.split()), rss])

        def metrics(lane):
            columns = list(zip(*samples[lane]))
            return [*(statistics.median(col) for col in columns[:3]), max(columns[3])]

        hand = metrics("hand")
        if hand_only:
            cells = [f"{value:g}/off-gate" for value in hand]
        else:
            port = metrics("pruv")
            cells = [f"{h:g}/{p:g} ({p / h:.6f}x)" if h else f"{h:g}/{p:g}"
                     for h, p in zip(hand, port)]
        print(f"| {cell} {size} | rs/{backend} | " + " | ".join(cells) + " |")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=["cases", "mutants", "perf"])
    parser.add_argument("--seed", type=int, default=20261207)
    parser.add_argument("--random", type=int, default=1024)
    parser.add_argument("--rounds", type=int, default=7)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--stage-lair", type=Path)
    args = parser.parse_args()
    if args.rounds < 3 or args.random < 0:
        parser.error("need at least 3 rounds and a nonnegative random count")
    pins = json.loads((HERE / "source-lines.json").read_text(encoding="utf-8"))
    if args.stage_lair:
        stage = args.stage_lair.resolve()
        if not stage.is_relative_to(HERE) or stage == HERE:
            parser.error("stage directory must be a subdirectory of the benchmark")
        stage_sources(stage, pins)
        return 0
    staged = args.lair_copy.resolve() if args.lair_copy else None
    root = HERE / "root.pruv"
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as folder:
        out = Path(folder)
        os.environ["TMPDIR"] = folder
        os.environ.setdefault("LC_ALL", "C")
        cases = []
        if args.only != "perf":
            oracle = oracle_file(out, staged, pins)
            result = run([os.environ.get("NODE", "node"), HERE / "judge.mjs", oracle, args.seed, args.random])
            cases = [json.loads(line) for line in result.stdout.splitlines()]
            print(f"Node oracle: {len(cases)} cases {dict(Counter(case[0] for case in cases))}", flush=True)
        failed = False
        builds = {}
        for backend in BACKENDS:
            exe, error = build(root, backend, out / backend)
            if exe is None:
                print(f"rs/{backend} build failed:\n{error}", flush=True)
                failed = True
                continue
            builds[backend] = exe
            if args.only != "perf":
                differences = compare(exe, cases)
                port_count = sum(kind not in OFF_GATE for kind, _, _ in cases)
                print(f"rs/{backend}: {len(cases)} hand, {port_count} Pruv, "
                      f"{len(cases) - port_count} hand-only, {sum(differences.values())} differences", flush=True)
                failed |= bool(differences)
        if not failed and args.only in (None, "mutants"):
            failed = check_mutants(root, out, cases)
        if not failed and args.only in (None, "perf"):
            for backend, exe in builds.items():
                perf(exe, backend, args.rounds)
    return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, RuntimeError, subprocess.TimeoutExpired) as error:
        sys.exit(str(error))
