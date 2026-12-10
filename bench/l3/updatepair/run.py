"""Check the update-pair port against pinned Lair behavior and time two smoke cells."""
import argparse
import importlib.util
import os
from pathlib import Path
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
COMMIT = "8bd72631"
SOURCE = "src/renderer/panels/update-pair.ts"
MUTANTS = (
    ("inclusive_timeout", "elapsed_ms > give_up_ms()", "elapsed_ms >= give_up_ms()"),
    ("ignore_waiting", "if (flags & 1) != 0 {", "if false {"),
    ("allow_unconfirmed", "if !same_build && confirmed {", "if !same_build {"),
    ("overwrite_new_flow", "return !ok && !has_pending;", "return !ok;"),
)


def command(args, data=None):
    return subprocess.run(args, input=data, text=True, capture_output=True, check=True, timeout=120).stdout


def load_driver(work):
    spec = importlib.util.spec_from_file_location("l3_common", HERE.parent / "supervisor/common.py")
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    driver, _ = common.configure(work)
    return driver


def build(driver, backend, source, out, *, mutant=False):
    out.mkdir()
    flags = ["--manifest", str(source.with_name("pruv.json"))]
    if mutant:
        # Deliberately invalid bodies must reach the differential judge.
        flags.append("--no-verify")
    built = driver.compile_pruv("rs", str(source), str(out), backend, flags)
    if built["rc"]:
        raise RuntimeError(f"compile/verify failed: {built['errors'] or built['stderr']}")
    extra = []
    if built["ll"]:
        extra, error = driver.build_llvm_objects(built["ll"], "updatepair", str(out))
        if error:
            raise RuntimeError(error)
    harness = out / "main.rs"
    harness.write_text((HERE / "harness.rs").read_text()
                       .replace("@HAND@", str(HERE / "hand/updatepair.rs"))
                       .replace("@SOL@", built["rs"]))
    exe = out / "runner"
    command([driver.RUSTC, "-O", "--edition", "2021", harness, "-o", exe, *extra])
    return exe


def judged_cases(lair_copy, work):
    if lair_copy is None:
        lair_copy = work / "lair"
        path = lair_copy / SOURCE
        path.parent.mkdir(parents=True)
        path.write_text(command(["git", "-C", LAIR, "show", f"{COMMIT}:{SOURCE}"]))
    rows = command(["node", HERE / "judge.mjs", lair_copy]).splitlines()
    if not rows:
        raise RuntimeError("judge returned no fixtures")
    return [tuple(row.split(" | ")) for row in rows]


def compare(exe, cases):
    actual = command([exe, "cases"], "".join(case + "\n" for case, _ in cases)).splitlines()
    if len(actual) != len(cases):
        raise RuntimeError(f"harness returned {len(actual)} rows for {len(cases)} cases")
    differences = {"hand": [], "pruv": []}
    for (case, expected), line in zip(cases, actual):
        hand, pruv = line.split("|")
        for label, value in (("hand", hand), ("pruv", pruv)):
            if value != expected:
                differences[label].append((case, expected, value))
    return differences


def run_mutants(driver, work, cases):
    original = (HERE / "root.pruv").read_text()
    killed = 0
    for name, old, new in MUTANTS:
        if original.count(old) != 1:
            raise RuntimeError(f"mutation site is missing or ambiguous: {name}")
        project = work / name
        project.mkdir()
        source = project / "root.pruv"
        source.write_text(original.replace(old, new))
        (project / "pruv.json").write_bytes((HERE / "pruv.json").read_bytes())
        for backend in ("rust", "llvm"):
            exe = build(driver, backend, source, project / backend, mutant=True)
            diffs = compare(exe, cases)
            count = len(diffs["pruv"])
            detected = count > 0 and not diffs["hand"]
            killed += detected
            status = f"killed ({count} mismatches)" if detected else "FAILED"
            print(f"rs/{backend} mutant {name}: {status}", flush=True)
    total = 2 * len(MUTANTS)
    print(f"{killed}/{total} mutant runs killed", flush=True)
    return killed == total



def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, help=f"directory containing pinned {SOURCE}")
    parser.add_argument("--only", choices=["cases", "mutants", "perf"])
    parser.add_argument("--rounds", type=int, default=5)
    parser.add_argument("--iterations", type=int, default=200000)
    args = parser.parse_args()
    if args.rounds < 1 or args.iterations < 1:
        parser.error("rounds and iterations must be positive")

    success = True
    with tempfile.TemporaryDirectory(prefix="updatepair-", dir=HERE) as directory:
        work = Path(directory)
        os.environ.setdefault("CLANG_MODULE_CACHE_PATH", str(work / "clang-cache"))
        cases = judged_cases(args.lair_copy, work) if args.only != "perf" else []
        driver = load_driver(work)
        if args.only != "mutants":
            for backend in ("rust", "llvm"):
                label = f"rs/{backend}"
                try:
                    exe = build(driver, backend, HERE / "root.pruv", work / backend)
                    if args.only != "perf":
                        diffs = compare(exe, cases)
                        count = sum(map(len, diffs.values()))
                        print(f"{label}: {len(cases)} cases, {count} unexplained differences", flush=True)
                        for lane, rows in diffs.items():
                            for row in rows[:5]:
                                print(f"  {lane} input/expected/actual: {row}", flush=True)
                        success &= count == 0
                    if args.only in (None, "perf"):
                        print(f"{label} perf: median of {args.rounds} rounds, {args.iterations} calls per cell", flush=True)
                        print(command([exe, "perf", str(args.rounds), str(args.iterations)]), end="", flush=True)
                except (RuntimeError, OSError, subprocess.SubprocessError) as error:
                    print(f"{label}: {getattr(error, 'stderr', None) or error}", file=sys.stderr, flush=True)
                    success = False
        if args.only in (None, "mutants"):
            success &= run_mutants(driver, work, cases)
    return 0 if success else 1


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(getattr(error, "stderr", None) or str(error))
