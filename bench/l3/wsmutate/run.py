#!/usr/bin/env python3
"""Judge pinned Lair decisions and measure both Pruv backends."""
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
from gen_table import policies, POLICY

HERE = Path(__file__).resolve().parent
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
SOURCES = ('src/web/ws-client.ts', 'src/shared/request-policy.ts', 'src/logic/request-raise.ts')
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto

BACKENDS = ("rust", "llvm")
CLASSIFIED = ("true", "false", "none")
# LMAPWXWY-T1: inputs the random generator rarely makes. Lone surrogates are host-side (the ports take UTF-8).
ODD = [chr(c) for c in range(32)] + ['"', "\\", "\u2028", "\u2029", "\ufeff"]
PROTOTYPES = {
    "__proto__": "object", "constructor": "function", "toString": "function",
    "hasOwnProperty": "function", "valueOf": "function", "isPrototypeOf": "function",
    "propertyIsEnumerable": "function", "toLocaleString": "function",
    "__defineGetter__": "function", "__defineSetter__": "function",
    "__lookupGetter__": "function", "__lookupSetter__": "function",
}
MUTANTS = (
    ("receipt", 'kind, "snapshot") { return MutateCall { mutate: false',
     'kind, "snapshot") { return MutateCall { mutate: true'),
    ("policy_long", 'mutate: true, long: true }; }', 'mutate: true, long: false }; }'),
    ("translate_timeout", "return 1800000;", "return 1800001;"),
    ("completion_timeout", "return 45000;", "return 45001;"),
    ("long_timeout", "if long { return 300000;", "if long { return 300001;"),
    ("short_timeout", "    return 30000;\n}", "    return 30001;\n}"),
    ("unknown_timeout", "return 600000;", "return 600001;"),
    ("stall_timeout", "return 30000; }", "return 30001; }"),
    ("read_only", 'string_eq(channel, "lair:session-state") ||\n        ', ""),
    ("fallback_long", 'fn fallback_long(channel: str) -> bool {\n    return string_eq(channel, "lair:build-diagnostics") ||\n        ',
     'fn fallback_long(channel: str) -> bool {\n    return '),
    ("classified_long", 'fn classified_long(channel: str) -> bool {\n    return string_eq(channel, "lair:build-diagnostics") ||\n        ',
     'fn classified_long(channel: str) -> bool {\n    return '),
    ("wildcard_mutate", "// END GENERATED POLICY\n    return MutateCall { mutate: true",
     "// END GENERATED POLICY\n    return MutateCall { mutate: false"),
    ("some_classification_inverted", "Some(mutate) => { return MutateCall { mutate: mutate,",
     "Some(mutate) => { return MutateCall { mutate: !mutate,"),
    ("none_classification_as_false", "None => {},",
     "None => { return MutateCall { mutate: false, long: classified_long(channel) }; },"),
    ("recovery_read_mutates", 'kind, "recovery-read") { return MutateCall { mutate: false',
     'kind, "recovery-read") { return MutateCall { mutate: true'),
    ("removed_kind_kept_long", "    // BEGIN GENERATED POLICY\n",
     '    // BEGIN GENERATED POLICY\n    if string_eq(kind, "set-tool-ask") { return MutateCall { mutate: true, long: true }; }\n'),
    ("ignore_raised", "raised || policy.mutate", "policy.mutate"),
    ("prefix", 'starts_with(channel, "lair:")', 'starts_with(channel, "Lair:")'),
    ("ignore_channel", 'if string_eq(channel, "lair:request") {', "if true {"),
)


def run(command, *, payload=None, check=True):
    result = subprocess.run(list(map(str, command)), cwd=HERE, input=payload, text=True,
                            capture_output=True, timeout=240)
    if check and result.returncode:
        raise RuntimeError(f"{command}\n{result.stdout}\n{result.stderr}")
    return result



def pinned_source(path):
    return run(["git", "-C", LAIR, "show", f"{LAIR_COMMIT}:{path}"]).stdout


