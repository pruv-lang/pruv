"""LMAP-HY / LMAP-YB correctness gate and opt-in performance smoke."""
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
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
COMPILER = Path("/Users/spica4345/Projects/pruv/pruvc-rs/target/release/pruvc")
PIN = "dc75b4738"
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
    ("themes-free", 'Kind::Themes => { return has_feature(features, "transfer-themes"); }',
     "Kind::Themes => { return true; }"),
    ("denied-first", """    if !has_feature(features, "transfer") { return Peer::Outdated; }
""", """    if !permission_full || participant { return Peer::Denied; }
    if !has_feature(features, "transfer") { return Peer::Outdated; }
"""),
    ("queue-for-send", "if wait <= 0 && !has_timer { return Progress::SendNow; }",
     "if wait <= 0 && !has_timer { return Progress::QueueOnly; }"),
    ("null-boundary", "if start < size && start == end { return Paged::Null; }",
     "if start <= size && start == end { return Paged::Null; }"),
)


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
        sys.path.insert(0, str(HERE.parents[2] / "tests"))
        import llvm_lto

        def build(backend, source, dest):
            dest.mkdir(parents=True, exist_ok=True)
            flags = ["--manifest", str(source.with_name("pruv.json")), "--proof-cache", str(work / "proof-cache")]
            compiled = g2.compile_pruv("rs", str(source), str(dest), backend, flags)
            if compiled["rc"]:
                raise RuntimeError("compile/verify failed: " + str(compiled["errors"] or compiled["stderr"]))
            link = []
            if compiled["ll"]:
                clang = os.getenv("PRUV_CLANG") or shutil.which("clang") or "clang"
                link = llvm_lto.bench_link_args(clang, compiled["ll"], HERE.parents[2] / "pruvc/runtime.c",
                                                rustc=g2.RUSTC)
            main_rs = dest / "main.rs"
            main_rs.write_text(harness.replace("@SOL@", compiled["rs"]))
            exe = dest / "runner"
            run([g2.RUSTC, "-O", "--edition", "2021", main_rs, "-o", exe, *link])
            return exe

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
                        try:
                            runner = build(backend, mutant, work / backend / name)
                        except RuntimeError as exc:
                            if '"verify"' not in str(exc) and "'verify'" not in str(exc):
                                raise
                            print(f"{label}/{name}: rejected by the verifier", flush=True)
                            killed += 1
                            continue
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
