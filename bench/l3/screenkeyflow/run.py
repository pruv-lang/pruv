"""Verify and benchmark the remote-screen key port against pinned Lair source."""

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
REPO = HERE.parents[2]
ROOT = HERE / "root.pruv"
HAND = HERE / "hand/screenkeyflow.rs"
MANIFEST = HERE / "pruv.json"
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
PIN = "8bd72631"
SOURCE = "src/renderer/remote-screen.ts"
MUTANTS = {
    "keyup-after-root-test": (
        "if sent { out = out * 16 + 3; }\n    if !inside_root { return out; }",
        "if !inside_root { return out; }\n    if sent { out = out * 16 + 3; }"),
    "ignore-altgraph": ("!alt_graph && (meta || ctrl || (alt && !guest_mac))",
                        "meta || ctrl || (alt && !guest_mac)"),
    "space-as-text": (' && !(string_eq(key, " ") && string_eq(code, "Space")) {\n', " {\n"),
    "win-combo-order": (
        "if win_combo { out = out * 16 + 8; }\n    out = out * 16 + 5;",
        "out = out * 16 + 5;\n    if win_combo { out = out * 16 + 8; }"),
    "drop-ime-key": ('\n        || string_eq(key, "Unidentified");', ';'),
    "paste-on-repeat": ("if !repeat { out = out * 16 + 4; }", "out = out * 16 + 4;"),
}