def fetch(destination):
    for path in SOURCES:
        (destination / path).parent.mkdir(parents=True, exist_ok=True)
        (destination / path).write_text(pinned_source(path), encoding="utf-8")
    return destination


def generate(kinds, copy):
    cases = []

    def add(op, channel="", kind=None, raised=False, classified="none", long=False):
        cases.append(dict(op=op, channel=channel, kind=kind, raised=raised,
                          classified=classified, long=long))

    literals = "\n".join((copy / SOURCES[0]).read_text(encoding="utf-8").split("\n")[329:360])
    listed = set(re.findall(r"channel === '([^']+)'", literals))
    near = {text for name in listed for text in (name + " ", " " + name, name[:-1], name.upper())}
    channels = sorted(listed | near | {
        "", "lair:", "door:", "remote:", "lair:read-", "lair:read-한글",
        "lair:read", "lair:write", "door:read-file", "remote:status", "plain",
        "x:lair:session-state", "la", "remot", "🧪:read",
    })
    channels += ["Lair:request", "lair:request ", "lair:session-State", "lair:session-state ",
                 "lair:Read-x", "remote:export-note ", "lair:save-draft "]
    unknown = [None, "", "bogus", *PROTOTYPES, "SNAPSHOT", "snapshot ", "🧪", 7, False,
               "set-tool-ask", "set-auto-restart", "recovery-read ", "Recovery-read", "recovery-rea"]
    for kind, raised in product([*kinds, *unknown], (False, True)):
        add("M", "lair:request", kind, raised)
    for channel, classified, raised in product(channels, CLASSIFIED, (False, True)):
        add("M", channel, "snapshot", raised, classified)
    for channel, kind, long in product(
        ["lair:request", "lair:save-draft", "lair:request ", "Lair:request", "plain"],
        ["skill-translate-run", "code-complete", "code-complete ", "SKILL-TRANSLATE-RUN",
         "snapshot", *unknown], (False, True)
    ):
        add("W", channel, kind, long=long)
    rng = Random(54007)
    for _ in range(220):
        channel = rng.choice(channels + ["lair:request"] * 8)
        kind = rng.choice(list(kinds) + unknown)
        add("M", channel, kind, rng.choice((False, True)), rng.choice(CLASSIFIED))
        add("W", channel, kind, long=rng.choice((False, True)))
    add("U")
    add("P")
    generated = len(cases)
    for base in ("", "recovery-read", "code-complete", "skill-translate-run", "snapshot"):
        for kind in [base] + [base + c for c in ODD] + [c + base for c in ODD if base]:
            for raised in (False, True):
                add("M", "lair:request", kind, raised)
                add("W", "lair:request", kind, long=raised)
    for base in ("", "lair:request", "lair:save-draft", "lair:read-x", "remote:export-note", "lair:session-state"):
        for channel in [base] + [base + c for c in ODD] + [c + base for c in ODD if base]:
            for classified in CLASSIFIED:
                add("M", channel, "recovery-read", False, classified)
            add("W", channel, "code-complete")
    print(f"cases: {len(cases) - generated} fixed (LMAPWXWY-T1) after {generated} generated", flush=True)
    return cases


def kind_text(kind):
    if kind is None:
        return ""
    if isinstance(kind, bool):
        return str(kind).lower()
    return str(kind)


def oracle(scratch, copy, kinds):
    cases = generate(kinds, copy)
    data = scratch / "cases.json"
    data.write_text(json.dumps(cases), encoding="utf-8")
    results = run(["node", HERE / "judge.mjs", copy, data])
    observed = list(map(json.loads, results.stdout.split("\n")[:-1]))
    if len(observed) != len(cases):
        raise RuntimeError(f"Judge returned {len(observed)} results for {len(cases)} cases")
    expected, packets = [], []
    known = 0
    for case, result in zip(cases, observed):
        kind = kind_text(case["kind"])
        inherited = PROTOTYPES.get(kind) if case["op"] == "W" and case["channel"] == "lair:request" else None
        if inherited:
            if not isinstance(result, dict) or result.get("inherited") != inherited:
                raise RuntimeError(f"Unexpected prototype result for {case}: {result}")
            result = 300000 if case["long"] else 30000
            known += 1
        elif isinstance(result, dict):
            raise RuntimeError(f"Unexpected non-numeric timeout for {case}: {result}")
        expected.append(str(result))
        fields = (case["op"], case["channel"].encode().hex(), kind.encode().hex(), str(case["raised"]).lower(),
                  case["classified"], str(case["long"]).lower())
        packets.append("\t".join(fields))
    return cases, expected, "\n".join(packets) + "\n", known


