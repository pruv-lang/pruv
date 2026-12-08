#!/usr/bin/env python3
"""Compare the pinned Lair decisions with hand Rust and the two rs backends."""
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

SOURCE = Path("src/desktop/browser/agent-downloads.ts")
LAIR = Path("/Users/spica4345/Projects/lair")
COMMIT = "5f14b25b"
RANGES = ((15, 17), (90, 90), (109, 122), (151, 154),
          (172, 172), (204, 206), (208, 209), (211, 224))
BACKENDS = ("rust", "llvm")
HAND_ONLY = frozenset("CADR")
MUTANTS = (
    ("file_max", "return 104857600;", "return 104857599;"),
    ("request_max", "return 209715200;", "return 209715201;"),
    ("request_files", "return 20;", "return 21;"),
    ("file_edge", "received > file_max()", "received >= file_max()"),
    ("request_edge", "request_total > request_max()", "request_total >= request_max()"),
    ("wait_zero", "return wait > 0", "return wait >= 0"),
    ("wait_deadline", "any_progress && now < deadline;", "any_progress && now <= deadline;"),
    ("wait_idle", "return wait > 0 && any_progress &&", "return wait > 0 &&"),
    ("progress_total", "if has_total {", "if !has_total {"),
    ("done_path", "if has_path {", "if !has_path {"),
    ("cancelled", "return Line::Cancelled;", "return Line::Failed;"),
    ("drop_running", "return retired && !any_progress;", "return retired && any_progress;"),
    ("retire_absent", "return present && matches;", "return matches;"),
    ("progress_received_only", "State::Progress => if entry.received > total { entry.received } else { total },",
     "State::Progress => entry.received,"),
    ("done_zero", "State::Done => entry.received,", "State::Done => 0,"),
    ("closed_counts", "_ => 0,", "_ => entry.received,"),
    ("tail_running", "return Tail::StillRunning;", "return Tail::End;"),
)


def run(command, *, payload=None, check=True):
    result = subprocess.run(list(map(str, command)), cwd=HERE, input=payload, text=True,
                            capture_output=True, timeout=240)
    if check and result.returncode:
        raise RuntimeError(f"{command}\n{result.stdout}\n{result.stderr}")
    return result


def check_source(lair_copy):
    if lair_copy is None:
        source = run(["git", "-C", LAIR, "show", f"{COMMIT}:{SOURCE}"]).stdout
    else:
        source = (lair_copy / SOURCE).read_text(encoding="utf-8")
    pin = json.loads((HERE / "lair-lines.json").read_text(encoding="utf-8"))
    actual = source.splitlines()
    assert set(pin) == {f"{a}:{b}" for a, b in RANGES}
    for first, last in RANGES:
        pinned = pin[f"{first}:{last}"]
        assert len(pinned) == last - first + 1
        for number, line in enumerate(pinned, first):
            if number > len(actual) or line != actual[number - 1]:
                raise ValueError(f"Lair source differs from {COMMIT} at {SOURCE}:{number}")


