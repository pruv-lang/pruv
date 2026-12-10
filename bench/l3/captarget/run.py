"""LMAP-HV correctness gate and opt-in performance smoke."""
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
HAND = HERE / "hand/captarget.rs"
ROOT = HERE / "root.pruv"
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
COMPILER = Path("/Users/spica4345/Projects/pruv/pruvc-rs/target/release/pruvc")
PIN = "08544590"
FILES = ("src/desktop/capture-target.ts", "src/documents/clip-sheet.ts", "src/shared/board-video.ts")
MUTANTS = (
    ("strip-validation", "edge_code(strip) < 0", "edge_code(strip) < -1"),
    ("glyph-advance", "left = left + 12", "left = left + 11"),
    ("number-padding", "decimal_len(numbers[i]) * 12 + 6", "decimal_len(numbers[i]) * 12 + 5"),
)


def command(*args, allowed=(0,)):
    result = subprocess.run(list(map(str, args)), capture_output=True, timeout=600)
    if result.returncode not in allowed:
        raise RuntimeError(f"{args[0]} exited {result.returncode}\n"
                           + (result.stdout + result.stderr).decode(errors="replace"))
    return result


def lair_copy(work, exported):
    if exported is not None:
        return exported
    copy = work / "lair"
    for name in FILES:
        target = copy / name
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(command("git", "-C", LAIR, "show", f"{PIN}:{name}").stdout)
    return copy


def compare(exe, label, lane, wire, pixels):
    result = command(exe, lane, wire, pixels, allowed=(0, 1))
    print(f"{label}/{lane}: {result.stdout.decode().strip()}", flush=True)
    if result.returncode == 1 and not re.search(rb"[1-9][0-9]* mismatches\n$", result.stdout):
        raise RuntimeError(f"{label}/{lane} exited without a mismatch report")
    return result.returncode == 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=200)
    parser.add_argument("--perf", action="store_true")
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("rounds must be positive and random must be nonnegative")

    function_names = lambda path: re.findall(r"^(?:pub )?fn (\w+)", path.read_text(), re.M)
    if function_names(HAND) != function_names(ROOT):
        raise RuntimeError("Hand and Pruv function order differs")

    session_dir = HERE / ".build"
    session_dir.mkdir(exist_ok=True)
    explicit_compiler = os.getenv("PRUVC_RS")
    if explicit_compiler and not Path(explicit_compiler).is_file():
        raise RuntimeError(f"PRUVC_RS does not name a compiler: {explicit_compiler}")
    if COMPILER.is_file():
        os.environ.setdefault("PRUVC_RS", str(COMPILER))
    spec = importlib.util.spec_from_file_location("common", HERE.parent / "supervisor/common.py")
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)

    with tempfile.TemporaryDirectory(prefix="gate-", dir=session_dir) as tmp:
        work = Path(tmp)
        g2, run = common.configure(work)
        wire, pixels = work / "cases.txt", work / "pixels.bin"
        source_copy = lair_copy(work, args.lair_copy)
        oracle = command(os.getenv("NODE", "node"), HERE / "judge.mjs", source_copy,
                         wire, pixels, args.seed, args.random)
        print(oracle.stdout.decode().strip(), flush=True)
        harness = (HERE / "harness.rs").read_text().replace("@HAND@", str(HAND))

        def build(backend, source, dest):
            return common.build(g2, run, "rs", backend, source, dest, harness, "captarget",
                                ["--manifest", str(source.with_name("pruv.json")),
                                 "--proof-cache", str(work / "proof-cache")])

        clean = {}
        for backend in ("rust", "llvm"):
            label = f"rs/{backend}"
            try:
                exe = build(backend, ROOT, work / backend)
                hand = compare(exe, label, "hand", wire, pixels)
                pruv = compare(exe, label, "pruv", wire, pixels)
                clean[backend] = hand and pruv
                if args.perf and clean[backend]:
                    print(label + "\n" + command(exe, "perf", args.rounds).stdout.decode(), end="", flush=True)
            except (RuntimeError, OSError, subprocess.SubprocessError) as e:
                print(f"{label}: {e}", file=sys.stderr, flush=True)
                clean[backend] = False

        killed = 0
        if clean["rust"]:
            original = ROOT.read_text()
            for name, old, new in MUTANTS:
                directory = work / name
                directory.mkdir()
                if original.count(old) != 1:
                    raise RuntimeError(f"nonunique mutation anchor: {name}")
                mutant = directory / "root.pruv"
                mutant.write_text(original.replace(old, new))
                shutil.copyfile(HERE / "pruv.json", directory / "pruv.json")
                exe = build("rust", mutant, directory)
                killed += not compare(exe, name, "pruv", wire, pixels)
        print(f"Mutants: {killed}/{len(MUTANTS)} killed", flush=True)
        return int(not all(clean.values()) or killed != len(MUTANTS))


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.SubprocessError) as e:
        sys.exit(str(e))
