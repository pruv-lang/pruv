"""LMAP-NK differential gate and runtime mutation checks."""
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
HAND = HERE / "hand/phonelayer.rs"
ROOT = HERE / "root.pruv"
COMPILER = Path("/Users/spica4345/Projects/pruv/pruvc-rs/target/release/pruvc")
MUTANTS = (
    ("invalid-mismatch", "if state == 3 { return 2; }", "if state == 3 { return 3; }"),
    ("state-after-policy", "if state != 0 { return 3; }\n    if !has_policy { return 0; }", "if !has_policy { return 0; }\n    if state != 0 { return 3; }"),
    ("skip-last-layer", "while k < usize(len(ok_flags))\n        invariant k <= usize(len(ok_flags))\n        decreases usize(len(ok_flags)) - k\n    {\n        if ok_flags[k] == 0 { return 1; }", "while k + 1 < usize(len(ok_flags))\n        invariant k <= usize(len(ok_flags))\n        decreases usize(len(ok_flags)) - k\n    {\n        if ok_flags[k] == 0 { return 1; }"),
    ("session-parents", "if scope == 1 { return 11; }", "if scope == 1 { return 13; }"),
    ("global-scope-revision", "if scope == 1 { if project { return 2; } return 0; }", "if scope == 1 { if global { return 2; } return 0; }"),
    ("editable-ignores-can", "if revision_code != 0 && !literal_unavailable && can_change { return 1; }\n    return 0;\n}\n\n// The wire", "if revision_code != 0 && !literal_unavailable { return 1; }\n    return 0;\n}\n\n// The wire"),
    ("accounts-kept", "return index >= 0 && index < 6;\n}", "return index >= 0 && index < 7;\n}"),
)


def command(*args, allowed=(0,)):
    result = subprocess.run(list(map(str, args)), capture_output=True, text=True, timeout=120)
    if result.returncode not in allowed:
        raise RuntimeError(f"{args[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def compare(exe, label, lane, wire):
    result = command(exe, lane, wire, allowed=(0, 1))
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
    parser.add_argument("--perf", action="store_true", help="print smoke ratios (Pruv/hand) for clean backends")
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.random < 0:
        parser.error("--random must be nonnegative")

    original = ROOT.read_text()
    pattern = r"^(pub )?fn (\w+)"
    if re.findall(pattern, HAND.read_text(), re.M) != re.findall(pattern, original, re.M):
        raise RuntimeError("Hand and Pruv function order or visibility differs")
    for name, old, _new in MUTANTS:
        if original.count(old) != 1:
            raise RuntimeError(f"{name}: nonunique mutation anchor")

    if COMPILER.is_file():
        os.environ.setdefault("PRUVC_RS", str(COMPILER))
    spec = importlib.util.spec_from_file_location("common", HERE.parent / "supervisor/common.py")
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)

    with tempfile.TemporaryDirectory(prefix=".gate-", dir=HERE) as tmp:
        work = Path(tmp)
        os.environ["TMPDIR"] = tmp
        wire = work / "cases.txt"
        oracle = command(os.getenv("NODE", "node"), HERE / "judge.mjs", args.lair_copy.resolve(),
                         wire, args.seed, args.random)
        print(oracle.stdout.strip(), flush=True)
        g2, run = common.configure(work)
        harness = (HERE / "harness.rs").read_text().replace("@HAND@", HAND.as_posix())

        def build(backend, source, dest, extra=()):
            lane_harness = harness
            return common.build(g2, run, "rs", backend, source, dest, lane_harness, "phonelayer",
                                ["--manifest", str(source.with_name("pruv.json")),
                                 "--proof-cache", str(work / "proof-cache"),
                                 "--module-cache", str(work / "module-cache"), *extra])

        clean = {}
        for backend in ("rust", "llvm"):
            label = f"rs/{backend}"
            try:
                exe = build(backend, ROOT, work / backend)
                hand = compare(exe, label, "hand", wire)
                pruv = compare(exe, label, "pruv", wire)
                clean[backend] = hand and pruv
                if args.perf and clean[backend]:
                    print(label + "\n" + command(exe, "perf", args.rounds).stdout, end="", flush=True)
            except (RuntimeError, OSError, subprocess.SubprocessError) as error:
                print(f"{label}: {error}", file=sys.stderr, flush=True)
                clean[backend] = False

        killed = 0
        if clean["rust"]:
            for name, old, new in MUTANTS:
                directory = work / name
                directory.mkdir()
                mutant = directory / "root.pruv"
                mutant.write_text(original.replace(old, new, 1))
                shutil.copyfile(HERE / "pruv.json", directory / "pruv.json")
                # A mismatch must kill each mutant even when verification would reject it.
                exe = build("rust", mutant, directory, ("--no-verify",))
                killed += not compare(exe, name, "pruv", wire)
        print(f"Mutants: {killed}/{len(MUTANTS)} killed", flush=True)
        return int(not all(clean.values()) or killed != len(MUTANTS))


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
