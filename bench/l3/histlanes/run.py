"""LMAP-GD history graph case, mutation, and performance runner."""
import argparse
from collections import Counter
import importlib.util
import json
import os
from pathlib import Path
import random
import shutil
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
WORK = HERE / "work"
ROOT = HERE / "root.pruv"
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
COMMIT = "85998d42"
SOURCE = Path("src/renderer/history-graph.ts")
BACKENDS = ("rust", "llvm")

MUTANTS = {
    "color modulus": ("color % lane_colors()", "color % 7"),
    "width gap": ("(most - 1) * lane_gap()", "(most - 1) * 11"),
    "head match": ("has_head && string_eq(oid, head)", "string_eq(oid, head)"),
    "head reservation": ("if reserved { at = 1; }", "if reserved { at = 0; }"),
    "join clearing": ("active[at] = -1;", "active[at] = p;"),
    "through selection": ("if active[at] >= 0", "if active[at] > 0"),
    "merge threshold": ("end - start > 1", "end - start > 2"),
    "end flag": ("i == n - 1 && !more", "i == n - 1 && more"),
    "parent search": ("if p > start", "if p > start + 1"),
    "lane count": ("output[row + 2], max_lane + 1", "output[row + 2], max_lane"),
}


def make_lair_copy(directory):
    source = subprocess.check_output(["git", "-C", str(LAIR), "show", f"{COMMIT}:{SOURCE}"])
    target = directory / SOURCE
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_bytes(source)
    return directory


def gen_cases(seed, count):
    cases = []

    def add_layout(label, rows, head=None, more=False):
        commits = [{"oid": oid, "parents": parents} for oid, parents in rows]
        cases.append(dict(kind="layout", label=label, commits=commits, head=head, more=more))

    add_layout("empty", [])
    add_layout("empty with head", [], "a", True)
    add_layout("single root", [("a", [])])
    add_layout("single unseen parent", [("a", ["unseen"])], "a", True)
    linear = [("a", ["b"]), ("b", ["c"]), ("c", [])]
    for head in (None, "a", "b", "missing"):
        for more in (False, True):
            add_layout(f"linear head={head} more={more}", linear, head, more)
    add_layout("merge and reconvergence",
               [("a", ["b", "c"]), ("b", ["d"]), ("c", ["d"]), ("d", [])], "a")
    names = [f"p{i}" for i in range(12)]
    add_layout("octopus and color wrap", [("a", names)] + [(oid, []) for oid in names], "a")
    add_layout("duplicate oids and parents",
               [("a", ["x", "x", "b", "b"]), ("x", ["b"]), ("b", []), ("b", [])], "b")
    add_layout("duplicate HEAD overwrites a through lane",
               [("h", ["p"]), ("h", ["q"]), ("p", []), ("q", [])], "h")
    add_layout("unicode and empty OIDs",
               [("", ["한글", "😀"]), ("한글", ["é"]), ("😀", ["e\u0301"]), ("é", []), ("e\u0301", [])], "")
    add_layout("no head with empty and NUL OIDs", [("", ["\0", "y"]), ("\0", []), ("y", [])])
    add_layout("multiple roots", [(f"r{i}", []) for i in range(18)])

    rng = random.Random(seed)
    for k in range(count):
        n = rng.randrange(1, 55)
        oids = [f"{i:040x}" for i in range(n)]
        unseen = [f"{i:040x}" for i in range(n, n + 4)]
        rows = []
        for i, oid in enumerate(oids):
            pool = oids[i + 1:] + unseen
            degree = rng.choices([0, 1, 2, 3, 4, 8], weights=[2, 15, 6, 2, 1, 1])[0]
            rows.append((oid, rng.sample(pool, min(degree, len(pool)))))
        add_layout(f"dag {k}", rows, rng.choice([None, *unseen, *oids]), bool(rng.getrandbits(1)))

    for lanes in ([], [-4, 0], [1], [2, 10, 3], [2**60]):
        for cap in (-2**48, -2, 0, 1, 2, 12, 2**48):
            cases.append(dict(kind="width", label=f"{lanes}, cap={cap}", lanes=lanes, cap=cap))
    for color in [*range(41), 2**32 + 7, 2**53 - 1, 2**53 + 1, 2**63 - 1]:
        cases.append(dict(kind="color", label=str(color), color=str(color)))
    return cases


def encode(test):
    def hex_oid(value):
        return value.encode("utf-8").hex() or "-"

    if test["kind"] == "width":
        return " ".join(map(str, ["W", test["cap"], *test["lanes"]]))
    if test["kind"] == "color":
        return f'C {test["color"]}'
    head = test["head"]
    words = ["L", str(int(head is not None)), str(int(test["more"])), hex_oid(head or ""),
             str(len(test["commits"]))]
    for commit in test["commits"]:
        parents = commit["parents"]
        words.extend([hex_oid(commit["oid"]), str(len(parents)), *map(hex_oid, parents)])
    return " ".join(words)


def spec_judge(test, node_output):
    # JS Number rounds these input integers before taking the remainder.
    if test["kind"] == "color":
        color = int(test["color"])
        if int(float(color)) != color:
            return color % 8
    return node_output


