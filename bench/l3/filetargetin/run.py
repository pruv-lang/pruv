"""LMAP-MP differential gate, mutation checks, and optional timing smoke."""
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
HAND = HERE / "hand/filetargetin.rs"
ROOT = HERE / "root.pruv"
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
COMPILER = Path("/Users/spica4345/Projects/pruv/pruvc-rs/target/release/pruvc")
PIN = "b7af0679"
FILES = ("src/backend/file-targets.ts", "src/backend/requests/common.ts")
GENERATED = """    if has_gen && (!turn_found || !gen_found) { return 15; }
    if has_gen && !root_ok { return 16; }
    if has_gen { return 17; }
"""
IMAGE = """    if has_img && !view_or_copy { return 18; }
    if has_img && !turn_found { return 11; }
    if has_img { return 19; }
"""
MUTANTS = (
    ("hyphen-index", (("if i == 8 || i == 13", "if i == 8 || i == 12"),)),
    ("path-limit", (("return count >= 0 && count <= 32768", "return count >= 0 && count <= 32769"),)),
    ("generated-image-order", ((GENERATED + IMAGE, IMAGE + GENERATED),)),
    ("last-pool-match", (
        ("let mut line: usize = 0;", "let mut line: usize = 0;\n    let mut last: i64 = -1;"),
        ("if equal && i - start == width { return i64(line); }",
         "if equal && i - start == width { last = i64(line); }"),
        ("if equal && size - start == width && start < size { return i64(line); }\n    return -1;",
         "if equal && size - start == width && start < size { return i64(line); }\n    return last;"),
    )),
)


def command(*args, allowed=(0,)):
    result = subprocess.run(list(map(str, args)), capture_output=True, timeout=600)
    if result.returncode not in allowed:
        details = (result.stdout + result.stderr).decode(errors="replace")
        raise RuntimeError(f"{args[0]} exited {result.returncode}\n{details}")
    return result


def lair_copy(work, exported):
    if exported is not None:
        return exported.resolve()
    copy = work / "lair"
    for name in FILES:
        target = copy / name
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(command("git", "-C", LAIR, "show", f"{PIN}:{name}").stdout)
    return copy


def compare(exe, label, lane, wire):
    result = command(exe, lane, wire, allowed=(0, 1))
    output = result.stdout.decode().strip()
    print(f"{label}/{lane}: {output}", flush=True)
    summary = re.fullmatch(r"([1-9][0-9]*) cases, ([0-9]+) mismatches", output)
    if not summary or (int(summary[2]) != 0) != (result.returncode == 1):
        raise RuntimeError(f"{label}/{lane}: invalid harness result\n{result.stderr.decode()}")
    if result.stderr:
        print(result.stderr.decode(), end="", file=sys.stderr, flush=True)
    return result.returncode == 0


def mutate(original, changes):
    for old, new in changes:
        if original.count(old) != 1:
            raise RuntimeError(f"nonunique mutation anchor: {old}")
        original = original.replace(old, new, 1)
    return original


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=2000)
    parser.add_argument("--perf", action="store_true")
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("rounds must be positive and random must be nonnegative")

    def function_names(path):
        return re.findall(r"^(pub )?fn (\w+)", path.read_text(), re.M)

    if function_names(HAND) != function_names(ROOT):
        raise RuntimeError("Hand and Pruv function order or visibility differs")

    if COMPILER.is_file():
        os.environ.setdefault("PRUVC_RS", str(COMPILER))
    explicit_compiler = os.getenv("PRUVC_RS")
    if explicit_compiler and not Path(explicit_compiler).is_file():
        raise RuntimeError(f"PRUVC_RS does not name a compiler: {explicit_compiler}")
    spec = importlib.util.spec_from_file_location("common", HERE.parent / "supervisor/common.py")
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)

    session_dir = HERE / ".build"
    session_dir.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="gate-", dir=session_dir) as tmp:
        work = Path(tmp)
        g2, run = common.configure(work)
        wire = work / "cases.txt"
        source_copy = lair_copy(work, args.lair_copy)
        oracle = command(os.getenv("NODE", "node"), HERE / "judge.mjs", source_copy,
                         wire, args.seed, args.random)
        print(oracle.stdout.decode().strip(), flush=True)
        harness = (HERE / "harness.rs").read_text().replace("@HAND@", str(HAND))

        def build(backend, source, dest, extra=()):
            return common.build(g2, run, "rs", backend, source, dest, harness, "filetargetin",
                                ["--manifest", str(source.with_name("pruv.json")),
                                 "--proof-cache", str(work / "proof-cache"), *extra])

        clean = {}
        for backend in ("rust", "llvm"):
            label = f"rs/{backend}"
            try:
                exe = build(backend, ROOT, work / backend)
                hand = compare(exe, label, "hand", wire)
                pruv = compare(exe, label, "pruv", wire)
                clean[backend] = hand and pruv
                if args.perf and clean[backend]:
                    print(label + "\n" + command(exe, "perf", args.rounds).stdout.decode(),
                          end="", flush=True)
            except (RuntimeError, OSError, subprocess.SubprocessError) as error:
                print(f"{label}: {error}", file=sys.stderr, flush=True)
                clean[backend] = False

        killed = 0
        if clean["rust"]:
            original = ROOT.read_text()
            for name, changes in MUTANTS:
                directory = work / name
                directory.mkdir()
                mutant = directory / "root.pruv"
                mutant.write_text(mutate(original, changes))
                shutil.copyfile(HERE / "pruv.json", directory / "pruv.json")
                # The differential cases must kill the mutant at runtime, even
                # when the original contracts already reject the changed body.
                exe = build("rust", mutant, directory, ("--no-verify",))
                killed += not compare(exe, name, "pruv", wire)
        print(f"Mutants: {killed}/{len(MUTANTS)} killed", flush=True)
        return int(not all(clean.values()) or killed != len(MUTANTS))


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
