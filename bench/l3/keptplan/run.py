"""Check keptplan against Lair and optionally run the performance smoke cells."""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
ROOT = HERE / "root.pruv"
HAND = HERE / "hand/keptplan.rs"
MANIFEST = HERE / "pruv.json"
LAIR = Path("/Users/spica4345/Projects/lair")
COMMIT = "33d3e35c"
SOURCES = ("src/backend/kept-restore.ts",)
Q_MUTANTS = (
    ("same-absent-needs-present", "if b_present && b_kind == 0 {\n      return 1;", "if b_kind == 0 {\n      return 1;"),
    ("same-skipped-equal", "if a_kind != 2 && b_present && b_kind == a_kind && blob_equal {", "if b_present && b_kind == a_kind && blob_equal {"),
    ("same-blob-ignored", "b_kind == a_kind && blob_equal {", "b_kind == a_kind {"),
    ("gate-snapshot-first", "if slot_present && moved {\n    return 0 - 1;", "if slot_present && moved && !has_snapshot {\n    return 0 - 1;"),
    ("gate-overflow-ignored", "(has_concurrent || overflow)", "(has_concurrent)"),
    ("gate-mixed-dropped", "if mixed_in || (slot_present && slot_mixed) {", "if mixed_in {"),
    ("pre-unsafe-ignored", "if !has_before || before_kind == 2 || !before_safe {", "if !has_before || before_kind == 2 {"),
    ("pre-skipped-ignored", "if !has_before || before_kind == 2 || !before_safe {", "if !has_before || !before_safe {"),
    ("need-read-absent", "if before_kind != 0 {\n    return 1;", "if before_kind != 5 {\n    return 1;"),
    ("verdict-skipped-state-ok", "if state_kind == 2 {\n    return 106;", "if state_kind == 2 {\n    return 105;"),
    ("verdict-unreadable-ignored", "if before_kind != 0 && !blob_readable {", "if before_kind != 0 && !blob_readable && false {"),
    ("verdict-mixed-before-shared", "if shared {\n    reason = 1;\n  } else if mixed {\n    reason = 2;", "if mixed {\n    reason = 2;\n  } else if shared {\n    reason = 1;"),
    ("verdict-skipped-after-ok", "} else if !has_after || after_kind == 2 {", "} else if !has_after {"),
    ("verdict-changed-ignored", "} else if kept_same(state_kind, true, after_kind, blob_eq_after) == 0 {", "} else if false {"),
    ("verdict-action-swapped", "let mut action: i64 = 2;\n  if before_kind == 0 {\n    action = 1;", "let mut action: i64 = 1;\n  if before_kind == 0 {\n    action = 2;"),
    ("write-trash-written", "if action == 1 {\n    return 1;\n  }\n  if before_kind == 0", "if action == 1 {\n    return 9;\n  }\n  if before_kind == 0"),
    ("write-changed-ignored", "if !has_item || kept_same(probe_kind, true, current_kind, blob_eq_current) == 0 {", "if !has_item {"),
    ("write-missing-ignored", "if before_kind == 0 || before_kind == 2 {\n    return 2;", "if before_kind == 0 {\n    return 2;"),
    ("end-place-ignored", "if place_failed {\n    return 4;", "if place_failed && false {\n    return 4;"),
    ("trash-expect-absent", "if state_kind == 0 || state_kind == 2 {\n    return 0;", "if state_kind == 2 {\n    return 0;"),
    ("trash-expect-no-item", "return kept_same(state_kind, has_item, current_kind, blob_eq_current);", "return kept_same(state_kind, true, current_kind, blob_eq_current);"),
)


def command(args, check=True):
    result = subprocess.run(list(map(str, args)), capture_output=True, timeout=600)
    if check and result.returncode:
        raise RuntimeError(f"{args[0]} exited {result.returncode}\n"
                           + (result.stdout + result.stderr).decode(errors="replace"))
    return result


