"""Judge hand Rust and both Pruv backends against Lair b7af0679."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
LAIR = Path("/Users/spica4345/Projects/lair")
COMMIT = "b7af0679"
SOURCES = (
    "src/backend/inputs/multi-send.ts",
    "src/backend/inputs/conversation-tags.ts",
    "src/backend/inputs/reply-summary.ts",
    "src/backend/inputs/browser-origins.ts",
    "src/backend/inputs/common.ts",
    "src/backend/requests/common.ts",
    "src/shared/session-run.ts",
    "src/shared/schedule-lists.ts",
    "src/shared/browser-origins.ts",
    "src/shared/contracts.ts",
    "src/shared/conversation-color.ts",
    "src/backend/conversation-color.ts"
,
)
MUTANTS = {
    "origin cap +1": ("return 300;", "return 301;"),
    "permit origin query": ("a == 47 || a == 63 || a == 35", "a == 47 || a == 35"),
    "skip session duplicate check": ("if duplicate(sessions) { return 15; }", ""),
    "skip request duplicate check": ("if duplicate(requests) { return 16; }", ""),
    "permit budget 16": ("value == 8))", "value == 8 || value == 16))"),
    "permit false terminal": ("terminal[i] != 0 && terminal[i] != 3", "terminal[i] != 0 && terminal[i] != 3 && terminal[i] != 4"),
    "permit absent selection text": ('string_eq(c, "selection") && t[3] != 1', 'string_eq(c, "selection") && t[3] != 1 && t[3] != 0'),
    "permit empty update": ("if t[1] == 0 && t[2] == 0 { return 22; }", ""),
    "ignore tag control chars": ("if control(s, i, a) { return Tag { code: 20, start: 0, end: 0 }; }", ""),
}


def run(command):
    result = subprocess.run(list(map(str, command)), capture_output=True, text=True, timeout=600)
    if result.returncode:
        raise RuntimeError(f"{command}: exit {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result.stdout


def copy_sources(tree):
    for source in SOURCES:
        target = tree / source
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(run(["git", "-C", LAIR, "show", f"{COMMIT}:{source}"]), encoding="utf-8")


def prepare(work, args):
    tree = args.lair_copy
    if tree is None:
        tree = work / "lair"
        copy_sources(tree)
    wire = work / "cases.txt"
    expected = work / "expected.json"
    run([os.getenv("NODE", "node"), HERE / "judge.mjs", tree, wire, expected, args.seed, args.random])
    return wire, json.loads(expected.read_text())


def compare(exe, lane, fixture, label):
    wire, expected = fixture
    lines = run([exe, lane, wire]).splitlines()
    if len(lines) != len(expected):
        raise RuntimeError(f"{label}/{lane}: {len(lines)} replies for {len(expected)} cases")
    differences = 0
    for index, (line, (kind, code, name)) in enumerate(zip(lines, expected)):
        actual, clean = line.split()
        verdict = int(actual)
        matches = 1 <= verdict <= 44 and verdict not in (20, 22, 43) if code == -1 else verdict == code
        if not matches or clean != name:
            if differences < 5:
                print(f"{label}/{lane} #{index} {kind}: expected {code} {name}, got {line}")
            differences += 1
    print(f"{label}/{lane}: {len(expected)} cases, {differences} unexplained", flush=True)
    return differences


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--prepare-lair-copy", type=Path, help="only write pinned sources inside this bundle")
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("--backend", choices=("both", "rust", "llvm"), default="both")
    parser.add_argument("--hand-only", action="store_true")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=250)
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1:
        parser.error("--random must be nonnegative and --rounds positive")
    if args.only == "mutants" and args.backend == "llvm":
        parser.error("the mutation lane uses rs/rust")
    if args.hand_only and args.only != "cases":
        parser.error("--hand-only requires --only cases")
    if args.prepare_lair_copy:
        tree = args.prepare_lair_copy.resolve()
        if HERE not in tree.parents or tree.exists():
            parser.error("--prepare-lair-copy requires a new directory inside this bundle")
        copy_sources(tree)
        return 0
    harness = (HERE / "harness.rs").read_text().replace(
        '"hand/msgtagsin.rs"', json.dumps(str(HERE / "hand/msgtagsin.rs"), ensure_ascii=False)
    )
    want_cases = args.only in (None, "cases", "mutants")
    want_mutants = args.only in (None, "mutants") and args.backend != "llvm"
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as directory:
        work = Path(directory)
        os.environ["TMPDIR"] = str(work)
        fixture = prepare(work, args) if want_cases else None
        if args.hand_only:
            source = work / "main.rs"
            source.write_text(harness)
            exe = work / "runner"
            rustc = os.getenv("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
            run([rustc, "--edition", "2021", "-O", "--cfg", "hand_only", source, "-o", exe])
            return int(bool(compare(exe, "hand", fixture, "hand-only")))

        spec = importlib.util.spec_from_file_location("l3_common", HERE.parent / "supervisor/common.py")
        common = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(common)
        compiler, compiler_run = common.configure(work)

        def build(source, backend, output):
            return common.build(compiler, compiler_run, "rs", backend, source, output, harness,
                                "msgtagsin", ["--manifest", str(source.with_name("pruv.json"))])

        failed = False
        clean_rust = False
        backends = ("rust", "llvm") if args.backend == "both" else (args.backend,)
        for backend in backends:
            if args.only == "mutants" and backend == "llvm":
                continue
            label = f"rs/{backend}"
            try:
                exe = build(HERE / "root.pruv", backend, work / backend)
                if want_cases:
                    hand = compare(exe, "hand", fixture, label)
                    pruv = compare(exe, "pruv", fixture, label)
                    clean = hand == pruv == 0
                    failed |= not clean
                    if backend == "rust":
                        clean_rust = clean
                if args.only in (None, "perf"):
                    print(f"{label} smoke", flush=True)
                    print(run([exe, "perf", args.rounds]), end="")
            except RuntimeError as error:
                print(f"{label}: {error}", file=sys.stderr, flush=True)
                failed = True

        if want_mutants and clean_rust:
            killed = 0
            root = (HERE / "root.pruv").read_text()
            for index, (name, (before, after)) in enumerate(MUTANTS.items()):
                if root.count(before) != 1:
                    raise RuntimeError(f"mutation anchor must be unique: {name}")
                mutant = work / f"mutant-{index}"
                mutant.mkdir()
                source = mutant / "root.pruv"
                source.write_text(root.replace(before, after, 1))
                shutil.copyfile(HERE / "pruv.json", source.with_name("pruv.json"))
                try:
                    exe = build(source, "rust", mutant)
                except RuntimeError as error:
                    message = str(error)
                    if re.search(r"['\"]stage['\"]\s*:\s*['\"]verify['\"]", message) and "timeout" not in message.lower():
                        print(f"mutant {name}: killed by verifier")
                        killed += 1
                        continue
                    raise
                killed += int(compare(exe, "pruv", fixture, f"mutant {name}") > 0)
            print(f"mutants: {killed}/{len(MUTANTS)} killed", flush=True)
            failed |= killed != len(MUTANTS)
        elif want_mutants:
            print("mutants skipped: rs/rust baseline is not clean", file=sys.stderr)
        return int(failed)


if __name__ == "__main__":
    sys.exit(main())
