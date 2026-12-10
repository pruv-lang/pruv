#!/usr/bin/env python3
"""Compare the pinned Lair decisions with hand Rust and the two rs backends."""
import argparse
from collections import Counter
import hashlib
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

LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
LAIR_COMMIT = "dc75b4738"
SOURCE = "src/desktop/browser/agent-downloads.ts"
# The judged Lair lines: (file, first line, last line, sha256 of those lines joined by "\n").
RANGES = [
    (SOURCE, 17, 19, "a99772dd7ba356b4cdc1228b1090ba0df7bbaf15551922623b7730ef06c28a6b"),  # limits
    (SOURCE, 94, 94, "357aa6a394b9af3b2dd4563fe963780b01d265027f31763310286ff855247d67"),  # requestBytes
    (SOURCE, 113, 126, "48010ae7228efe30a52ecfb4a996381a66fca9a132c500be93f7fa3e4ed0b817"),  # drop / retire lists
    (SOURCE, 157, 160, "626318976aaf993fead0b8b15a8a7fe191adf51fb16b25737b6b13f920768a1b"),  # start checks
    (SOURCE, 178, 178, "bb41ed70fb4123fbbd5c7f3081cef71127e0b5cf6bd5a291e6832140c58ebcf3"),  # overLimit
    (SOURCE, 210, 212, "99a2f6ae705e203e042a633bfb041ceba81c2f1aca228aed351fcd441e9ee0b3"),  # anyRunning
    (SOURCE, 214, 215, "531fca5ce42323f5d1e91bae1d59ea81a005301d8af383fe93b5cb90dd277b3a"),  # downloadState
    (SOURCE, 217, 230, "d030ba4d55795acc0878ec3cf36912abad92f5591bcd00696692bedeb48dcc5c"),  # downloadsForAgent
]
BACKENDS = ("rust", "llvm")
U64_MAX = 18446744073709551615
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
    ("count_failed", "state == State::Progress || state == State::Done {",
     "state == State::Progress || state == State::Done || state == State::Failed {"),
    ("count_19", "if counted == request_files() {", "if counted + 1 == request_files() {"),
    ("running_done", "if vec_get::<State>(states, i) == State::Progress {",
     "if vec_get::<State>(states, i) == State::Progress || vec_get::<State>(states, i) == State::Done {"),
    ("drop_keeps_absent", "if list.retired && !(", "if list.retired && list.present && !("),
    ("retire_ignores_match", "retire_key(list.present, list.matches)", "retire_key(list.present, true)"),
)


def run(command, *, payload=None, check=True):
    result = subprocess.run(list(map(str, command)), cwd=HERE, input=payload, text=True,
                            capture_output=True, timeout=240)
    if check and result.returncode:
        raise RuntimeError(f"{command}\n{result.stdout}\n{result.stderr}")
    return result


def cut_source(scratch, lair_copy):
    """Check every range of RANGES by number and hash; write them as {"first:last": [lines]} for judge.mjs."""
    if lair_copy is None:
        source = run(["git", "-C", LAIR, "show", f"{LAIR_COMMIT}:{SOURCE}"]).stdout
    else:
        source = (lair_copy / SOURCE).read_text(encoding="utf-8")
    actual = source.split("\n")
    cut = {}
    for name, first, last, digest in RANGES:
        lines = actual[first - 1:last]
        if hashlib.sha256("\n".join(lines).encode()).hexdigest() != digest:
            raise ValueError(f"{name}:{first}-{last} is not the text of {LAIR_COMMIT}")
        cut[f"{first}:{last}"] = lines
    print(f"source: {len(RANGES)} ranges match {LAIR_COMMIT} (number, sha256)", flush=True)
    path = scratch / "lines.json"
    path.write_text(json.dumps(cut), encoding="utf-8")
    return path


