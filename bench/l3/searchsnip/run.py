"""Verify and judge the search snippet port against Lair 8bd72631."""
import argparse
import importlib.util
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
WORK = HERE / "work"
ROOT = HERE / "root.pruv"
HAND = HERE / "hand/searchsnip.rs"
MANIFEST = HERE / "pruv.json"
MUTANTS = {
    "head-limit": ("return 14;", "return 13;"),
    "drop-tag-name-colon": ("c == 58 || c == 46", "c == 59 || c == 46"),
    "missing-bom-space": ("b == 187 && c == 191", "b == 187 && c == 190"),
    "no-back-half": ("if to < n {", "if to < from {"),
}


def command(args, *, input=None, check=True):
    return subprocess.run([str(arg) for arg in args], input=input, text=True,
                          capture_output=True, check=check, timeout=600)


def structure():
    def shape(path):
        code = re.sub(r"//[^\n]*", "", path.read_text())
        entries = re.split(r"(?m)^(?:pub )?fn (\w+)", code)[1:]
        pairs = zip(entries[::2], entries[1::2])
        result = []
        for name, body in pairs:
            body = re.sub(r"(?m)^\s*(?:requires|ensures|invariant|decreases|assert|ghost let)\b[^\n]*", "", body)
            branch = re.findall(r"\b(?:if|else|while)\b", body)
            allocations = re.findall(r"\b(?:vec!|alloc\(|String::new\(|string_new\()", body.split("{", 1)[1])
            result.append((name, branch, len(allocations)))
        return result

    hand, pruv = shape(HAND), shape(ROOT)
    if hand != pruv:
        raise RuntimeError(f"Structure differs: {hand} != {pruv}")
    print(f"structure: {len(hand)} functions; differences 0 (order, branches, loops, allocation sites)", flush=True)


def configure():
    spec = importlib.util.spec_from_file_location(
        "l3_common", HERE.parent / "supervisor/common.py")
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    return common.configure(WORK)[0]


def harness(path, rustc, solution, extra=(), hand_only=False, llvm=False):
    path.mkdir(parents=True, exist_ok=True)
    src = path / "main.rs"
    src.write_text((HERE / "harness.rs").read_text()
                   .replace("@HAND@", str(HAND)).replace("@SOL@", str(solution)))
    exe = path / "runner"
    flags = ["--cfg", "hand_only"] if hand_only else []
    if llvm:
        flags.extend(["--cfg", "llvm"])
    command([rustc, "-O", "--edition", "2021", src, "-o", exe, *flags, *extra])
    return exe


def build(g2, backend, path, root=ROOT, manifest=MANIFEST):
    path.mkdir(parents=True, exist_ok=True)
    result = g2.compile_pruv("rs", str(root), str(path), backend, ["--manifest", str(manifest)])
    if result["rc"]:
        return None, result["errors"] or result["stderr"]

    extra = []
    if result["ll"]:
        extra, error = g2.build_llvm_objects(result["ll"], "searchsnip", str(path))
        if error:
            raise RuntimeError(error)
    return harness(path, g2.RUSTC, result["rs"], extra, llvm=backend == "llvm"), None


def compare(exe, label, lane):
    answers = exe.parent / "answers.txt"
    answers.write_text(command([exe, "cases"], input=(WORK / "inputs.txt").read_text()).stdout)
    judge = command(["node", HERE / "judge.mjs", "check", WORK, answers, lane], check=False)
    summary = judge.stdout.strip()
    counts = re.fullmatch(r"differences: snippets (\d+), scanner windows (\d+)", summary)
    if counts is None:
        raise RuntimeError(f"{label}: judge failed: {judge.stderr or summary}")
    clean = counts.groups() == ("0", "0")
    if judge.returncode != int(not clean):
        raise RuntimeError(f"{label}: inconsistent judge exit {judge.returncode}: {summary}")
    print(f"{label}: {summary}", flush=True)
    if judge.stderr and " " not in label:
        print(judge.stderr.strip(), file=sys.stderr)
    return clean


def mutants(g2, backend, path):
    killed = 0
    original = ROOT.read_text()
    for name, (old, new) in MUTANTS.items():
        assert original.count(old) == 1, name
        folder = path / name
        folder.mkdir(parents=True, exist_ok=True)
        root = folder / "root.pruv"
        manifest = folder / "pruv.json"
        root.write_text(original.replace(old, new))
        shutil.copyfile(MANIFEST, manifest)
        label = f"rs/{backend} {name}"
        exe, error = build(g2, backend, folder, root, manifest)
        if error:
            if not isinstance(error, list) or any(item.get("stage") != "verify" for item in error):
                raise RuntimeError(f"{label}: {error}")
            print(f"{label}: killed by verifier", flush=True)
            killed += 1
        elif not compare(exe, label, 1):
            print(f"{label}: killed by cases", flush=True)
            killed += 1
        else:
            print(f"{label}: SURVIVED", flush=True)
    print(f"rs/{backend}: {killed}/{len(MUTANTS)} mutants killed", flush=True)
    return killed == len(MUTANTS)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, help="directory containing the pinned src/ files")
    parser.add_argument("--only", choices=["structure", "cases", "mutants", "perf"])
    parser.add_argument("--rounds", type=int, default=7)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=500)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("--rounds must be positive and --random nonnegative")
    if args.only in (None, "cases", "mutants") and args.lair_copy is None:
        parser.error("--lair-copy is required for cases and mutants")
    structure()
    if args.only == "structure":
        return 0
    g2 = configure()
    judged = args.only in (None, "cases", "mutants")
    ok = True
    if judged:
        prepared = command(["node", HERE / "judge.mjs", "prepare", args.lair_copy.resolve(),
                            WORK, args.seed, args.random])
        print(prepared.stdout.strip(), flush=True)
        exe = harness(WORK / "hand", g2.RUSTC, HAND, hand_only=True)
        ok = compare(exe, "hand", 0)
    for backend in ("rust", "llvm"):
        path = WORK / backend
        exe, error = build(g2, backend, path)
        if error:
            print(f"rs/{backend}: {error}", file=sys.stderr)
            ok = False
            continue
        print(f"rs/{backend}: verified and built", flush=True)
        if judged:
            ok &= compare(exe, f"rs/{backend}", 1)
        if args.only in (None, "mutants"):
            ok &= mutants(g2, backend, path / "mutants")
        if args.only == "perf":
            for cell in ("M", "L"):
                print(f"rs/{backend}: {command([exe, 'perf', cell, args.rounds]).stdout.strip()}")
    return int(not ok)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, subprocess.TimeoutExpired) as error:
        sys.exit(str(error))
    except subprocess.CalledProcessError as error:
        sys.exit(error.stderr or error.stdout or str(error))
