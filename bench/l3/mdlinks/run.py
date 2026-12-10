"""Compare the Markdown byte scans with pinned Lair and optionally run smoke cells."""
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
from cases import fixtures

HERE = Path(__file__).resolve().parent
ROOT = HERE / "root.pruv"
HAND = HERE / "hand/mdlinks.rs"
MUTANTS = (
    ("omit-keep-c", "&& !keep_b && !keep_c", "&& !keep_b && true"),
    ("no-escape", "while posix == 1 && i + 1 < hi", "while false && i + 1 < hi"),
    ("no-at-prefix", "byte(s, open - 1) == 64 ||", "false ||"),
)


def run(command):
    result = subprocess.run(list(map(str, command)), capture_output=True, text=True, timeout=600)
    if result.returncode:
        raise RuntimeError(f"{command[0]}: exit {result.returncode}\n{result.stdout}{result.stderr}")
    return result.stdout


def prepare(work, args):
    copy = args.lair_copy
    if copy is None:
        copy = work / "lair"
        path = copy / "src/renderer/markdown.ts"
        path.parent.mkdir(parents=True)
        path.write_text(run(["git", "-C", os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")), "show",
                             "08544590:src/renderer/markdown.ts"]), encoding="utf8")
    cases, wire, answers = (work / name for name in ("cases.json", "wire.txt", "answers.json"))
    cases.write_text(json.dumps(list(fixtures(args.seed, args.random))))
    print(run([os.getenv("NODE", "node"), HERE / "judge.mjs", copy, cases, wire, answers]), end="", flush=True)
    return wire, json.loads(answers.read_text())


def compare(exe, label, lane, fixture):
    wire, expected = fixture
    actual = run([exe, lane, wire]).splitlines()
    if len(actual) != len(expected):
        raise RuntimeError(f"{label}/{lane}: {len(actual)} answers for {len(expected)} cases")
    failed = 0
    for i, (want, got) in enumerate(zip(expected, actual), 1):
        if want != got:
            failed += 1
            if failed <= 3:
                print(f"  case #{i}: expected {want[:100]!r}, got {got[:100]!r}")
    print(f"{label}/{lane}: {len(expected)} cases, {failed} mismatches", flush=True)
    return failed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--random", type=int, default=500)
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--perf", action="store_true")
    parser.add_argument("--rounds", type=int, default=3)
    parser.add_argument("--hand-only", action="store_true")
    args = parser.parse_args()
    if args.rounds <= 0 or args.random < 0 or (args.hand_only and args.perf):
        parser.error("use positive rounds, nonnegative random count, and both lanes for perf")
    functions = lambda path: re.findall(r"^(?:pub )?fn (\w+)", path.read_text(), re.M)
    if functions(HAND) != functions(ROOT):
        raise RuntimeError("Function layout differs between hand Rust and Pruv")

    harness = (HERE / "harness.rs").read_text().replace("@HAND@", str(HAND))
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as directory:
        work = Path(directory)
        os.environ["TMPDIR"] = str(work)
        fixture = prepare(work, args)
        if args.hand_only:
            source = work / "main.rs"
            source.write_text(harness.replace("@OUTIMPL@", ""))
            exe = work / "runner"
            rustc = shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
            run([rustc, "--edition", "2021", "-O", "--cfg", "hand_only", source, "-o", exe])
            return int(bool(compare(exe, "hand-only", "hand", fixture)))

        spec = importlib.util.spec_from_file_location("common", HERE.parent / "supervisor/common.py")
        common = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(common)
        local = HERE / ".build/target/release/pruvc"
        if local.is_file():
            os.environ.setdefault("PRUVC_RS", str(local))
        g2, command = common.configure(work)

        def build(backend, source, output):
            glue = ("impl Text for pruv::pruv_owned::PruvText { "
                    "fn bytes(&self) -> &[u8] { self.as_slice() } }") if backend == "llvm" else ""
            return common.build(g2, command, "rs", backend, source, output,
                                harness.replace("@OUTIMPL@", glue), "mdlinks",
                                ["--manifest", str(source.with_name("pruv.json")),
                                 "--proof-cache", str(work / "proof-cache")])

        failures = 0
        rust_clean = False
        for backend in ("rust", "llvm"):
            label = f"rs/{backend}"
            try:
                exe = build(backend, ROOT, work / backend)
                bad = sum(compare(exe, label, lane, fixture) for lane in ("hand", "pruv"))
                failures += bad
                if backend == "rust":
                    rust_clean = bad == 0
                if args.perf and not bad:
                    print(run([exe, "perf", args.rounds]), end="", flush=True)
            except RuntimeError as error:
                print(f"{label}: {error}", file=sys.stderr, flush=True)
                failures += 1

        killed = 0
        if rust_clean:
            original = ROOT.read_text()
            for name, before, after in MUTANTS:
                if original.count(before) != 1:
                    raise RuntimeError(f"mutation anchor must be unique: {name}")
                directory = work / name
                directory.mkdir()
                source = directory / "root.pruv"
                source.write_text(original.replace(before, after))
                shutil.copyfile(HERE / "pruv.json", directory / "pruv.json")
                try:
                    exe = build("rust", source, directory)
                except RuntimeError as error:
                    if "'stage': 'verify'" not in str(error) or "timeout" in str(error).lower():
                        raise
                    print(f"{name}: rejected by verifier", flush=True)
                    killed += 1
                else:
                    killed += compare(exe, name, "pruv", fixture) > 0
        print(f"Mutants: {killed}/{len(MUTANTS)} killed" if rust_clean else
              "Mutants: skipped because rs/rust has no clean baseline", flush=True)
        return int(bool(failures or killed != len(MUTANTS)))


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
