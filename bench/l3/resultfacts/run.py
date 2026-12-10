"""Compare result-card decisions with pinned Lair, then run mutation and timing lanes."""
import argparse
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
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
COMMIT = "50cca85c"
SOURCES = ("src/renderer/result-card.ts", "src/shared/turn-outcome.ts", "src/shared/contracts.ts")
KINDS = ("usage-limit", "context-window", "retry-later", "auth", "policy", "sandbox", "other", "", "Auth")
SPACE = (*range(9, 14), 32, 0xA0, 0x1680, *range(0x2000, 0x200B),
         0x2028, 0x2029, 0x202F, 0x205F, 0x3000, 0xFEFF)
MUTANTS = {
    "omit emoji unit": ("if c >= 240 { units = units + 1; }", "if c >= 241 { units = units + 1; }"),
    "raise newline threshold": ("if units > 700 || lines >= 14", "if units > 700 || lines >= 15"),
    "drop BOM whitespace": ("c2 == 191 {", "c2 == 190 {"),
    "take engine before empty checkpoint": ("if has_checkpoint { return 0; }", "if has_checkpoint && n_changes == 0 { return 0; }"),
    "drop backslash separator": ("return byte == 47 || byte == 92;", "return byte == 47;"),
}


def cases(seed, trials):
    for kind in KINDS:
        yield "failure", kind
    for a, b in product((False, True), repeat=2):
        yield "class", a, b
        yield "counts", [[True, a, b], [False, a, b]]
    yield "counts", []
    for accounts in (False, True):
        yield "auth", accounts
    codes = {0, -1, -127}
    for code in (2, 126, 127, 130, 137, 143):
        codes.update((code - 1, code, code + 1))
    for code in sorted(codes):
        yield "exit", True, code
        yield "exit", False, code

    for units, char in product((699, 700, 701), ("x", "한", "é", "😀")):
        count, rest = divmod(units, 2 if char == "😀" else 1)
        yield "long", char * count + "x" * rest
    for lines in (13, 14, 15):
        yield "long", "\n" * lines
        yield "long", "한" + "\n😀" * lines

    for cp, marker in product((*SPACE, 0x85, 0x180E, 0x200B), ("[ ]", "[>]")):
        space = chr(cp)
        yield "open", marker + space + "한😀"
        yield "unfinished", marker + space + space + "한😀é" + space + "\n" + marker + space
        yield "unfinished", marker + " " + space + "한😀é" + space
    for detail in ("", "[", "[ ]", "[ ]x", "[x] done", " [ ] indented", "[>] a\r\n[ ] b",
                   "[ ] x", "[ ] ", "[>]x", "[ ]\n[>] b", "[ ] \n\n[>] y\n", "[ ] a b"):
        yield "open", detail
        yield "unfinished", detail

    for root in ("", "/", "\\", "/한😀", "/한😀/\\/", "C:\\tmp\\", "/root", "/root/\n", "x"):
        trimmed = root.rstrip("/\\")
        for path in ("", trimmed, trimmed + "/", trimmed + "/한é", trimmed + "\\😀",
                     trimmed + "extra/file", "another/file", "/한😀/nested"):
            yield "relative", path, root

    all_flags = [[f"file{i}", a, b] for i, (a,b) in enumerate(product((False, True), repeat=2))]
    for checkpoint, changes in product((None, [], all_flags), ([], ["file0", "other"])):
        yield "files", checkpoint, changes, []
        yield "files", checkpoint, changes, [["file0", True], ["file0", True],
            ["한😀", True], ["한😀", True], ["skip", False], ["other", True], ["", True]]

    rng = random.Random(seed)
    word = ("", "한", "x", "😀", "é", "a/b", "a\\b", "/")
    def flag():
        return bool(rng.getrandbits(1))
    for _ in range(trials):
        rows = [[flag(), flag(), flag()] for _ in range(rng.randrange(16))]
        yield "counts", rows
        detail = "\n".join(rng.choice(("[ ]", "[>]", "[x]", "")) +
                           rng.choice(("x", chr(rng.choice(SPACE)), "\u0085")) +
                           rng.choice(word) + chr(rng.choice(SPACE)) for _ in rows)
        yield "unfinished", detail
        yield "open", detail
        yield "long", "".join(rng.choices(("x", "한", "é", "😀"), k=rng.randrange(450))) + "\n" * rng.randrange(17)
        root = rng.choice(word)
        yield "relative", rng.choice((root, rng.choice(word))) + "/" + rng.choice(word), root + rng.choice(("", "/", "\\"))
        checkpoint = [[rng.choice(word), flag(), flag()] for _ in rows] if flag() else None
        yield "files", checkpoint, rng.choices(word, k=rng.randrange(5)), [[rng.choice(word), flag()] for _ in rows]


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
            target.write_text(run(["git", "-C", LAIR, "show", f"{COMMIT}:{source}"]), encoding="utf-8")
    fixtures = list(cases(args.seed, args.random))
    fixture = work / "cases.json"
    fixture.write_text(json.dumps(fixtures), encoding="ascii")
    wire = work / "cases.txt"
    judge = [os.getenv("NODE", "node"), HERE / "judge.mjs", lair, fixture]
    run([*judge, "--wire", wire])
    return judge, wire, len(fixtures)