def command(args, *, data=None, check=True, timeout=120):
    result = subprocess.run([str(arg) for arg in args], input=data, capture_output=True,
                            text=True, timeout=timeout)
    if check and result.returncode:
        raise RuntimeError(f"{args[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def check_structure():
    pattern = re.compile(r"^(?:pub )?fn (\w+)", re.M)
    hand, pruv = (pattern.findall(path.read_text()) for path in (HAND, ROOT))
    if hand != pruv:
        raise RuntimeError(f"function names/order differ: {hand} != {pruv}")
    print(f"structure: {len(hand)} hand / {len(pruv)} Pruv functions in matching order", flush=True)


def prepare(args, work):
    src = args.lair_copy
    if src is None:
        src = work / "pinned"
        dest = src / SOURCE
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_text(command(["git", "-C", LAIR, "show", f"{PIN}:{SOURCE}"]).stdout)
    result = command(["node", HERE / "judge.mjs", src, work, "prepare", args.seed, args.random])
    print(f"Lair excerpts match {PIN}\n{result.stdout.strip()}", flush=True)
    return (work / "cases.txt").read_text()


def configure():
    spec = importlib.util.spec_from_file_location("g2", REPO / "bench/g2/run.py")
    g2 = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(g2)
    g2.RUSTC = os.environ.get("RUSTC", g2.RUSTC)
    binary = Path(os.environ.get("PRUVC_RS", g2.PRUVC_RS)).expanduser().resolve()
    if not binary.is_file():
        raise RuntimeError("pruvc-rs binary unavailable. Set PRUVC_RS to an existing binary.")
    g2.COMPILERS = {"rs": [str(binary)]}
    return g2


def harness(rustc, directory, solution, extra=(), hand_only=False):
    directory.mkdir(parents=True, exist_ok=True)
    main = directory / "main.rs"
    main.write_text((HERE / "harness.rs").read_text()
                    .replace('"hand/screenkeyflow.rs"', f'"{HAND}"')
                    .replace("@SOL@", str(solution)))
    exe = directory / "runner"
    args = [rustc, "-O", "--edition", "2021", "-C", "target-cpu=native", main, "-o", exe, *extra]
    if hand_only:
        args.extend(["--cfg", "hand_only"])
    command(args)
    return exe


def build(g2, backend, directory, root=ROOT, manifest=MANIFEST):
    directory.mkdir(parents=True, exist_ok=True)
    compiled = g2.compile_pruv("rs", str(root), str(directory), backend, [
        "--manifest", str(manifest), "--proof-cache", str(directory / "proof"),
        "--module-cache", str(directory / "modules"),
    ], wall=120)
    if compiled["rc"]:
        return None, compiled["errors"] or compiled["stderr"]
    extra = []
    if compiled["ll"]:
        extra, error = g2.llvm_lto.host_objects(
            g2.RUSTC, g2.CLANG, compiled["ll"], Path(g2.ROOT) / "pruvc/runtime.c", str(directory), "screenkeyflow", native=True)
        if error:
            raise RuntimeError(error)
    return harness(g2.RUSTC, directory, compiled["rs"], extra), None


def compare(exe, work, data, lanes, *, mutant=False):
    answers = exe.parent / "answers.txt"
    answers.write_text(command([exe, "cases"], data=data).stdout)
    ok = True
    for lane in lanes:
        judged = command(["node", HERE / "judge.mjs", "-", work, "check", answers, lane], check=False)
        if not judged.stdout.strip().endswith("unexplained differences"):
            raise RuntimeError(judged.stderr or judged.stdout)
        if not mutant:
            print(f"{('hand', 'Pruv')[lane]}: {judged.stdout.strip()}", flush=True)
            if judged.stderr:
                print(judged.stderr.rstrip(), file=sys.stderr)
        ok &= judged.returncode == 0
    return ok


def mutants(g2, backend, work, data):
    source = ROOT.read_text()
    killed = 0
    for name, (old, new) in MUTANTS.items():
        assert source.count(old) == 1, name
        folder = work / backend / "mutants" / name
        folder.mkdir(parents=True)
        root = folder / "root.pruv"
        root.write_text(source.replace(old, new))
        manifest = folder / "pruv.json"
        shutil.copyfile(MANIFEST, manifest)
        exe, error = build(g2, backend, folder, root, manifest)
        if error:
            if not isinstance(error, list) or not all(item.get("stage") == "verify" for item in error):
                raise RuntimeError(f"{name}: unexpected compiler failure: {error}")
            outcome = "verifier"
        else:
            outcome = "SURVIVED" if compare(exe, work, data, [1], mutant=True) else "cases"
        killed += outcome != "SURVIVED"
        print(f"rs/{backend} {name}: {outcome}", flush=True)
    print(f"rs/{backend}: {killed}/{len(MUTANTS)} mutants killed", flush=True)
    return killed == len(MUTANTS)


def run(args, work):
    os.environ["TMPDIR"] = str(work)
    data = None
    ok = True
    if args.only in (None, "cases", "mutants"):
        data = prepare(args, work)
        rustc = os.environ.get("RUSTC") or Path.home() / ".cargo/bin/rustc"
        try:
            print("Standalone Rust reference", flush=True)
            ok &= compare(harness(rustc, work / "hand", HAND, hand_only=True), work, data, [0])
        except (OSError, RuntimeError, subprocess.TimeoutExpired) as exc:
            print(f"Standalone Rust reference: {exc}", file=sys.stderr)
            ok = False
    g2 = configure()
    for backend in ("rust", "llvm"):
        try:
            exe, error = build(g2, backend, work / backend)
            if error:
                raise RuntimeError(error)
            print(f"rs/{backend}: verified and built", flush=True)
            if data is not None:
                matched = compare(exe, work, data, [0, 1])
                ok &= matched
                if matched and args.only in (None, "mutants"):
                    ok &= mutants(g2, backend, work, data)
            if args.only in (None, "perf"):
                print(command([exe, "perf", args.rounds, args.calls]).stdout.strip(), flush=True)
        except (OSError, RuntimeError, subprocess.TimeoutExpired) as exc:
            print(f"rs/{backend}: {exc}", file=sys.stderr)
            ok = False
    return int(not ok)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("structure", "cases", "mutants", "perf"))
    parser.add_argument("--lair-copy", type=Path, help="directory containing the pinned src/ files")
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=500, help="seeded random event pairs")
    parser.add_argument("--rounds", type=int, default=7)
    parser.add_argument("--calls", type=int, default=500_000, help="calls per round and implementation")
    args = parser.parse_args()
    if args.random < 0 or min(args.rounds, args.calls) < 1:
        parser.error("--random must be nonnegative and --rounds and --calls must be positive")
    check_structure()
    if args.only == "structure":
        return 0
    with tempfile.TemporaryDirectory(prefix="work-", dir=HERE) as directory:
        return run(args, Path(directory))


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, RuntimeError, subprocess.TimeoutExpired) as exc:
        sys.exit(str(exc))
