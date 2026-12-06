"""LMAP-NH differential gate, mutation checks, and optional timing smoke."""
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
HAND = HERE / "hand/grokjudge.rs"
ROOT = HERE / "root.pruv"
COMPILER = Path("/Users/spica4345/Projects/pruv/pruvc-rs/target/release/pruvc")
GENERATE = "    if mode_code == 1 { return 1; }\n"
WRITE = """    if mode_code == 2 && (tool_code == 6 || tool_code == 7) {
        if truncated { return 3; }
        if field_kind == 0 { return 4; }
        if field_kind == 1 { return 5; }
        return 7;
    }
"""
WEB = """    if tool_code == 4 || tool_code == 5 {
        if web_on { return 0; }
        return 2;
    }
"""
MUTANTS = (
    ("generate-after-web", ((GENERATE, ""), (WEB, WEB + GENERATE))),
    ("write-after-tool-filter", (
        (WRITE, ""),
        ("    if tool_code < 1 || tool_code > 3 { return 2; }\n",
         "    if tool_code < 1 || tool_code > 3 { return 2; }\n" + WRITE),
    )),
    ("grep-needs-path", (("        if tool_code == 3 { return 0; }\n", ""),)),
    ("approval-shell-allowed", (("if shell_approval && tool_code == 8 { return 2; }",
                                "if shell_approval && tool_code == 8 { return 0; }"),)),
    ("tilde-ignored", ((" && bytes[0] == 126 { leading = 1; }", " && bytes[0] == 127 { leading = 1; }"),)),
    ("percent-ignored", (("if byte == 36 || byte == 37 { special = 2; }",
                         "if byte == 36 { special = 2; }"),)),
    ("cut-501", (("    let limit: i64 = acp_target_max();", "    let limit: i64 = 501;"),)),
    ("check-shell-cell", (("if dim == 1 { return 2; }", "if dim == 1 { return 1; }"),)),
)


def command(*args, allowed=(0,)):
    result = subprocess.run(list(map(str, args)), capture_output=True, timeout=600)
    if result.returncode not in allowed:
        details = (result.stdout + result.stderr).decode(errors="replace")
        raise RuntimeError(f"{args[0]} exited {result.returncode}\n{details}")
    return result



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
    parser.add_argument("--lair-copy", type=Path, required=True)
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

    with tempfile.TemporaryDirectory(prefix=".gate-", dir=HERE) as tmp:
        work = Path(tmp)
        wire = work / "cases.txt"
        source_copy = args.lair_copy.resolve()
        oracle = command(os.getenv("NODE", "node"), HERE / "judge.mjs", "--lair-copy", source_copy,
                         "--seed", args.seed, "--random", args.random, wire)
        print(oracle.stdout.decode().strip(), flush=True)
        g2, run = common.configure(work)
        harness = (HERE / "harness.rs").read_text().replace("@HAND@", str(HAND))

        def build(backend, source, dest, extra=()):
            return common.build(g2, run, "rs", backend, source, dest, harness, "grokjudge",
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
                try:
                    exe = build("rust", mutant, directory, ("--no-verify",))
                    killed += not compare(exe, name, "pruv", wire)
                except (RuntimeError, OSError, subprocess.SubprocessError) as error:
                    print(f"{name}: {error}", file=sys.stderr, flush=True)
        print(f"Mutants: {killed}/{len(MUTANTS)} killed", flush=True)
        return int(not all(clean.values()) or killed != len(MUTANTS))


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