def compare(exe, fixture, directory, label, lanes):
    judge, wire, count = fixture
    outputs = []
    for lane in lanes:
        output = directory / f"{lane}.jsonl"
        output.write_text(run([exe, lane, wire]), encoding="ascii")
        outputs.append(output)
    differences = []
    for lane, report in zip(lanes, json.loads(run([*judge, *outputs]))):
        differences.append(report["differences"])
        print(f"{label}/{lane}: {count} cases, {differences[-1]} unexplained", flush=True)
        for example in report["examples"]:
            print(json.dumps(example, ensure_ascii=False)[:650])
    return differences


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, help=f"source tree at {COMMIT}")
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("--hand-only", action="store_true")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=250)
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("--rounds must be positive and --random nonnegative")
    if args.hand_only and args.only != "cases":
        parser.error("--hand-only requires --only cases")

    harness = (HERE / "harness.rs").read_text().replace(
        '"hand/resultfacts.rs"', json.dumps(str(HERE / "hand/resultfacts.rs"), ensure_ascii=False))
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as temp:
        work = Path(temp)
        os.environ["TMPDIR"] = str(work)
        fixture = prepare(work, args) if args.only != "perf" else None
        if args.hand_only:
            main_rs = work / "main.rs"
            main_rs.write_text(harness)
            exe = work / "runner"
            rustc = os.getenv("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
            run([rustc, "--edition", "2021", "-O", "--cfg", "hand_only", main_rs, "-o", exe])
            return int(any(compare(exe, fixture, work, "hand-only", ("hand",))))

        spec = importlib.util.spec_from_file_location("l3_common", HERE.parent / "supervisor/common.py")
        common = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(common)
        compiler, compiler_run = common.configure(work)

        def build(backend, root, directory):
            return common.build(compiler, compiler_run, "rs", backend, root, directory, harness,
                                "resultfacts", ["--manifest", str(root.with_name("pruv.json"))])

        failed, clean = False, False
        for backend in ("rust",) if args.only == "mutants" else ("rust", "llvm"):
            directory = work / backend
            label = f"rs/{backend}"
            try:
                exe = build(backend, HERE / "root.pruv", directory)
                print(f"{label}: verified and built", flush=True)
                if fixture:
                    passed = not any(compare(exe, fixture, directory, label, ("hand", "pruv")))
                    failed |= not passed
                    if backend == "rust":
                        clean = passed
                if args.only in (None, "perf"):
                    print(run([exe, "perf", args.rounds]), end="")
            except RuntimeError as error:
                print(f"{label}: {error}", file=sys.stderr)
                failed = True

        if args.only in (None, "mutants"):
            if not clean:
                print("mutants: blocked by rs/rust baseline", file=sys.stderr)
                return 1
            root = (HERE / "root.pruv").read_text()
            killed = 0
            for index, (name, (before, after)) in enumerate(MUTANTS.items()):
                if root.count(before) != 1:
                    raise RuntimeError(f"mutation anchor must be unique: {name}")
                directory = work / f"mutant-{index}"
                directory.mkdir()
                mutant = directory / "root.pruv"
                mutant.write_text(root.replace(before, after, 1))
                shutil.copyfile(HERE / "pruv.json", directory / "pruv.json")
                try:
                    exe = build("rust", mutant, directory)
                except RuntimeError as error:
                    if "'stage': 'verify'" in str(error) and "timeout" not in str(error).lower():
                        print(f"mutant {name}: killed by verifier")
                        killed += 1
                        continue
                    raise
                killed += int(compare(exe, fixture, directory, f"mutant {name}", ("pruv",))[0] > 0)
            print(f"mutants: {killed}/{len(MUTANTS)} killed")
            failed |= killed != len(MUTANTS)
        return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
