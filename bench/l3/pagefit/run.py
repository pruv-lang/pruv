"""LMAP-HY correctness gate and opt-in performance smoke."""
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
HAND = HERE / "hand/pagefit.rs"
ROOT = HERE / "root.pruv"
LAIR = Path("/Users/spica4345/Projects/lair")
COMPILER = Path("/Users/spica4345/Projects/pruv/pruvc-rs/target/release/pruvc")
PIN = "8bd72631"
FILES = (
    "src/renderer/screen-ai-result.ts",
    "src/desktop/transfer/coordinator.ts",
    "src/backend/requests/ai-result.ts",
    "src/shared/app-action-wire.ts",
)
MUTANTS = (
    ("page-stop", "if item >= budget { break; }", "if item >= budget || end > start { break; }"),
    ("fill-stop", "if item >= room { break; }", "if item >= room || kept > 0 { break; }"),
    ("inline-stop", "if item >= room { return false; }", "if i > 0 || item >= room { return false; }"),
)
ABI = {
    "rust": """
fn sol_sizes(values: &[i64]) -> Vec<i64> { values.to_vec() }
fn result_bytes(value: &String) -> &[u8] { value.as_bytes() }
""",
    "llvm": """
use sol::pruv_owned::{PruvOwned, PruvText};
fn sol_sizes(values: &[i64]) -> PruvOwned<i64> { PruvOwned::from_slice(values) }
fn result_bytes(value: &PruvText) -> &[u8] { value.as_slice() }
""",
}


def command(*args, allowed=(0,), **kwargs):
    result = subprocess.run(list(map(str, args)), capture_output=True, timeout=600, **kwargs)
    if result.returncode not in allowed:
        raise RuntimeError(f"{args[0]} exited {result.returncode}\n"
                           + (result.stdout + result.stderr).decode(errors="replace"))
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

    def function_order(path):
        return re.findall(r"^((?:pub )?)fn (\w+)", path.read_text(), re.M)

    if function_order(HAND) != function_order(ROOT):
        raise RuntimeError("Hand and Pruv function order or visibility differs")
    explicit = os.getenv("PRUVC_RS")
    if explicit and not Path(explicit).is_file():
        raise RuntimeError(f"PRUVC_RS does not name a compiler: {explicit}")
    if COMPILER.is_file():
        os.environ.setdefault("PRUVC_RS", str(COMPILER))

    spec = importlib.util.spec_from_file_location("common", HERE.parent / "supervisor/common.py")
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    session_dir = HERE / ".build"
    session_dir.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="gate-", dir=session_dir) as tmp:
        work = Path(tmp)
        os.environ["TMPDIR"] = str(work)
        wire = work / "cases.txt"
        source_copy = lair_copy(work, args.lair_copy)
        oracle = command(os.getenv("NODE", "node"), HERE / "judge.mjs", source_copy,
                         wire, args.seed, args.random)
        print(oracle.stdout.decode().strip(), flush=True)
        g2, run = common.configure(work)
        harness = (HERE / "harness.rs").read_text().replace("@HAND@", str(HAND))

        def build(backend, source, dest):
            return common.build(g2, run, "rs", backend, source, dest,
                                harness.replace("@ABI@", ABI[backend]), "pagefit",
                                ["--manifest", str(source.with_name("pruv.json")),
                                 "--proof-cache", str(work / "proof-cache")])

        original = ROOT.read_text()
        for name, old, new in MUTANTS:
            if original.count(old) != 1:
                raise RuntimeError(f"nonunique mutation anchor: {name}")
            directory = work / name
            directory.mkdir()
            (directory / "root.pruv").write_text(original.replace(old, new))
            shutil.copyfile(HERE / "pruv.json", directory / "pruv.json")

        failed = False
        for backend in ("rust", "llvm"):
            label = f"rs/{backend}"
            killed = 0
            try:
                exe = build(backend, ROOT, work / backend)
                hand_ok = compare(exe, label, "hand", wire)
                pruv_ok = compare(exe, label, "pruv", wire)
                failed |= not (hand_ok and pruv_ok)
                if args.perf and hand_ok and pruv_ok:
                    print(label + "\n" + command(exe, "perf", args.rounds).stdout.decode(), end="", flush=True)
                if pruv_ok:
                    for name, _, _ in MUTANTS:
                        mutant = work / name / "root.pruv"
                        runner = build(backend, mutant, work / backend / name)
                        killed += not compare(runner, f"{label}/{name}", "pruv", wire)
            except (RuntimeError, OSError, subprocess.SubprocessError) as exc:
                print(f"{label}: {exc}", file=sys.stderr, flush=True)
                failed = True
            print(f"{label}: {killed}/{len(MUTANTS)} mutants killed", flush=True)
            failed |= killed != len(MUTANTS)
        return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.SubprocessError) as exc:
        sys.exit(str(exc))