def build(compiler, backend, source, directory):
    directory.mkdir(parents=True, exist_ok=True)
    generated = directory / "generated.rs"
    llvm = directory / "generated.ll"
    if backend == "rust":
        flags = ["--emit", "rs", "-o", generated]
    else:
        flags = ["--backend", "llvm", "--emit", "ll", "--rust-bindings", generated, "-o", llvm]
    result = command([compiler, source, "--manifest", source.with_name("pruv.json"), *flags], check=False)
    if result.returncode:
        errors = []
        for line in (result.stdout + result.stderr).decode(errors="replace").splitlines():
            if line.startswith("{"):
                errors.append(json.loads(line))
        if errors and all(error.get("stage") == "verify" for error in errors):
            return None, errors
        raise RuntimeError((result.stdout + result.stderr).decode(errors="replace"))

    link = []
    if backend == "llvm":
        clang = os.getenv("CLANG", "clang")
        for path, flags in (
            (llvm, ["-Wno-override-module"]),
            (REPO / "pruvc/runtime.c", ["-std=c11", "-DPRUV_RUST_ALLOCATOR"]),
        ):
            obj = directory / (path.stem + ".o")
            command([clang, "-O2", *flags, "-c", path, "-o", obj])
            link.extend(["-C", f"link-arg={obj}"])
    harness = directory / "main.rs"
    harness.write_text((HERE / "harness.rs").read_text()
                       .replace("@SOL@", str(generated)).replace("@HAND@", str(HAND)))
    exe = directory / "runner"
    rustc = os.getenv("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    command([rustc, "-O", "--edition", "2021", *(["--cfg", "llvm"] if backend == "llvm" else []), harness, "-o", exe, *link])
    return exe, None


def compare(judge, exe, lane, mutation=False):
    result = command([*judge, exe, lane], check=False)
    output = result.stdout.decode().strip()
    verdict = re.fullmatch(rf"{lane}: \d+ fixtures, (\d+) unexplained differences", output)
    if not verdict or result.returncode != int(int(verdict[1]) != 0):
        raise RuntimeError(f"judge failed\n{output}\n{result.stderr.decode()}")
    print(output, flush=True)
    if result.returncode and not mutation:
        print(result.stderr.decode(), end="", file=sys.stderr)
    return result.returncode == 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, help="directory containing the pinned src tree")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=200)
    parser.add_argument("--perf", action="store_true")
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("rounds must be positive and random must be nonnegative")

    original = ROOT.read_text()
    functions = r"^((?:pub )?)fn (\w+)"
    if re.findall(functions, original, re.M) != re.findall(functions, HAND.read_text(), re.M):
        raise RuntimeError("hand and Pruv function order or visibility differs")
    local = REPO / "pruvc-rs/target/release/pruvc"
    installed = LAIR.parent / "pruv/pruvc-rs/target/release/pruvc"
    compiler = Path(os.getenv("PRUVC_RS") or (local if local.is_file() else installed))
    if not compiler.is_file():
        raise RuntimeError("set PRUVC_RS to an existing pruvc-rs executable")

    with tempfile.TemporaryDirectory(prefix=".gate-", dir=HERE) as tmp:
        work = Path(tmp)
        os.environ["TMPDIR"] = str(work)
        lair = args.lair_copy.resolve() if args.lair_copy else work / "lair"
        if not args.lair_copy:
            for source in SOURCES:
                dest = lair / source
                dest.parent.mkdir(parents=True, exist_ok=True)
                dest.write_bytes(command(["git", "-C", LAIR, "show", f"{COMMIT}:{source}"]).stdout)
        judge = [os.getenv("NODE", "node"), HERE / "judge.mjs", lair, args.seed, args.random]
        print(command(judge).stdout.decode().strip(), flush=True)

        mutants = {}
        for name, before, after in Q_MUTANTS:
            if original.count(before) != 1:
                raise RuntimeError(f"ambiguous mutation anchor: {name}")
            source = work / name / ROOT.name
            source.parent.mkdir()
            source.write_text(original.replace(before, after))
            shutil.copyfile(MANIFEST, source.with_name("pruv.json"))
            mutants[name] = source

        failed = False
        for backend in ("rust", "llvm"):
            try:
                exe, errors = build(compiler, backend, ROOT, work / backend)
                if errors:
                    raise RuntimeError(f"baseline verification failed: {errors}")
                print(f"rs/{backend}", flush=True)
                hand_ok = compare(judge, exe, "hand")
                pruv_ok = compare(judge, exe, "pruv")
                failed |= not (hand_ok and pruv_ok)
                if args.perf and hand_ok and pruv_ok:
                    print(command([exe, "perf", args.rounds]).stdout.decode(), end="", flush=True)
                killed = 0
                for name, source in mutants.items():
                    print(f"rs/{backend}/{name}", flush=True)
                    mutant, errors = build(compiler, backend, source, work / backend / name)
                    if errors:
                        print("killed by verification", flush=True)
                        killed += 1
                    else:
                        killed += not compare(judge, mutant, "pruv", mutation=True)
                print(f"rs/{backend}: {killed}/{len(mutants)} mutants killed", flush=True)
                failed |= killed != len(mutants)
            except (OSError, RuntimeError, subprocess.SubprocessError) as exc:
                print(f"rs/{backend}: {exc}", file=sys.stderr, flush=True)
                failed = True
        return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, RuntimeError, subprocess.SubprocessError) as exc:
        sys.exit(str(exc))
