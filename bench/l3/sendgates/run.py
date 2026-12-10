"""Compare the send gates with pinned Lair code and run mutation and timing smoke tests."""
import argparse
import importlib.util
import json
import os
from itertools import product
from pathlib import Path
import random
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
COMMIT = "16373fdf"
SOURCES = (
    "src/backend/attention-order.ts",
    "src/logic/screen-command-visibility.ts",
    "src/backend/participant-send.ts",
    "src/backend/schedule-credit-stop.ts",
)

MUTANTS = {
    "change delegation rank": ("if kind == 5 { return 5; }", "if kind == 5 { return 4; }"),
    "reverse equal-time items": ("return lt <= rt;", "return lt < rt;"),
    "ignore setting grade": ("return visibility == 2 || (visibility == 0 && (grade == 1 || grade == 2));",
                            "return visibility == 2 || (visibility == 0 && grade == 1);"),
    "allow draft revisions": ("if has_attachments || has_prepared || has_plan_revision || has_draft_revision || has_mode {",
                              "if has_attachments || has_prepared || has_plan_revision || has_mode {"),
    "ignore inherited budget": ("run[next] != 0 || budget[next] != 0", "run[next] != 0"),
}

def run(command):
    result = subprocess.run(list(map(str, command)), capture_output=True, text=True, timeout=600)
    if result.returncode:
        raise RuntimeError(f"{command}: exit {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result.stdout


def wire_values(op, args):
    def counted(values):
        return [len(values), *values]

    if op == "sort_attention":
        kinds, times, _ = args
        return [*counted(kinds), *times]
    if op == "hidden_ok":
        return args[:2]
    if op == "participant_code":
        return [*args[:5], *counted(args[5]), *args[6:11]]
    if op == "from_schedule":
        nodes, root = args
        starts, edges = [0], []
        for index, (_, _, _, recovery, ai, delegations, _) in enumerate(nodes):
            if recovery is not None and recovery != index:
                edges.append(recovery)
            if ai is not None:
                edges.append(ai)
            edges.extend(delegations)
            starts.append(len(edges))
        return [root, len(nodes), *(node[1] for node in nodes),
                *(node[2] for node in nodes), *starts, *counted(edges)]
    return args


def prepare(work, args):
    lair = args.lair_copy
    if lair is None:
        lair = work / "lair"
        for source in SOURCES:
            target = lair / source
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(subprocess.check_output(
                ["git", "-C", str(LAIR), "show", f"{COMMIT}:{source}"]
            ))
    fixtures = list(cases(args.seed, args.random))
    fixture = work / "cases.json"
    fixture.write_text(json.dumps(fixtures), encoding="ascii")

    def encode(value):
        if isinstance(value, str):
            return value.encode().hex() or "-"
        return str(int(value))

    wire = work / "cases.txt"
    wire.write_text("".join(
        " ".join([op, *(encode(v) for v in wire_values(op, values))]) + "\n"
        for op, *values in fixtures
    ), encoding="ascii")
    return lair, fixture, wire, len(fixtures)


def cases(seed, random_count):
    rng = random.Random(seed)
    flags = (False, True)
    ids = ("", "p", "q", "한😀", "a\x00b")
    date_limit = 8_640_000_000_000_000
    for kind in range(13):
        yield "attention_rank", kind
    yield "sort_attention", [], [], 0
    yield "sort_attention", [0], [0], 1
    for a, b in product(range(13), repeat=2):
        yield "sort_attention", [a, b], [0, 0], 1
        yield "sort_attention", [a, b], [-date_limit, date_limit], 1
        yield "sort_attention", [a, b], [date_limit, -date_limit], 0
    for visibility, grade, screen in product(range(3), range(4), flags):
        if grade or not screen:
            yield "hidden_ok", visibility, grade, screen

    for run_as, participant, busy in product(flags, repeat=3):
        for person, owner, project, projects in (
            ("", "", "p", ["p"]), ("p", "", "p", ["p"]),
            ("p", "q", "p", ["p"]), ("p", "p", "", [""]),
            ("p", "p", "p", []), ("p", "p", "p", ["", "pq"]),
            ("p", "p", "p", ["p", "p"]), ("한😀", "한😀", "a\x00b", ["q", "a\x00b"]),
        ):
            for text_flags in product(flags, repeat=5):
                yield ("participant_code", run_as, participant, person, owner, project,
                       projects, *text_flags, busy)

    def node(session=0, run=0, budget=0, recovery=None, ai=None, delegations=(), human=None):
        return session, run, budget, recovery, ai, delegations, human

    yield "from_schedule", [node()], 0
    yield "from_schedule", [node(run=-1)], 0
    yield "from_schedule", [node(budget=2)], 0
    yield "from_schedule", [node(recovery=0, ai=0, delegations=[0]), node(run=1)], 0
    yield "from_schedule", [node(recovery=1), node(budget=-1)], 0
    yield "from_schedule", [node(ai=1), node(session=1, run=1, ai=0)], 0
    yield "from_schedule", [node(human=1), node(session=1, run=1)], 0
    yield "from_schedule", [node(delegations=[1, 2]), node(ai=2), node(ai=0, budget=1)], 0
    yield "from_schedule", [node(delegations=[1, 2]), node(ai=2), node(ai=0)], 0
    yield "from_schedule", [node(ai=i + 1) for i in range(499)] + [node(budget=1)], 0

    for _ in range(random_count):
        size = rng.randrange(100)
        yield "sort_attention", rng.choices(range(13), k=size), [
            rng.choice((rng.randrange(-date_limit, date_limit + 1), -1, 0, 1))
            for _ in range(size)], rng.randrange(size + 1)
        yield ("participant_code", *rng.choices(flags, k=2), *rng.choices(ids, k=3),
               rng.choices(ids, k=rng.randrange(8)), *rng.choices(flags, k=6))

        n = rng.randrange(1, 50)
        nodes = []
        for i in range(n):
            session = i % 3
            local = list(range(session, n, 3))
            ai, human = rng.choice((rng.randrange(n), None)), None
            if ai is None and rng.randrange(3) == 0:
                human = rng.randrange(n)
            nodes.append(node(session, rng.choice((-1, 0, 0, 0, 0)),
                              rng.choice((2, 0, 0, 0, 0)), rng.choice([None, *local]), ai,
                              rng.choices(local, k=rng.randrange(4)), human))
        yield "from_schedule", nodes, rng.randrange(n)


def harness(_backend):
    return (HERE / "harness.rs").read_text().replace(
        '"hand/sendgates.rs"', json.dumps(str(HERE / "hand/sendgates.rs"), ensure_ascii=False)
    )


def compare(exe, fixture, directory, label, hand_only=False):
    lair, spec, wire, count = fixture
    outputs = []
    for lane in ("hand",) if hand_only else ("hand", "pruv"):
        output = directory / f"{lane}.jsonl"
        output.write_text(run([exe, lane, wire]), encoding="ascii")
        outputs.append(output)
    command = [os.getenv("NODE", "node"), HERE / "judge.mjs", lair, spec, *outputs]
    reports = json.loads(run(command))
    differences = []
    for lane, report in zip(("hand", "pruv"), reports):
        differences.append(report["differences"])
        print(f"{label}/{lane}: {count} cases, {differences[-1]} unexplained, known {report['known']}", flush=True)
        for example in report["examples"]:
            print(json.dumps(example, ensure_ascii=False)[:650])
    return differences


def mutate(common, compiler, compiler_run, work, fixture):
    root = (HERE / "root.pruv").read_text()
    killed = 0
    for index, (name, (before, after)) in enumerate(MUTANTS.items()):
        if root.count(before) != 1:
            raise RuntimeError(f"mutation anchor must be unique: {name}")
        directory = work / f"mutant-{index}"
        directory.mkdir()
        source = directory / "root.pruv"
        source.write_text(root.replace(before, after, 1))
        manifest = directory / "pruv.json"
        shutil.copyfile(HERE / "pruv.json", manifest)
        try:
            exe = common.build(compiler, compiler_run, "rs", "rust", source, directory,
                               harness("rust"), "sendgates", ["--manifest", str(manifest)])
        except RuntimeError as error:
            if "'stage': 'verify'" in str(error) and "timeout" not in str(error).lower():
                print(f"mutant {name}: killed by verifier")
                killed += 1
                continue
            raise
        hand, pruv = compare(exe, fixture, directory, f"mutant {name}")
        killed += int(hand == 0 and pruv > 0)
    print(f"mutants: {killed}/{len(MUTANTS)} killed")
    return killed == len(MUTANTS)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, help=f"tree containing the four pinned sources at {COMMIT}")
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("--hand-only", action="store_true", help="use rustc and Node only")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=250)
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1:
        parser.error("--random must be nonnegative and --rounds positive")
    if args.hand_only and args.only != "cases":
        parser.error("--hand-only requires --only cases")
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as temp:
        work = Path(temp)
        os.environ["TMPDIR"] = str(work)
        fixture = prepare(work, args) if args.only != "perf" else None
        if args.hand_only:
            main_rs = work / "main.rs"
            main_rs.write_text(harness("rust"))
            exe = work / "runner"
            rustc = os.getenv("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
            run([rustc, "--edition", "2021", "-O", "--cfg", "hand_only", main_rs, "-o", exe])
            return int(any(compare(exe, fixture, work, "hand-only", hand_only=True)))

        module = importlib.util.spec_from_file_location("l3_common", HERE.parent / "supervisor/common.py")
        common = importlib.util.module_from_spec(module)
        module.loader.exec_module(common)
        compiler, compiler_run = common.configure(work)
        flags = ["--manifest", str(HERE / "pruv.json")]
        failed = False
        rust_clean = False
        for backend in ("rust",) if args.only == "mutants" else ("rust", "llvm"):
            directory = work / backend
            label = f"rs/{backend}"
            try:
                exe = common.build(compiler, compiler_run, "rs", backend, HERE / "root.pruv",
                                   directory, harness(backend), "sendgates", flags)
                if fixture:
                    clean = not any(compare(exe, fixture, directory, label))
                    failed |= not clean
                    if backend == "rust":
                        rust_clean = clean
                if args.only in (None, "perf"):
                    print(label, flush=True)
                    print(run([exe, "perf", args.rounds]), end="")
            except RuntimeError as error:
                print(f"{label}: {error}", file=sys.stderr)
                failed = True
        if args.only in (None, "mutants"):
            if rust_clean:
                failed |= not mutate(common, compiler, compiler_run, work, fixture)
            else:
                print("mutants: blocked by rs/rust baseline", file=sys.stderr)
                failed = True
        return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