def build(backend, folder, perf_kinds, source=None):
    folder.mkdir()
    if source is None:
        root = HERE / "root.pruv"
    else:
        root = folder / "root.pruv"
        root.write_text(source, encoding="utf-8")
        shutil.copyfile(HERE / "pruv.json", folder / "pruv.json")
    compiler = os.environ.get("PRUVC_RS", REPO / "pruvc-rs/target/release/pruvc")
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    binding = folder / "solution.rs"
    ir = folder / "solution.ll"
    command = [compiler, root, "--manifest", root.with_name("pruv.json"), "--backend", backend,
               "--emit", "ll" if backend == "llvm" else "rs", "-o", ir if backend == "llvm" else binding]
    if backend == "llvm":
        command.extend(["--rust-bindings", binding])
    result = run(command, check=False)
    if result.returncode:
        return None, result.stdout + result.stderr
    extra = []
    if backend == "llvm":
        extra = llvm_lto.bench_link_args(os.environ.get("CLANG", "clang"), ir,
                                        REPO / "pruvc/runtime.c", rustc=rustc)
    main = folder / "main.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                    .replace("@SOL@", str(binding))
                    .replace("@HAND@", str(HERE / "hand/wsmutate.rs"))
                    .replace("@KINDS@", ", ".join(map(json.dumps, perf_kinds))), encoding="utf-8")
    executable = folder / "runner"
    run([rustc, "--edition=2021", "-O", main, "-o", executable, *extra])
    return executable, ""



def compare(executable, data):
    cases, expected, payload, _ = data
    actual = run([executable, "cases"], payload=payload).stdout.splitlines()
    if len(actual) != len(cases):
        raise RuntimeError(f"Runner returned {len(actual)} results for {len(cases)} cases")
    differences = []
    for case, want, line in zip(cases, expected, actual):
        for lane, got in zip(("hand", "pruv"), line.split("\t", 1)):
            if got != want:
                differences.append((lane, case, want, got))
    return differences


def cases_mode(scratch, data, perf_kinds):
    failed = False
    for backend in BACKENDS:
        executable, error = build(backend, scratch / backend, perf_kinds)
        if error:
            print(f"rs/{backend}: {error}", flush=True)
            failed = True
            continue
        differences = compare(executable, data)
        print(f"rs/{backend}: {len(data[0])} hand, {len(data[0])} port, "
              f"{len(differences)} unexplained differences, {data[3]} known differences per lane",
              flush=True)
        print(dict(sorted(Counter(case["op"] for case in data[0]).items())), flush=True)
        for difference in differences[:8]:
            print(difference, flush=True)
        failed |= bool(differences)
    return failed


def mutants_mode(scratch, data, perf_kinds):
    source = (HERE / "root.pruv").read_text()
    executable, error = build("rust", scratch / "baseline", perf_kinds)
    if error or compare(executable, data):
        raise RuntimeError("Mutant baseline failed: " + error)
    killed = 0
    for name, old, new in MUTANTS:
        if old not in source:
            raise RuntimeError(f"Stale mutant {name}")
        executable, error = build("rust", scratch / name, perf_kinds, source.replace(old, new, 1))
        if error:
            code = re.search(r'"code": ?"([\w/]+)"', error)
            if not code:
                print(f"{name}: build failure, not counted: {error}", flush=True)
                continue
            print(f"{name}: rejected by the verifier ({code[1]})", flush=True)
            killed += 1
            continue
        differences = compare(executable, data)
        if any(lane == "hand" for lane, *_ in differences):
            raise RuntimeError(f"Hand reference changed for {name}")
        print(f"{name}: " + (f"killed by {len(differences)} cases" if differences else "SURVIVED"),
              flush=True)
        killed += bool(differences)
    print(f"Mutants killed: {killed}/{len(MUTANTS)}", flush=True)
    return killed != len(MUTANTS)


