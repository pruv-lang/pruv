"""Webheaders differential gate, mutation checks, and optional timing smoke."""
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
HAND = HERE / "hand/webheaders.rs"
ROOT = HERE / "root.pruv"
LOCAL_COMPILER = HERE.parents[2] / "pruvc-rs/target/release/pruvc"
COMPILER = Path("/Users/spica4345/Projects/pruv/pruvc-rs/target/release/pruvc")
MUTANTS = (
    ("duplicate-on-first", (("if vec_get::<bool>(seen, index) &&", "if true &&"),)),
    ("header-trim-removed", (("let (lo, hi): (usize, usize) = trim(raw, start, end);",
                             "let lo: usize = start; let hi: usize = end;"),)),
    ("ssh-priority-swapped", (("    if ssh { return 2; }\n    if !packaged && development { return 1; }",
                              "    if !packaged && development { return 1; }\n    if ssh { return 2; }"),)),
    ("duplicate-cookie-accepted", (("if 0 <= pos && pos <= len(cookie)", "if false && 0 <= pos && pos <= len(cookie)"),)),
    ("negative-age-unclamped", (("        if age < 0 { age = 0; }\n", ""),)),
    ("malformed-percent-accepted", (("if escape(text, i, end) < 0 { return false; }",
                                    "if end - i < 3 { return true; }"),)),
    ("expiry-equality-ignored", (("return !has_credential || expires_ms <= now_ms;",
                                  "return !has_credential || expires_ms < now_ms;"),)),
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

    for compiler in (LOCAL_COMPILER, COMPILER):
        if compiler.is_file():
            os.environ.setdefault("PRUVC_RS", str(compiler))
            break
    explicit_compiler = os.getenv("PRUVC_RS")
    if explicit_compiler and not Path(explicit_compiler).is_file():
        raise RuntimeError(f"PRUVC_RS does not name a compiler: {explicit_compiler}")
    spec = importlib.util.spec_from_file_location("common", HERE.parent / "supervisor/common.py")
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)

    with tempfile.TemporaryDirectory(prefix=".gate-", dir=HERE) as tmp:
        work = Path(tmp)
        g2, run = common.configure(work)
        wire = work / "cases.txt"
        source_copy = args.lair_copy.resolve()
        oracle = command(os.getenv("NODE", "node"), HERE / "judge.mjs", source_copy,
                         wire, args.seed, args.random)
        print(oracle.stdout.decode().strip(), flush=True)
        harness = (HERE / "harness.rs").read_text().replace("@HAND@", str(HAND))

        def build(backend, source, dest, extra=()):
            text_impl = (
                "impl CookieText for sol::pruv_owned::PruvOwned<u8> { "
                "fn text_bytes(&self) -> &[u8] { self.as_slice() } }"
                if backend == "llvm" else ""
            )
            return common.build(g2, run, "rs", backend, source, dest,
                                harness.replace("@LLVM_TEXT@", text_impl), "webheaders",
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
