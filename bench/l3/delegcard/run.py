"""Run the pinned Lair oracle, hand Rust, and Pruv delegation card lanes."""
import argparse
from collections import Counter
import importlib.util
from itertools import product
import json
import os
from pathlib import Path
import random
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
COMMIT = "6e7cbdaa"
SOURCES = ("src/renderer/delegation.ts", "src/renderer/state.ts")
TIME = 8_640_000_000_000_000
SPACE = (*range(9, 14), 32, 0xA0, 0x1680, *range(0x2000, 0x200B),
         0x2028, 0x2029, 0x202F, 0x205F, 0x3000, 0xFEFF)
DELEGATION = ("running", "completed", "failed", "timeout", "stopped", "interrupted", "unknown")
OUTCOME = ("none", "done", "partial", "blocked", "empty", "unstructured")
TURN = ("running", "waiting-approval", "stopping", "completed", "failed", "interrupted", "unknown")
STEER = ("delivered", "sending", "accepted", "unknown")
MUTANTS = {
    "deadline excludes 300s": ("left_ms > soon_limit() {", "left_ms >= soon_limit() {"),
    "warning excludes 180s": ("elapsed >= warn_ms {", "elapsed > warn_ms {"),
    "trimming forgets BOM": ("c == 239 && c1 == 187 && c2 == 191", "c == 239 && c1 == 187 && c2 == 190"),
    "completed zero exit shows": ("&& !(exit_code == 0 && status == 1);", ";"),
    "queue held reversed": ("if queue_held[q] { 3 } else { 4 }", "if queue_held[q] { 4 } else { 3 }"),
    "delivered steer shown as unknown": ("if code == 12 { 0 } else { code }", "if code == 12 { 7 } else { code }"),
}


