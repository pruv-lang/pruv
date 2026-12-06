"""ACL report differential gate, mutation checks, and optional timing smoke."""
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
HAND = HERE / "hand/aclreport.rs"
ROOT = HERE / "root.pruv"
MUTANTS = (
    ("ladder-order", ((
        "    if reparse { return 3; }\n    if user_lo == user_hi || !ended || !entries { return 2; }",
        "    if user_lo == user_hi || !ended || !entries { return 2; }\n    if reparse { return 3; }",
    ),)),
    ("parse-int-sign", (("if negative { value = -value; }", ""),)),
    ("int32-wrap", (
        ("return value & 4294967295;", "return value & 9007199254740991;"),
        ("(value & (mask & 4294967295))", "(value & mask)"),
    )),
    ("extra-field", (("find(output, inherit, hi, 32)", "hi"),)),
    ("line-cap", (("units + width_units > 500", "units + width_units >= 500"),)),
    ("socket-limit", (
        ("if inside_len <= limit { return 0; }", "if inside_len < limit { return 0; }"),
        ("if outside_len <= limit { return 1; }", "if outside_len < limit { return 1; }"),
    )),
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

    spec = importlib.util.spec_from_file_location("common", HERE.parent / "supervisor/common.py")
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)

    with tempfile.TemporaryDirectory(prefix=".gate-", dir=HERE) as tmp:
        work = Path(tmp)
        wire = work / "cases.txt"
        oracle = command(os.getenv("NODE", "node"), HERE / "judge.mjs", args.lair_copy.resolve(),
                         wire, args.seed, args.random)
        print(oracle.stdout.decode().strip(), flush=True)
        harness = (HERE / "harness.rs").read_text().replace("@HAND@", str(HAND))

        # Verify the hand oracle comparison even if both compiler builds fail.
        rustc = shutil.which("rustc") or str(Path.home() / ".cargo/bin/rustc")
        os.environ["TMPDIR"] = str(work)
        hand_src = work / "hand.rs"
        hand_src.write_text(harness.replace("@LLVM_TEXT@", ""))
        hand_exe = work / "hand"
        command(rustc, "-O", "--edition", "2021", "--cfg", "acl_hand_only", hand_src, "-o", hand_exe)
        hand_clean = compare(hand_exe, "standalone", "hand", wire)
        g2, run = common.configure(work)

        def build(backend, source, dest, extra=()):
            text_impl = (
                "impl OutputText for sol::pruv_owned::PruvOwned<u8> { "
                "fn bytes(&self) -> &[u8] { self.as_slice() } }"
                if backend == "llvm" else ""
            )
            return common.build(g2, run, "rs", backend, source, dest,
                                harness.replace("@LLVM_TEXT@", text_impl), "aclreport",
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
                    print(label + " smoke only\n" + command(exe, "perf", args.rounds).stdout.decode(),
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
                exe = build("rust", mutant, directory, ("--no-verify",))
                killed += not compare(exe, name, "pruv", wire)
        print(f"Mutants: {killed}/{len(MUTANTS)} killed", flush=True)
        return int(not hand_clean or not all(clean.values()) or killed != len(MUTANTS))


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