def ratio(hand, pruv):
    return f"{pruv / hand:.3f}x" if hand else "1.000x (0/0)" if not pruv else "inf"


def smoke(executable, cell, lane):
    """-> (ns, allocations, checksum, peak heap bytes, max RSS of the process)"""
    process = subprocess.Popen([str(executable), "perf", cell, lane, "1"], stdout=subprocess.PIPE, text=True)
    output = process.stdout.read()
    _, status, usage = os.wait4(process.pid, 0)
    process.returncode = os.waitstatus_to_exitcode(status) if hasattr(os, "waitstatus_to_exitcode") else status >> 8
    if process.returncode:
        raise RuntimeError(f"smoke {cell} {lane} failed")
    return (*map(int, output.split()), usage.ru_maxrss)


def perf_mode(scratch, kinds, rounds):
    failed = False
    for backend in BACKENDS:
        executable, error = build(backend, scratch / backend, kinds)
        if error:
            print(f"rs/{backend}: {error}", flush=True)
            failed = True
            continue
        for cell in ("channel_mutate", "first_wait_ms", "unknown_ms", "part_stall_ms"):
            samples = {"hand": [], "pruv": []}
            for _ in range(rounds):
                for lane in ("hand", "pruv"):
                    samples[lane].append(smoke(executable, cell, lane))
            hand, pruv = [[sorted(column)[rounds // 2] for column in zip(*samples[lane])] for lane in ("hand", "pruv")]
            if hand[2] != pruv[2]:
                raise RuntimeError(f"Smoke checksum mismatch for rs/{backend} {cell}")
            print(f"smoke rs/{backend} {cell}: ns={hand[0]}/{pruv[0]} time={ratio(hand[0], pruv[0])} "
                  f"allocations={hand[1]}/{pruv[1]} peak={hand[3]}/{pruv[3]} "
                  f"maxrss={hand[4]}/{pruv[4]} rss={ratio(hand[4], pruv[4])}", flush=True)
    return failed


def structure_mode():
    names = [re.findall(r"^(?:pub )?fn (\w+)", (HERE / name).read_text(), re.M)
             for name in ("root.pruv", "hand/wsmutate.rs")]
    print(f"structure: {len(names[0])} fns; diff vs hand = {int(names[0] != names[1])}", flush=True)
    return names[0] != names[1]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("cases", "mutants", "perf", "structure"))
    parser.add_argument("--lair-copy", type=lambda value: Path(value).resolve(),
                        help="a folder holding SOURCES at the pinned commit (lanes without the Lair repo)")
    parser.add_argument("--rounds", type=int, default=5)
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    if args.mode == "structure":
        return structure_mode()
    with tempfile.TemporaryDirectory(prefix=".wsmutate-", dir=HERE) as temp:
        scratch = Path(temp)
        os.environ["TMPDIR"] = temp
        os.environ["LC_ALL"] = "C"
        tempfile.tempdir = temp
        copy = args.lair_copy or fetch(scratch / "lair")
        kinds = list(policies((copy / POLICY).read_text(encoding="utf-8")))
        assert len(kinds) == 309 and "recovery-read" in kinds, len(kinds)
        perf_kinds = kinds[::max(1, len(kinds) // 60)][:60]
        perf_kinds += ["skill-translate-run", "code-complete", "unregistered"]
        run([sys.executable, HERE / "gen_table.py", "--check", "--lair-copy", copy])
        if args.mode == "perf":
            return perf_mode(scratch, perf_kinds, args.rounds)
        data = oracle(scratch, copy, kinds)
        mode = cases_mode if args.mode == "cases" else mutants_mode
        return mode(scratch, data, perf_kinds)


if __name__ == "__main__":
    sys.exit(main())
