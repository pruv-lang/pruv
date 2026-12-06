"""LMAP-NE differential judge, mutation gate, and optional timing smoke."""
import argparse
import importlib.util
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
HAND = HERE / "hand/codexlogin.rs"
ROOT = HERE / "root.pruv"
LOCAL_COMPILER = Path("/Users/spica4345/Projects/pruv/pruvc-rs/target/release/pruvc")
LLVM_TEXT = """impl sol::pruv_owned::PruvOwned<u8> {
    fn as_bytes(&self) -> &[u8] { self.as_slice() }
}"""
MUTANTS = (
    ("scrub-first-only", "                i = end;\n                continue;",
     "                i = end;\n                if mode == 0 { break; }\n                continue;"),
    ("case-sensitive-prefix", "match_at(text, i, pattern, mode != 0)",
     "match_at(text, i, pattern, false)"),
    ("ascii-url-space-only", "if len(text) - i < 2 { return false; }",
     "if len(text) - i < 2 || a >= 128 { return false; }"),
    ("cap-off-by-one", "if units + width > 300", "if units + width > 299"),
    ("ignore-managed-store", "if managed { return 1; }", "if managed && allowed != 1 { return 1; }"),
    ("ignore-stale-attempt", "return aborted || !current;", "return aborted;"),
)


def command(*args, allowed=(0,)):
    result = subprocess.run(list(map(str, args)), capture_output=True, text=True, timeout=120)
    if result.returncode not in allowed:
        raise RuntimeError(f"{args[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def compare(exe, label, lane, cases):
    result = command(exe, lane, cases, allowed=(0, 1))
    output = result.stdout.strip()
    print(f"{label}/{lane}: {output}", flush=True)
    summary = re.fullmatch(r"([1-9][0-9]*) cases, ([0-9]+) mismatches", output)
    if not summary or (int(summary[2]) != 0) != (result.returncode == 1):
        raise RuntimeError(f"{label}/{lane}: invalid harness result\n{result.stderr}")
    if result.stderr:
        print(result.stderr, end="", file=sys.stderr, flush=True)
    return result.returncode == 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, required=True)
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=2000)
    parser.add_argument("--perf", action="store_true")
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1:
        parser.error("random must be nonnegative and rounds must be positive")

    functions = r"^(?:pub )?fn (\w+)"
    if re.findall(functions, HAND.read_text(), re.M) != re.findall(functions, ROOT.read_text(), re.M):
        raise RuntimeError("Hand and Pruv function order differs")

    if LOCAL_COMPILER.is_file():
        os.environ.setdefault("PRUVC_RS", str(LOCAL_COMPILER))
    if os.getenv("PRUVC_RS") and not Path(os.environ["PRUVC_RS"]).is_file():
        raise RuntimeError("PRUVC_RS does not name an existing compiler")

    spec = importlib.util.spec_from_file_location("common", HERE.parent / "supervisor/common.py")
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)

    with tempfile.TemporaryDirectory(prefix=".gate-", dir=HERE) as directory:
        work = Path(directory)
        cases = work / "cases.txt"
        oracle = command(os.getenv("NODE", "node"), HERE / "judge.mjs",
                         args.lair_copy.resolve(), cases, args.seed, args.random)
        print(oracle.stdout.strip(), flush=True)
        g2, run = common.configure(work)
        harness = (HERE / "harness.rs").read_text().replace("@HAND@", str(HAND))

        def build(backend, source, dest, extra=()):
            glue = LLVM_TEXT if backend == "llvm" else ""
            return common.build(g2, run, "rs", backend, source, dest,
                                harness.replace("@LLVM_TEXT@", glue), "codexlogin",
                                ["--manifest", str(source.with_name("pruv.json")),
                                 "--proof-cache", str(work / "proof-cache"), *extra])

        clean = {}
        for backend in ("rust", "llvm"):
            label = f"rs/{backend}"
            try:
                exe = build(backend, ROOT, work / backend)
                hand_ok = compare(exe, label, "hand", cases)
                pruv_ok = compare(exe, label, "pruv", cases)
                clean[backend] = hand_ok and pruv_ok
                if args.perf and clean[backend]:
                    print(label + "\n" + command(exe, "perf", args.rounds).stdout, end="", flush=True)
            except (RuntimeError, OSError, subprocess.SubprocessError) as error:
                print(f"{label}: {error}", file=sys.stderr, flush=True)
                clean[backend] = False

        killed = 0
        if clean["rust"]:
            original = ROOT.read_text()
            for name, old, new in MUTANTS:
                if original.count(old) != 1:
                    raise RuntimeError(f"nonunique mutation anchor: {name}")
                dest = work / name
                dest.mkdir()
                mutant = dest / "root.pruv"
                mutant.write_text(original.replace(old, new, 1))
                shutil.copyfile(HERE / "pruv.json", dest / "pruv.json")
                # Runtime cases must detect each change independently of the proof.
                exe = build("rust", mutant, dest, ("--no-verify",))
                killed += not compare(exe, name, "pruv", cases)
        print(f"Mutants: {killed}/{len(MUTANTS)} killed", flush=True)
        return int(not all(clean.values()) or killed != len(MUTANTS))


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