def generate():
    cases = []

    def add(op, *args):
        cases.append({"op": op, "args": args})

    rng = Random(54007)
    states = list(range(5))
    file_max, request_max = 100 * 1024**2, 200 * 1024**2
    add("L")
    for a, b in product([0, file_max - 1, file_max, file_max + 1],
                        [0, request_max - 1, request_max, request_max + 1]):
        add("O", a, b)
    for state, total, path in product(states, [False, True], [False, True]):
        add("S", state, total, path)
    for a, b in product([False, True], repeat=2):
        add("d", a, b)
        add("r", a, b)
        if not (a and b):
            add("F", a, b)
    for wait, now, running in product([-1, 0, 1, 200], [99, 100, 101], [False, True]):
        add("W", wait, now, 100, running)
    add("B", [])
    for state, total in product(states, [None, 0, 1, file_max + 1]):
        add("B", [[state, 2, total]])
    add("B", [[0, file_max, request_max], [1, 5, request_max], [2, request_max, request_max]])
    for n, state in product([0, 1, 19, 20, 21], states):
        add("C", [state] * n)
    add("C", [0, 1] * 10 + [4, 3, 2])
    add("A", [])
    for state in [None, *states]:
        add("A", [state])
    for op in ("D", "R"):
        add(op, [])
        add(op, [[True, True, None], [True, False, []], [True, True, [0]],
                 [True, True, [1]], [False, True, [1]], [False, False, []]])
    for _ in range(150):
        add("O", rng.randrange(2 * file_max), rng.randrange(2 * request_max))
        add("B", [[rng.choice(states), rng.randrange(50_000_000),
                   rng.choice([None, 0, rng.randrange(80_000_000)])]
                  for _ in range(rng.randrange(30))])
        add("C", rng.choices(states, k=rng.randrange(70)))
        add("A", rng.choices([None, *states], k=rng.randrange(15)))
        lists = [[rng.choice([False, True]), rng.choice([False, True]),
                  None if rng.randrange(4) == 0 else rng.choices(states, k=rng.randrange(5))]
                 for _ in range(rng.randrange(15))]
        add("D", lists)
        add("R", lists)
        deadline = rng.randrange(100_000_000, 200_000_000)
        add("W", rng.randrange(-3, 10), deadline + rng.randrange(-3, 4), deadline,
            rng.choice([False, True]))
    return cases


def tokens(case):
    op, args = case["op"], case["args"]
    words = [op]

    def put(*values):
        words.extend("-" if value is None else str(int(value)) for value in values)

    if op == "B":
        put(len(args[0]))
        for entry in args[0]:
            put(*entry)
    elif op in "CA":
        states = [value for value in args[0] if value is not None]
        put(len(states), *states)
    elif op in "DR":
        put(len(args[0]))
        for retired, matches, states in args[0]:
            put(retired, matches, states is not None)
            if states is not None:
                put(len(states), *states)
    else:
        put(*args)
    return " ".join(words)


def oracle(scratch, lair_copy):
    check_source(lair_copy)
    cases = generate()
    data = scratch / "cases.json"
    data.write_text(json.dumps(cases), encoding="utf-8")
    expected = run(["node", HERE / "judge.mjs", HERE / "lair-lines.json", data]).stdout.splitlines()
    if len(expected) != len(cases):
        raise RuntimeError(f"Judge returned {len(expected)} results for {len(cases)} cases")
    return cases, expected, "\n".join(map(tokens, cases)) + "\n"


def build(backend, folder, source=None):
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
        extra = ["--cfg", "pruv_llvm", *llvm_lto.bench_link_args(os.environ.get("CLANG", "clang"), ir,
                                        REPO / "pruvc/runtime.c", rustc=rustc)]
    main = folder / "main.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                    .replace("@SOL@", str(binding))
                    .replace("@HAND@", str(HERE / "hand/agentdl.rs")), encoding="utf-8")
    executable = folder / "runner"
    run([rustc, "--edition=2021", "-O", main, "-o", executable, *extra])
    return executable, ""


def compare(executable, data, *, mutant=False):
    cases, expected, payload = data
    actual = run([executable, "cases"], payload=payload).stdout.splitlines()
    if len(actual) != len(cases):
        raise RuntimeError(f"Runner returned {len(actual)} results for {len(cases)} cases")
    differences = []
    for case, want, line in zip(cases, expected, actual):
        hand, pruv = line.split("\t")
        if not mutant and hand != want:
            differences.append(("hand", case, want, hand))
        port_expected = "-" if case["op"] in HAND_ONLY else want
        if pruv != port_expected:
            differences.append(("pruv", case, port_expected, pruv))
    return differences


def cases_mode(scratch, data):
    counts = Counter(case["op"] for case in data[0])
    off = sum(counts[op] for op in HAND_ONLY)
    failed = False
    for backend in BACKENDS:
        executable, error = build(backend, scratch / backend)
        if error:
            print(f"rs/{backend}: {error}", flush=True)
            failed = True
            continue
        differences = compare(executable, data)
        print(f"rs/{backend}: {len(data[0])} hand, {len(data[0]) - off} port, "
              f"{off} hand-only, {len(differences)} unexplained differences, 0 KD", flush=True)
        print(dict(sorted(counts.items())), flush=True)
        for difference in differences[:8]:
            print(difference, flush=True)
        failed |= bool(differences)
    return failed


