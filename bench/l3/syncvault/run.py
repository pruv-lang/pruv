"""LMAP-NG differential gate and runtime mutation checks."""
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
HAND = HERE / "hand/syncvault.rs"
ROOT = HERE / "root.pruv"
COMPILER = Path("/Users/spica4345/Projects/pruv/pruvc-rs/target/release/pruvc")
LLVM_OWNED_TEXT = """impl OwnedText for sol::pruv_owned::PruvOwned<u8> {
    fn into_text(self) -> String {
        String::from_utf8(self.as_slice().to_vec()).unwrap()
    }
    fn byte_len(&self) -> usize {
        self.as_slice().len()
    }
}"""
MUTANTS = (
    ("salt-upper-limit", "salt_units > 256 {", "salt_units > 257 {"),
    ("accept-non-power", "if (n & (n - 1)) != 0 || r != 8", "if r != 8"),
    ("memory-cap", "if needed > cap { return cap; }", "if needed > cap { return needed; }"),
    ("empty-body-format", "if bytes < 28 || event == 1 {", "if bytes <= 28 || event == 1 {"),
    ("gunzip-format", "if event == 2 { return -4; }", "if event == 2 { return -2; }"),
    ("file-field-order",
     'out = string_push_str(move out, kind);\n    out = string_push_str(move out, "|");\n    return string_push_str(move out, file);',
     'out = string_push_str(move out, file);\n    out = string_push_str(move out, "|");\n    return string_push_str(move out, kind);'),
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
            lane_harness = harness.replace("@LLVM_OWNED_TEXT@", LLVM_OWNED_TEXT if backend == "llvm" else "")
            return common.build(g2, run, "rs", backend, source, dest, lane_harness, "syncvault",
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
