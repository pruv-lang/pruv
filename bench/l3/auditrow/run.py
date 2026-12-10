"""Compare the audit decisions with pinned Lair code and run mutation and timing smoke tests."""
import argparse
import importlib.util
import json
import os
from datetime import datetime, timezone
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

SOURCES = [Path("src/backend") / name for name in ("audit-log.ts", "input-limits.ts")]
MUTANTS = {
    "reject a 120-byte ID": ("n > 120", "n >= 120"),
    "reject the exact month cutoff": ("civil_month_ms(year, month) <= cutoff_ms",
                                      "civil_month_ms(year, month) < cutoff_ms"),
    "shift Date.UTC year adjustment by a century": ("year = year + 1900;", "year = year + 1800;"),
    "keep the cursor event": ("i64(n))) <= 0 {", "i64(n))) < 0 {"),
    "drop all participant device IDs": ("if device_ok { return 3; }", "if !device_ok { return 3; }"),
}


def run(command):
    result = subprocess.run(list(map(str, command)), capture_output=True, text=True, timeout=600)
    if result.returncode:
        raise RuntimeError(f"{command}: exit {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result.stdout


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
        " ".join([op, *(encode(v) for v in (values[:4] if op == "actor_code" else values))]) + "\n"
        for op, *values in fixtures
    ), encoding="ascii")
    return lair, fixture, wire, len(fixtures)


def cases(seed, random_count):
    rng = random.Random(seed)
    chars = "aZ09.:_-! \n\r\x00é한😀\ue000|"
    day_max, now_max = 100_000_000, 8_640_000_000_000_000

    def word(alphabet=chars, n=12):
        return "".join(rng.choices(alphabet, k=rng.randrange(n + 1)))

    def month_edge(year, month):
        year = year + 1900 if year < 100 else year
        dt = datetime(year + month // 12, month % 12 + 1, 1, tzinfo=timezone.utc)
        return int(dt.timestamp()) * 1000

    for op in ("text_max", "list_max", "page_max"):
        yield (op,)
    for op in ("id_ok", "key_ok"):
        for value in ("", "a", "a0", "0a", "a\n", "a\r", "\x00", "中", "A.:_-", "aé"):
            yield op, value
        for n in (39, 40, 41, 119, 120, 121):
            yield op, "a" * n
            yield op, "a" * (n - 1) + "!"
    for ch, n in product(("a", "é", "한", "😀"), (0, 98, 99, 100, 101, 198, 199, 200, 201, 600)):
        yield "text_cut", ch * n
        yield "text_cut", "a" * n + ch + "z"
    for kind, finite in product(range(-1, 8), (False, True)):
        yield "value_code", kind, finite
    for kind, person, device, desktop in product(range(-1, 6), (False, True), (False, True), (False, True)):
        yield "actor_code", kind, person, device, desktop
    yield "actor_code", 1, False, False, False, "device"
    yield "actor_code", 2, False, True, False, "person"
    yield "actor_code", 2, True, False, False, "device"
    for days, now in product((0, 1, day_max - 1, day_max), (0, 1, now_max)):
        yield "cutoff_of", days, now
    for year, month in product((0, 99, 100, 400, 1899, 1900, 1969, 1970, 2000, 2099, 2100), (0, 1, 2, 11, 12, 13, 99)):
        edge = month_edge(year, month)
        for delta in (-1, 0, 1):
            yield "month_expired", f"app-{year:04d}-{month:02d}.jsonl", 1, edge + delta
    for name in ("backend-9999-99.jsonl", "door-0000-00.jsonl", "app-2001-04.jsonl\n",
                 "other-2001-04.jsonl", "app-2001-0x.jsonl", "app-2o01-04.jsonl",
                 "app-2001_04.jsonl", "app-2001-04.jsonx", "app-2001-４.jsonl", ""):
        for source in (0, 1, 2, 3, 4):
            yield "month_expired", name, source, now_max
    for a, b in (("", ""), ("a", "aa"), ("ab", "ac"), ("😀", "\ue000"), ("\ue000", "😀")):
        yield "newer_first", a, "id", b, "id"
        yield "newer_first", "time", a, "time", b
    for before in ("", "b", "b|", "b|id", "b|id|", "|id", "|"):
        for at in ("a", "b", "c"):
            yield "keep_event", False, at, "id", "a", before, "cat", "", "", "", ""
    yield "keep_event", False, "😀", "a", "\ue000", "", "", "", "", "", ""
    yield "keep_event", False, "b", "😀", "a", "b|\ue000", "", "", "", "", ""
    for seen, want_cat, target, actor in product((False, True), ("", "cat", "other"), ("", "p"), ("", "p")):
        yield "keep_event", seen, "b", "id", "a", "", "cat", want_cat, "p", target, actor
    for present, limit in product((False, True), (-1, 0, 1, 2, 199, 200, 201, 2**63 - 1, -(2**63))):
        yield "page_limit", present, limit
    for limit in (-10, 0, 1, 20, 200, 300):
        for count in (limit - 1, limit, limit + 1):
            yield "page_more", count, limit

    for _ in range(random_count):
        for op, alphabet in (("id_ok", "abcXYZ09.:_-"), ("key_ok", "abcXYZ09")):
            yield op, word(rng.choice((chars, alphabet)), 130)
        yield "text_cut", word(rng.choice((chars, "aé", "한😀")), 350)
        yield "value_code", rng.randrange(-2, 8), bool(rng.randrange(2))
        yield "actor_code", rng.randrange(-2, 6), *(bool(rng.randrange(2)) for _ in range(3))
        yield "cutoff_of", rng.randrange(day_max + 1), rng.randrange(now_max + 1)
        year, month = rng.randrange(9992), rng.randrange(100)
        source = rng.randrange(1, 4)
        name = f"{('app', 'door', 'backend')[source - 1]}-{year:04d}-{month:02d}.jsonl"
        yield "month_expired", name if rng.randrange(4) else name + word(), rng.choice((0, source, 4)), month_edge(year, month) + rng.randrange(-2, 3)
        a, b, c, d = (word() for _ in range(4))
        yield "newer_first", a, b, rng.choice((a, c)), rng.choice((b, d))
        at, bar_at = rng.choices(("a", "b", "c", "😀", "\ue000"), k=2)
        yield "keep_event", rng.randrange(10) == 0, at, b, rng.choice(("", "b", "😀")), rng.choice(("", bar_at, bar_at + "|" + d)), "cat", rng.choice(("", "cat", "other")), rng.choice(("", "p")), rng.choice(("", "p", "q")), rng.choice(("", "p", "q"))
        yield "page_limit", bool(rng.randrange(2)), rng.randrange(-300, 500)
        limit = rng.randrange(-300, 500)
        yield "page_more", limit + rng.randrange(-2, 3), limit


def harness(_backend):
    return (HERE / "harness.rs").read_text().replace(
        '"hand/auditrow.rs"', json.dumps(str(HERE / "hand/auditrow.rs"), ensure_ascii=False)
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
            print(example)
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
                               harness("rust"), "auditrow", ["--manifest", str(manifest)])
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
    parser.add_argument("--lair-copy", type=Path, help=f"tree containing both pinned sources at {COMMIT}")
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
                                   directory, harness(backend), "auditrow", flags)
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
