"""LMAP-IA correctness gate and opt-in performance smoke."""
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
ROOT = HERE / "root.pruv"
HAND = HERE / "hand/zipentries.rs"
LAIR = Path("/Users/spica4345/Projects/lair")
COMPILER = Path("/Users/spica4345/Projects/pruv/pruvc-rs/target/release/pruvc")
SOURCE = "src/desktop/update/zip-entries.ts"
MUTANTS = (
    ("allow-unknown-extra", "return 3; }", "return 0; }"),
    ("reject-final-scalar-byte", "fourth > 191", "fourth > 190"),
    ("ignore-descriptor-crc", "return u32_at(data, base) == crc && u32_at(data, base + 4) == compressed",
     "return u32_at(data, base + 4) == compressed"),
)
ABI = {
    "rust": "fn result_slice(value: &Vec<i64>) -> &[i64] { value.as_slice() }",
    "llvm": "fn result_slice(value: &sol::pruv_owned::PruvOwned<i64>) -> &[i64] { value.as_slice() }",
}


def command(*args, allowed=(0,), **kwargs):
    result = subprocess.run(list(map(str, args)), capture_output=True, timeout=600, **kwargs)
    if result.returncode not in allowed:
        raise RuntimeError(f"{args[0]} exited {result.returncode}\n"
                           + (result.stdout + result.stderr).decode(errors="replace"))
    return result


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
    if COMPILER.is_file():
        os.environ.setdefault("PRUVC_RS", str(COMPILER))
    explicit = os.getenv("PRUVC_RS")
    if explicit and not Path(explicit).is_file():
        raise RuntimeError(f"PRUVC_RS does not name a compiler: {explicit}")

    spec = importlib.util.spec_from_file_location("common", HERE.parent / "supervisor/common.py")
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    session = HERE / ".build"
    session.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="gate-", dir=session) as tmp:
        work = Path(tmp)
        os.environ["TMPDIR"] = str(work)
        lair = args.lair_copy.resolve() if args.lair_copy else work / "lair"
        if not args.lair_copy:
            source = lair / SOURCE
            source.parent.mkdir(parents=True)
            source.write_bytes(command("git", "-C", LAIR, "show", f"8bd72631:{SOURCE}").stdout)
        wire = work / "perf.txt"
        judge = (os.getenv("NODE", "node"), HERE / "judge.mjs", lair, wire, args.seed, args.random)
        print(command(*judge).stdout.decode().strip(), flush=True)
        g2, run = common.configure(work)
        g2.RUSTC = os.getenv("RUSTC", g2.RUSTC)
        harness = (HERE / "harness.rs").read_text().replace("@HAND@", str(HAND))

        def build(backend, source, dest):
            return common.build(g2, run, "rs", backend, source, dest,
                                harness.replace("@ABI@", ABI[backend]), "zipentries",
                                ["--manifest", str(source.with_name("pruv.json")),
                                 "--proof-cache", str(session / "proofs")])

        def compare(exe, lane):
            result = command(*judge, exe, lane, allowed=(0, 1))
            output = result.stdout.decode()
            print(output.strip(), flush=True)
            if result.returncode and not re.search(r"[1-9][0-9]* mismatches\n$", output):
                raise RuntimeError(result.stderr.decode())
            return result.returncode == 0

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
            killed = 0
            try:
                exe = build(backend, ROOT, work / backend)
                print(f"rs/{backend} hand", flush=True)
                hand_ok = compare(exe, "hand")
                print(f"rs/{backend} Pruv", flush=True)
                pruv_ok = compare(exe, "pruv")
                failed |= not (hand_ok and pruv_ok)
                if args.perf and hand_ok and pruv_ok:
                    print(command(exe, "perf", args.rounds, input=wire.read_bytes()).stdout.decode(), end="", flush=True)
                if pruv_ok:
                    for name, _, _ in MUTANTS:
                        print(f"rs/{backend}/{name}", flush=True)
                        mutant = build(backend, work / name / "root.pruv", work / backend / name)
                        killed += not compare(mutant, "pruv")
            except (RuntimeError, OSError, subprocess.SubprocessError) as exc:
                print(f"rs/{backend}: {exc}", file=sys.stderr, flush=True)
                failed = True
            print(f"rs/{backend}: {killed}/{len(MUTANTS)} mutants killed", flush=True)
            failed |= killed != len(MUTANTS)
        return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.SubprocessError) as exc:
        sys.exit(str(exc))