def prepare_cases(args):
    tests = gen_cases(args.seed, args.random)
    copy = args.lair_copy or make_lair_copy(WORK / "lair")
    json_path = WORK / "cases.json"
    json_path.write_text(json.dumps(tests), encoding="utf-8")
    wire = WORK / "cases.txt"
    wire.write_text("".join(encode(test) + "\n" for test in tests), encoding="ascii")
    lines = subprocess.check_output([os.getenv("NODE", "node"), str(HERE / "judge.mjs"),
                                     str(copy), str(json_path)], text=True).splitlines()
    if len(lines) != len(tests):
        raise RuntimeError(f"Node returned {len(lines)} outputs for {len(tests)} cases")
    expected = [spec_judge(test, json.loads(line)) for test, line in zip(tests, lines)]
    print(f"fixtures: {dict(Counter(test['kind'] for test in tests))}; random DAGs: {args.random}", flush=True)
    return tests, wire, expected


def compare(exe, fixture, run, name, hand_only=False):
    tests, wire, expected = fixture
    lines = run([exe, "cases", wire]).splitlines()
    if len(lines) != len(tests):
        raise RuntimeError(f"{name}: {len(lines)} outputs for {len(tests)} cases")
    differences = Counter()
    for test, want, line in zip(tests, expected, lines):
        hand, pruv = map(json.loads, line.split("\t"))
        for impl, got in ([("hand", hand)] if hand_only else [("hand", hand), ("Pruv", pruv)]):
            if got != want:
                differences[impl] += 1
                if differences[impl] <= 3:
                    print(f"{name} {impl} {test['label']}: expected {str(want)[:240]}, got {str(got)[:240]}")
    counts = f"hand={differences['hand']}"
    if not hand_only:
        counts += f", Pruv={differences['Pruv']}"
    print(f"{name}: {len(tests)} cases, differences {counts}", flush=True)
    return differences


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=3000)
    parser.add_argument("--rounds", type=int, default=9)
    parser.add_argument("--hand-only", action="store_true", help="run cases or perf without the Pruv compiler")
    copies = parser.add_mutually_exclusive_group()
    copies.add_argument("--lair-copy", type=Path)
    copies.add_argument("--make-lair-copy", type=Path)
    args = parser.parse_args()
    if args.rounds <= 0 or args.random < 0:
        parser.error("rounds must be positive and random must be nonnegative")
    if args.make_lair_copy:
        make_lair_copy(args.make_lair_copy)
        return 0
    if args.hand_only and args.only not in ("cases", "perf"):
        parser.error("--hand-only requires --only cases or --only perf")

    WORK.mkdir(exist_ok=True)
    os.environ["TMPDIR"] = str(WORK)
    harness = (HERE / "harness.rs").read_text().replace("@HAND@", str(HERE / "hand/histlanes.rs"))
    fixture = prepare_cases(args) if args.only != "perf" else None
    if args.hand_only:
        def run(command):
            return subprocess.check_output(list(map(str, command)), text=True)

        path = WORK / "hand_main.rs"
        path.write_text(harness)
        exe = WORK / "hand_runner"
        rustc = os.getenv("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
        run([rustc, "--edition", "2021", "-O", "--cfg", "hand_only", path, "-o", exe])
        if args.only == "perf":
            print(run([exe, "perf", args.rounds]), end="")
            return 0
        return int(bool(compare(exe, fixture, run, "hand", hand_only=True)))

    spec = importlib.util.spec_from_file_location("l3_common", HERE.parent / "supervisor/common.py")
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    compiler, run = common.configure(WORK)
    flags = ["--manifest", str(HERE / "pruv.json")]
    executables = {}
    failed = False
    for backend in ("rust",) if args.only == "mutants" else BACKENDS:
        try:
            executables[backend] = common.build(compiler, run, "rs", backend, ROOT,
                                                WORK / backend, harness, "histlanes", flags)
        except RuntimeError as error:
            print(f"rs/{backend}: {error}", file=sys.stderr)
            failed = True

    baseline_clean = {}
    if args.only != "perf":
        for backend, exe in executables.items():
            baseline_clean[backend] = not compare(exe, fixture, run, f"rs/{backend}")
            failed |= not baseline_clean[backend]

    if args.only in (None, "mutants"):
        source = ROOT.read_text()
        killed = 0
        for index, (name, (before, after)) in enumerate(MUTANTS.items()):
            if source.count(before) != 1:
                raise RuntimeError(f"mutation anchor must be unique: {name}")
            if not baseline_clean.get("rust"):
                continue
            destination = WORK / f"mutant_{index}"
            destination.mkdir(exist_ok=True)
            mutant = destination / "root.pruv"
            mutant.write_text(source.replace(before, after, 1))
            manifest = destination / "pruv.json"
            manifest.write_bytes((HERE / "pruv.json").read_bytes())
            try:
                exe = common.build(compiler, run, "rs", "rust", mutant, destination,
                                   harness, f"histlanes_{index}", ["--manifest", str(manifest)])
            except RuntimeError as error:
                if "'stage': 'verify'" not in str(error):
                    print(f"mutant {name}: build error: {error}", file=sys.stderr)
                    continue
                print(f"mutant {name}: rejected by verify")
                killed += 1
                continue
            differences = compare(exe, fixture, run, f"mutant {name}")
            killed += int(differences["Pruv"] > 0 and differences["hand"] == 0)
        if not baseline_clean.get("rust"):
            print(f"mutants: blocked by rs/rust baseline ({len(MUTANTS)} defined)")
        else:
            print(f"mutants: {killed}/{len(MUTANTS)} killed")
        failed |= killed != len(MUTANTS)

    if args.only in (None, "perf"):
        for backend, exe in executables.items():
            print(f"rs/{backend}")
            print(run([exe, "perf", args.rounds]), end="")
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
