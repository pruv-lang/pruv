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
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto

BACKENDS = ("rust", "llvm")
CLASSIFIED = ("Yes", "No", "Unknown")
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
    ("unknown_classification", "if classified != Classified::Unknown {", "if true {"),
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



def generate(kinds, pin):
    cases = []

    def add(op, channel="", kind=None, raised=False, classified="Unknown", long=False):
        cases.append(dict(op=op, channel=channel, kind=kind, raised=raised,
                          classified=classified, long=long))

    literals = "\n".join(pin["src/web/ws-client.ts"]["330:360"])
    channels = sorted(set(re.findall(r"channel === '([^']+)'", literals)) | {
        "", "lair:", "door:", "remote:", "lair:read-", "lair:read-한글",
        "lair:read", "lair:write", "door:read-file", "remote:status", "plain",
        "x:lair:session-state", "la", "remot", "🧪:read",
    })
    channels += ["Lair:request", "lair:request ", "lair:session-State", "lair:session-state ",
                 "lair:Read-x", "remote:export-note ", "lair:save-draft "]
    unknown = [None, "", "bogus", *PROTOTYPES, "SNAPSHOT", "snapshot ", "🧪", 7, False]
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
    return cases


def kind_text(kind):
    if kind is None:
        return ""
    if isinstance(kind, bool):
        return str(kind).lower()
    return str(kind)


def oracle(scratch, copy, pin, kinds):
    cases = generate(kinds, pin)
    data = scratch / "cases.json"
    data.write_text(json.dumps(cases), encoding="utf-8")
    results = run(["node", HERE / "judge.mjs", copy, HERE / "lair-lines.json", data])
    observed = list(map(json.loads, results.stdout.splitlines()))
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
        fields = (case["op"], case["channel"], kind, str(case["raised"]).lower(),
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
            print(f"{name}: build failure, not counted: {error}", flush=True)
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
    return f"{pruv / hand:.6f}x" if hand else "1.000000x (0/0)" if not pruv else "inf"


def perf_mode(scratch, kinds, rounds):
    failed = False
    for backend in BACKENDS:
        executable, error = build(backend, scratch / backend, kinds)
        if error:
            print(f"rs/{backend}: {error}", flush=True)
            failed = True
            continue
        for cell in ("channel_mutate", "first_wait_ms", "unknown_ms", "part_stall_ms"):
            hand, pruv = [tuple(map(int, run([executable, "perf", cell, lane, rounds]).stdout.split()))
                          for lane in ("hand", "pruv")]
            if hand[2] != pruv[2]:
                raise RuntimeError(f"Smoke checksum mismatch for rs/{backend} {cell}")
            print(f"smoke rs/{backend} {cell}: ns={hand[0]}/{pruv[0]} "
                  f"allocations={hand[1]}/{pruv[1]} time={ratio(hand[0], pruv[0])} "
                  f"memory={ratio(hand[1], pruv[1])}", flush=True)
    return failed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("cases", "mutants", "perf"))
    parser.add_argument("--lair-copy", type=lambda value: Path(value).resolve(),
                        default=HERE / "_lair")
    parser.add_argument("--rounds", type=int, default=5)
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    with tempfile.TemporaryDirectory(prefix=".wsmutate-", dir=HERE) as temp:
        scratch = Path(temp)
        os.environ["TMPDIR"] = temp
        os.environ["LC_ALL"] = "C"
        tempfile.tempdir = temp
        kinds = list(policies((args.lair_copy / POLICY).read_text(encoding="utf-8")))
        perf_kinds = kinds[::max(1, len(kinds) // 60)][:60]
        perf_kinds += ["skill-translate-run", "code-complete", "unregistered"]
        run([sys.executable, HERE / "gen_table.py", "--check", "--lair-copy", args.lair_copy])
        if args.mode == "perf":
            return perf_mode(scratch, perf_kinds, args.rounds)
        pin = json.loads((HERE / "lair-lines.json").read_text(encoding="utf-8"))
        data = oracle(scratch, args.lair_copy, pin, kinds)
        mode = cases_mode if args.mode == "cases" else mutants_mode
        return mode(scratch, data, perf_kinds)


if __name__ == "__main__":
    sys.exit(main())