def fixtures(seed, trials):
    for cp in (*SPACE, 0x85, 0x180E, 0x200B, 0x2060):
        s = chr(cp)
        for text in (s, s + '한😀' + s, 'a' + s + '()', 'a' + s + 'b(tag)', s + '(tag)',
                     'a(' + s + ')', 'a(x)' + s, s + '\n' + s + 'é😀' + s + '\nnext'):
            yield "split", text
            yield "line", text
    for text in ("", "a", "a()", "()", "(x)(y)", "a(x(y))", "a (()x)", "a (x)(y)",
                 "a\r\n (x\u2028😀)", "\n abc(x)", "\u2029 abc(x)", "a(\0)", "x  \n\r\n  y"):
        yield "split", text
        yield "line", text

    for command in (False, True):
        for long in (0, 180, 1800, 17_280_000_000_000):
            yield "long", command, long
        for start, warn in product((None, 0, 1, -TIME, TIME), (None, -1, 0, 180_000, TIME)):
            yield "warn", command, start, warn
    for status, outcome, apply in product(DELEGATION[1:], OUTCOME, (None, False, True, "true")):
        yield "ended", status, outcome, apply
    for left in (None, "inf", -1, 0, 1, 299_999, 300_000, 300_001):
        yield "deadline", left
    for elapsed, warn, long in product(
        (None, -1, 0, 179_999, 180_000, 180_001, 1_799_999, 1_800_000, 1_800_001),
        (0, 180_000, None), (0, 1_800_000, None)
    ):
        yield "running", elapsed, warn, long

    for status, with_exit, mode, exit_code in product(
        DELEGATION[1:], (False, True), ("command", "worker"), (None, 0, -1, 42)
    ):
        item = dict(createdAt=10_000, completedAt=11_000, status=status, mode=mode, exitCode=exit_code)
        yield "state", item, with_exit, 12_000, 1800, None
    for complete in (None, "", "invalid", 0, 9_999, 10_000, 10_001, 10_999, 11_000, 11_001, TIME):
        yield "state", dict(status="completed", createdAt=10_000, completedAt=complete), True, 0, 1800, None
    yield "state", dict(status="completed", createdAt=-TIME + 1, completedAt=TIME), True, 0, 1800, None
    for mode, created, clock, warn in product(("command", "worker"), (0, -TIME, "invalid"),
            (0, 179_999, 180_000, 180_001, 1_800_000, TIME), (None, 180_000)):
        yield "state", dict(status="running", mode=mode, createdAt=created), True, clock, 1800, warn
    yield "state", dict(status="running", mode="worker", createdAt=-TIME), True, TIME - 1, 1800, TIME
    yield "state", dict(status="running", mode="worker", createdAt=-TIME), True, TIME, 1800, TIME
    for status in TURN:
        yield "active", status
    for status in STEER:
        yield "steer", status

    basic = dict(id="d", turnId="t", status="completed", deliveryWait=True)
    for delivered, corrected, correction in product((None, "", "turn"), repeat=3):
        fields = {}
        for field, value in (("deliveredTurnId", delivered), ("correctedAt", corrected),
                             ("correctionDeliveredTurnId", correction)):
            if value is not None:
                fields[field] = value
        yield "correction", fields
        for status in DELEGATION:
            yield "delivery", dict(turns=[]), {**basic, **fields, "status": status}

    first_turn = dict(id="t", status="running")
    queue = [
        dict(state="held"),
        dict(state="queued", delivery=[]),
        dict(state="queued", delivery=["other", "d", "d"]),
        dict(state="held", delivery=["d"]),
    ]
    for entries in (queue, list(reversed(queue)), queue[:2], []):
        for first, last in product(STEER, repeat=2):
            session = dict(queue=entries, turns=[
                {**first_turn, "steers": [dict(status=first, delivery=["d"])]},
                dict(id="x", status="completed", steers=[
                    dict(status="unknown", delivery=["x"]),
                    dict(status=last, delivery=["d"]),
                    dict(status="accepted", delivery=[])],
                    delivery=dict(delegationIds=["x", "d"])),
            ])
            yield "delivery", session, basic
    for state in ("queued", "held"):
        yield "delivery", dict(turns=[], queue=[dict(state=state, delivery=["d"])]), basic
    yield "delivery", dict(turns=[{**first_turn, "steers": [dict(status="delivered", delivery=["d"])]}]), basic
    for status, duplicate, sibling in product(TURN, (False, True), ("none", "active", "canceled", "other", "self")):
        other = []
        if sibling != "none":
            other.append(dict(id="d" if sibling == "self" else "s",
                              turnId="x" if sibling == "other" else "t",
                              status="running", deliveryCanceled=sibling == "canceled"))
        session = dict(turns=[dict(id="t", status=status)] + ([first_turn] if duplicate else []),
                       delegations=other)
        yield "wait", session, basic
        yield "delivery", session, basic
    yield "delivery", dict(turns=[{**first_turn, "delivery": dict(delegationIds=["d"])}]), basic
    yield "delivery", dict(turns=[]), {**basic, "deliveryWait": False}

    for inp, cached in product((-10**15, -1, 0, 1, 100, 10**15),
                               (None, -10**15, -1, 0, 1, 99, 100, 101, 10**15)):
        yield "usage", dict(inputTokens=inp, outputTokens=13, cachedInputTokens=cached)
        if cached is not None:
            yield "fresh", inp, cached
    yield "usage", dict(inputTokens=10, outputTokens=0)

    rng = random.Random(seed)
    word = ("", "a", "z", "é", "한", "😀", "(", ")", "\0", "\u0085", "\u200B", *map(chr, SPACE))
    def ids():
        return rng.choices(("d", "s", "t", "x", "", "다😀"), k=rng.randrange(5))
    for _ in range(trials):
        text = "".join(rng.choices(word, k=rng.randrange(35)))
        tag = "".join(rng.choices(word, k=rng.randrange(10)))
        text += rng.choice(("", "", "x(" + tag + ")", "(" + tag + ")\n"))
        yield "split", text
        yield "line", text

        def entry(status):
            row = {**status}
            if rng.randrange(4):
                row["delivery"] = ids()
            return row

        session = dict(turns=[
            dict(id=rng.choice(("t", "x", "")), status=rng.choice(TURN),
                 steers=[entry(dict(status=rng.choice(STEER))) for _ in range(rng.randrange(4))],
                 delivery=dict(delegationIds=ids()))
            for _ in range(rng.randrange(4))],
            delegations=[dict(id=rng.choice(("d", "s", "")), turnId=rng.choice(("t", "x", "")),
                              status=rng.choice(DELEGATION), deliveryCanceled=rng.choice((True, False)))
                         for _ in range(rng.randrange(6))],
            queue=[entry(dict(state=rng.choice(("held", "queued")))) for _ in range(rng.randrange(4))])
        yield "wait", session, basic
        yield "delivery", session, {**basic, "status": rng.choice(DELEGATION), "deliveryWait": rng.choice((True, False))}
        inp = rng.randint(-10**6, 10**6)
        cached = rng.choice((None, inp, inp - 1, inp + 1, rng.randint(-10**6, 10**6)))
        yield "usage", dict(inputTokens=inp, outputTokens=15, cachedInputTokens=cached)
        begin, end = rng.randint(-TIME, TIME), rng.randint(-TIME, TIME)
        yield "warn", False, begin, end
        yield "state", dict(status=rng.choice(DELEGATION[1:]), createdAt=begin, completedAt=end,
                            mode=rng.choice(("command", "worker")), exitCode=rng.choice((None, 0, 1))), True, 0, 1800, None