def proof_rejected(error):
    for line in error.splitlines():
        try:
            diagnostic = json.loads(line)
        except ValueError:
            continue
        if diagnostic.get("stage") == "verify" and diagnostic.get("code") == "ensures":
            return True
    return False


def mutants_mode(scratch, data):
    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    killed = 0
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise RuntimeError(f"Stale mutant {name}")
        executable, error = build("rust", scratch / name, source.replace(old, new, 1))
        if proof_rejected(error):
            status = "killed by postcondition"
            killed += 1
        elif error:
            status = f"build failure, not counted: {error}"
        else:
            differences = compare(executable, data, mutant=True)
            status = f"killed by {len(differences)} cases" if differences else "SURVIVED"
            killed += bool(differences)
        print(f"{name}: {status}", flush=True)
    print(f"Mutants killed: {killed}/{len(MUTANTS)}", flush=True)
    return killed != len(MUTANTS)


def smoke_sample(executable, cell, lane, rounds):
    result = run(["/usr/bin/time", "-v", executable, "perf", cell, lane, rounds])
    ns, alloc, heap, check = map(int, result.stdout.split())
    rss = int(re.search(r"Maximum resident set size \(kbytes\):\s*(\d+)", result.stderr)[1])
    return (ns, alloc, heap, rss), check


def ratio(hand, pruv):
    return f"{pruv / hand:.6f}x" if hand else "1.000000x (0/0)" if not pruv else "∞"


def perf_mode(scratch, rounds):
    if sys.platform != "linux":
        raise RuntimeError("Perf smoke needs the Linux lane and /usr/bin/time -v")
    failed = False
    for backend in BACKENDS:
        executable, error = build(backend, scratch / backend)
        if error:
            print(f"rs/{backend}: {error}", flush=True)
            failed = True
            continue
        for cell in ("request_bytes", "droppable_lists", "over_limit", "file_count_refused"):
            if cell not in ("over_limit", "request_bytes"):
                hand, _ = smoke_sample(executable, cell, "hand", rounds)
                print(f"rs/{backend} {cell}: hand={hand} port=unported", flush=True)
                continue
            # Alternate hand and port samples (K=5) and keep the per-metric median.
            samples = {"hand": [], "pruv": []}
            checks = set()
            for k in range(5):
                for lane in (("hand", "pruv") if k % 2 == 0 else ("pruv", "hand")):
                    values, check = smoke_sample(executable, cell, lane, rounds)
                    samples[lane].append(values)
                    checks.add(check)
            if len(checks) != 1:
                raise RuntimeError(f"Smoke checksum mismatch {backend}/{cell}: {checks}")
            hand, pruv = (tuple(sorted(col)[2] for col in zip(*samples[lane])) for lane in ("hand", "pruv"))
            print(f"rs/{backend} {cell}: hand={hand} port={pruv} "
                  f"ratios={tuple(ratio(h, p) for h, p in zip(hand, pruv))}", flush=True)
    return failed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["cases", "mutants", "perf"])
    parser.add_argument("--lair-copy", type=lambda value: Path(value).resolve())
    parser.add_argument("--rounds", type=int, default=7)
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    with tempfile.TemporaryDirectory(prefix=".agentdl-", dir=HERE) as temp:
        scratch = Path(temp)
        # Keep compiler/linker scratch and Python imports inside the bench scope.
        os.environ["TMPDIR"] = temp
        os.environ["LC_ALL"] = "C"
        tempfile.tempdir = temp
        if args.mode == "perf":
            return perf_mode(scratch, args.rounds)
        data = oracle(scratch, args.lair_copy)
        return cases_mode(scratch, data) if args.mode == "cases" else mutants_mode(scratch, data)


if __name__ == "__main__":
    sys.exit(main())
