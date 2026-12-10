"""Run the screen command and instruction cases, mutants and performance cells."""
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
ROOT = HERE / "root.pruv"
HAND = HERE / "hand/screencall.rs"
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
COMMIT = "6e7cbdaa"
SOURCES = ("src/logic/screen-command-call.ts", "src/logic/app-instructions.ts", "src/shared/app-action-wire.ts")
MUTANTS = (
    ("smaller-byte-limit", "return json_bytes <= 4096;", "return json_bytes <= 4095;"),
    ("bad-time-rejects", "    let deadline: bool = time_ok",
     "    if !remaining { return -1; }\n    let deadline: bool = time_ok"),
    ("keep-memory", "    if memory {", "    if true {"),
    ("ignore-codex", "    if codex {", "    if false {"),
    ("accept-kind-three", "value_kinds[i] > 2", "value_kinds[i] > 3"),
)


def run(command):
    result = subprocess.run(list(map(str, command)), capture_output=True, text=True, encoding="utf-8", timeout=600)
    if result.returncode:
        raise RuntimeError(f"{command}: exit {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result.stdout


def prepare(work, args):
    lair = work / "lair"
    for source in SOURCES:
        target = lair / source
        target.parent.mkdir(parents=True, exist_ok=True)
        content = ((args.lair_copy / source).read_text(encoding="utf-8") if args.lair_copy
                   else run(["git", "-C", LAIR, "show", f"{COMMIT}:{source}"]))
        target.write_text(content, encoding="utf-8")
    wire = work / "cases.txt"
    judge = [os.getenv("NODE", "node"), HERE / "judge.mjs", lair, args.seed, args.random]
    count = int(run([*judge, "--wire", wire]))
    return judge, wire, count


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


def check_structure():
    pattern = re.compile(r"^(?:pub )?fn (\w+)", re.M)
    pruv, hand = (pattern.findall(file.read_text()) for file in (ROOT, HAND))
    if pruv != hand:
        raise RuntimeError(f"function order differs: {pruv} != {hand}")
    print(f"structure: {len(pruv)} functions in the same order", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, help=f"source tree at {COMMIT}")
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("--hand-only", action="store_true")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=2500, help="seeded random call cases")
    parser.add_argument("--rounds", type=int, default=11)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("--rounds must be positive and --random nonnegative")
    if args.hand_only and args.only != "cases":
        parser.error("--hand-only requires --only cases")

    check_structure()
    harness = (HERE / "harness.rs").read_text().replace("@HAND@", str(HAND))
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
            return common.build(compiler, compiler_run, "rs", backend, root, directory,
                                harness, "screencall",
                                ["--manifest", str(root.with_name("pruv.json"))])

        failed, clean = False, False
        for backend in ("rust",) if args.only == "mutants" else ("rust", "llvm"):
            directory = work / backend
            label = f"rs/{backend}"
            try:
                exe = build(backend, ROOT, directory)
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
                raise RuntimeError("mutants require a passing rs/rust baseline")
            root = ROOT.read_text()
            killed = 0
            for name, before, after in MUTANTS:
                if root.count(before) != 1:
                    raise RuntimeError(f"mutation anchor must be unique: {name}")
                directory = work / name
                directory.mkdir()
                mutant = directory / ROOT.name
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