def run(args):
    result = subprocess.run(list(map(str, args)), capture_output=True, encoding="utf-8", timeout=600)
    if result.returncode:
        raise RuntimeError(f"{args[0]} exited {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result.stdout


def prepare(work, args):
    lair = args.lair_copy
    if lair is None:
        lair = work / "lair"
        for source in SOURCES:
            destination = lair / source
            destination.parent.mkdir(parents=True, exist_ok=True)
            destination.write_text(run(["git", "-C", os.getenv("LAIR_REPO", LAIR),
                                       "show", f"{COMMIT}:{source}"]), encoding="utf-8")
    cases = list(fixtures(args.seed, args.random))
    source = work / "cases.json"
    source.write_text(json.dumps(cases), encoding="ascii")
    wire = work / "cases.txt"
    answers = json.loads(run([os.getenv("NODE", "node"), HERE / "judge.mjs", lair, source, wire]))
    if len(answers) != len(cases):
        raise RuntimeError(f"oracle returned {len(answers)} answers for {len(cases)} cases")
    return cases, wire, answers


def compare(exe, lane, prepared, label):
    cases, wire, answers = prepared
    got = run([exe, lane, wire]).splitlines()
    if len(got) != len(answers):
        raise RuntimeError(f"{label}: received {len(got)} answers for {len(answers)} cases")
    differences = [(case, answer, value)
                   for case, answer, value in zip(cases, answers, got) if value != answer["expected"]]
    known = Counter(answer["known"] for answer in answers if answer["known"])
    print(f"{label}: {len(got)} cases, {len(differences)} unexplained differences; "
          f"known differences judged by spec: {dict(known)}", flush=True)
    for case, answer, value in differences[:8]:
        print(f"  {case!r}: expected {answer['expected']!r}, got {value!r} (Lair {answer['lair']!r})")
    return len(differences)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("--hand-only", action="store_true")
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--rounds", type=int, default=9)
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=400)
    args = parser.parse_args()
    if args.hand_only and args.only != "cases":
        parser.error("--hand-only requires --only cases")
    if args.rounds < 1 or args.random < 0:
        parser.error("--rounds must be positive and --random nonnegative")

    rustc = os.getenv("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    harness = (HERE / "harness.rs").read_text().replace(
        '"hand/delegcard.rs"', json.dumps(str(HERE / "hand/delegcard.rs"), ensure_ascii=False))
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as temporary:
        work = Path(temporary)
        os.environ["TMPDIR"] = str(work)
        prepared = prepare(work, args) if args.only != "perf" else None

        if args.hand_only:
            main_rs = work / "main.rs"
            main_rs.write_text(harness, encoding="utf-8")
            exe = work / "runner"
            run([rustc, "--edition", "2021", "-O", "--cfg", "hand_only", main_rs, "-o", exe])
            return int(bool(compare(exe, "hand", prepared, "hand-only")))

        spec = importlib.util.spec_from_file_location("l3_common", HERE.parent / "supervisor/common.py")
        common = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(common)
        compiler, _ = common.configure(work)
        compiler.RUSTC = str(rustc)

        def build(backend, root, directory):
            return common.build(compiler, run, "rs", backend, root, directory, harness,
                                "delegcard", ["--manifest", str(root.with_name("pruv.json"))])

        failed = False
        rust_clean = False
        for backend in ("rust",) if args.only == "mutants" else ("rust", "llvm"):
            label = f"rs/{backend}"
            try:
                exe = build(backend, HERE / "root.pruv", work / backend)
                print(f"{label}: verified and built", flush=True)
                if prepared:
                    hand_diffs = compare(exe, "hand", prepared, f"{label}/hand")
                    pruv_diffs = compare(exe, "pruv", prepared, f"{label}/pruv")
                    failed |= bool(hand_diffs or pruv_diffs)
                    if backend == "rust":
                        rust_clean = not (hand_diffs or pruv_diffs)
                if args.only in (None, "perf"):
                    print(run([exe, "perf", args.rounds]), end="")
            except RuntimeError as error:
                print(f"{label}: {error}", file=sys.stderr)
                failed = True

        if args.only in (None, "mutants"):
            if not rust_clean:
                raise RuntimeError("mutants: rs/rust baseline failed")
            source = (HERE / "root.pruv").read_text()
            killed = 0
            for index, (name, (before, after)) in enumerate(MUTANTS.items()):
                if source.count(before) != 1:
                    raise RuntimeError(f"mutation anchor is not unique: {name}")
                directory = work / f"mutant-{index}"
                directory.mkdir()
                root = directory / "root.pruv"
                root.write_text(source.replace(before, after, 1), encoding="utf-8")
                shutil.copyfile(HERE / "pruv.json", root.with_name("pruv.json"))
                try:
                    exe = build("rust", root, directory)
                except RuntimeError as error:
                    message = str(error)
                    if "'stage': 'verify'" in message and "timeout" not in message.lower():
                        print(f"mutant {name}: killed by verifier")
                        killed += 1
                        continue
                    raise
                killed += int(bool(compare(exe, "pruv", prepared, f"mutant {name}")))
            print(f"mutants: {killed}/{len(MUTANTS)} killed")
            failed |= killed != len(MUTANTS)
        return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