def fixed():
    """Inputs the random generator rarely or never makes."""
    cases = []

    def add(op, *args):
        cases.append({"op": op, "args": args})

    states = list(range(5))
    file_max, request_max = 100 * 1024**2, 200 * 1024**2
    for op in ("C", "A", "D", "R"):
        add(op, [])
    for s in states:
        add("C", [s])
        add("A", [s])
        add("A", [s, 2, 2])
        add("A", [2, 2, s])
        for retired, matches in product([False, True], repeat=2):
            for op in ("D", "R"):
                add(op, [[retired, matches, [s]]])
                add(op, [[retired, matches, [s, 2, 2]], [retired, matches, [2, 2, s]]])
    for n in (19, 20, 21):
        others = []
        for i in range(n):
            others += [i % 2, 2 + i % 3]
        add("C", others)
    for retired, matches in product([False, True], repeat=2):
        for op in ("D", "R"):
            add(op, [[retired, matches, None]])
            add(op, [[retired, matches, None], [retired, matches, []]])
    for op in ("D", "R"):
        add(op, [[True, True, [1, 2, 3, 4, 0]]])
    add("B", [[1, U64_MAX - 1, None], [1, 2, None]])
    add("O", file_max, request_max)
    for wait in (-1, 0, 1):
        for running in (False, True):
            add("W", wait, 100, 100, running)
    return cases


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
    lines = cut_source(scratch, lair_copy)
    extra = fixed()
    cases = generate() + extra
    print(f"cases: {len(cases) - len(extra)} generated, {len(extra)} fixed", flush=True)
    data = scratch / "cases.json"
    data.write_text(json.dumps(cases), encoding="utf-8")
    expected = run(["node", HERE / "judge.mjs", lines, data]).stdout.splitlines()
    if len(expected) != len(cases):
        raise RuntimeError(f"Judge returned {len(expected)} results for {len(cases)} cases")
    # Spec difference: both ports saturate the byte sum at the u64 maximum, a JS number cannot.
    saturated = [i for i, case in enumerate(cases)
                 if case["op"] == "B" and sum(entry[1] for entry in case["args"][0] if entry[0] == 1) > U64_MAX]
    assert len(saturated) == 1
    for i in saturated:
        assert expected[i] != str(U64_MAX)
        expected[i] = str(U64_MAX)
    return cases, expected, "\n".join(map(tokens, cases)) + "\n"


def check_structure():
    """root.pruv against the hand: the same types (member names) and fns in file order, and per fn the same count of
    loops and vector creations / pushes. `List.present` is the one root-only member: with `List.states` it stands
    for the hand's `states: Option<Vec<State>>` (LMAPQY-G3)."""
    hand = re.sub(r"//[^\n]*", "", (HERE / "hand/agentdl.rs").read_text(encoding="utf-8"))
    root = re.sub(r"//[^\n]*", "", (HERE / "root.pruv").read_text(encoding="utf-8"))

    def types(src):
        found = re.findall(r"^(?:pub )?(struct|enum) (\w+) \{(.*?)\}", src, re.M | re.S)
        return [(kind, name, [m.strip()[4:] if m.strip().startswith("pub ") else m.strip()
                              for m in body.split(",") if m.strip()])
                for kind, name, body in found]

    def names(found):
        return [(kind, name, [m.split(":")[0] for m in members]) for kind, name, members in found]

    def fns(src):
        marks = list(re.finditer(r"^(?:pub )?(?:fn|struct|enum) (\w+)", src, re.M))
        ends = [m.start() for m in marks[1:]] + [len(src)]
        return {m.group(1): src[m.start():end] for m, end in zip(marks, ends) if "fn " in m.group(0)}

    def shape(body, patterns):
        return len(re.findall(r"\b(?:while|for) ", body)), tuple(len(re.findall(p, body)) for p in patterns)

    ht, rt = names(types(hand)), names(types(root))
    rt = [(kind, name, [m for m in members if (name, m) != ("List", "present")]) for kind, name, members in rt]
    hf, rf = fns(hand), fns(root)
    diffs = 0
    if ht != rt:
        diffs += 1
        print(f"types differ: hand {ht}\n  root {rt}")
    if list(hf) != list(rf):
        diffs += 1
        print(f"fns differ: hand {list(hf)}\n  root {list(rf)}")
    for name in hf:
        if name not in rf:
            continue
        # Contract quantifiers (`forall k in`) hold no `while` / `for ` word.
        h = shape(hf[name], (r"Vec::new\(", r"\.push\("))
        r = shape(rf[name], (r"vec_new::", r"vec_push::"))
        if h != r:
            diffs += 1
            print(f"  {name}: hand loops/vecs {h}, root {r}")
    print("language-forced difference: List.present + List.states (root) for List.states: Option (hand), LMAPQY-G3")
    print(f"structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)", flush=True)
    return bool(diffs)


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
        if pruv != want:
            differences.append(("pruv", case, want, pruv))
    return differences


def cases_mode(scratch, data):
    counts = Counter(case["op"] for case in data[0])
    failed = False
    for backend in BACKENDS:
        executable, error = build(backend, scratch / backend)
        if error:
            print(f"rs/{backend}: {error}", flush=True)
            failed = True
            continue
        differences = compare(executable, data)
        print(f"rs/{backend}: {len(data[0])} hand, {len(data[0])} port, 0 hand-only, "
              f"{len(differences)} unexplained differences, 1 by spec (u64 saturation)", flush=True)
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
    parser.add_argument("mode", choices=["cases", "mutants", "structure", "perf"])
    parser.add_argument("--lair-copy", type=lambda value: Path(value).resolve())
    parser.add_argument("--rounds", type=int, default=7)
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    if args.mode == "structure":
        return check_structure()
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
