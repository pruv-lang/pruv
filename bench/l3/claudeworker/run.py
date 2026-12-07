#!/usr/bin/env python3
"""Verify the Claude worker pure functions against pinned Lair."""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import sys
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / 'tests'))
sys.dont_write_bytecode = True
import llvm_lto  # noqa: E402

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
LAIR = Path("/Users/spica4345/Projects/lair")
COMMIT = "5f14b25b"
SOURCES = (Path("src/backend/claude-worker.ts"),)
BACKENDS = ("rust", "llvm")
CELLS = ("tool_title/M", "activity_target/M", "edit_paths_ok/tiny",
         "same_or_ancestor/tiny", "worker_prompt/M")
MUTANTS = (
    ("title_limit", "clip(target, 60, false)", "clip(target, 59, false)"),
    ("unknown_edit_key", "vec_get::<String>(keys, i)) { return EditPathStatus::UnknownKey; }",
     "vec_get::<String>(keys, i)) { return EditPathStatus::InvalidPath; }"),
    ("linux_missing_socat",
     "return platform == Platform::Darwin || (platform == Platform::Linux && bwrap && socat);",
     "return platform == Platform::Darwin || (platform == Platform::Linux && bwrap);"),
)


def run(cmd, env, *, payload=None, check=True, timeout=240):
    return subprocess.run(list(map(str, cmd)), cwd=HERE, env=env, input=payload, text=True,
                          capture_output=True, check=check, timeout=timeout)


def pinned_source(copy, scratch, env):
    if copy is not None:
        return copy
    local = HERE / "_lair"
    if local.is_dir():
        return local
    source = scratch / "lair"
    for file in SOURCES:
        target = source / file
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(run(["git", "-C", LAIR, "show", f"{COMMIT}:{file}"], env).stdout,
                          encoding="utf-8")
    return source


def build_harness(binding, out, env, link=()):
    main = out / "main.rs"
    hand = HERE / "hand/claudeworker.rs"
    source = (HERE / "harness.rs").read_text(encoding="utf-8").replace("@HAND@", str(hand))
    if binding is None:
        link = ("--cfg", "hand_only", *link)
    else:
        source = source.replace("@SOL@", str(binding))
    main.write_text(source, encoding="utf-8")
    exe = out / "runner"
    rustc = env.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    run([rustc, "--edition=2021", "-O", main, "-o", exe, *link], env)
    return exe


def build(root, backend, out, env):
    out.mkdir()
    binding = out / "solution.rs"
    llvm = backend == "llvm"
    compiler = env.get("PRUVC_RS", REPO / "pruvc-rs/target/release/pruvc")
    cmd = [compiler, root, "--manifest", root.with_name("pruv.json"), "--backend", backend,
           "--proof-cache", out.parent / "proof", "--module-cache", out.parent / "modules",
           "--emit", "ll" if llvm else "rs", "-o", out / "solution.ll" if llvm else binding]
    if llvm:
        cmd += ["--rust-bindings", binding]
    verification = run(cmd, env, check=False)
    if verification.returncode:
        return None, verification.stdout + verification.stderr
    print(f"rs/{backend}: verified and emitted ({out.name})", flush=True)
    link = []
    if llvm:
        clang = env.get("CLANG", "clang")
        llvm_link = llvm_lto.bench_link_args(clang, out / "solution.ll", REPO / "pruvc/runtime.c")
        link = ["--cfg", "llvm", *llvm_link]
    return build_harness(binding, out, env, link), None


def compare(exe, cases, env, lanes=("hand", "pruv")):
    output = run([exe], env, payload="".join(case["input"] + "\n" for case in cases)).stdout
    lines = output.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"Expected {len(cases)} output lines, got {len(lines)}")
    differences = []
    for i, (case, line) in enumerate(zip(cases, lines), 1):
        expected = case["expected"]
        outputs = line.split("|")
        if len(outputs) != len(lanes):
            raise RuntimeError(f"Expected {len(lanes)} lane outputs for case {i}, got {len(outputs)}")
        for lane, actual in zip(lanes, outputs):
            if actual != expected:
                differences.append((i, case["label"], lane, expected, actual, case["input"]))
    return differences


def killed_by_proof(error):
    for line in error.splitlines():
        try:
            diagnostic = json.loads(line)
        except ValueError:
            continue
        if isinstance(diagnostic, dict) and diagnostic.get("stage") == "verify":
            if diagnostic.get("code") != "verify_unknown":
                return True
    return False


def mutants(cases, scratch, env):
    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    failed = False
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise RuntimeError(f"Stale mutant {name}")
        mutation = scratch / name
        mutation.mkdir()
        shutil.copyfile(HERE / "pruv.json", mutation / "pruv.json")
        root = mutation / "root.pruv"
        root.write_text(source.replace(old, new), encoding="utf-8")
        exe, error = build(root, "rust", mutation / "rust", env)
        if error:
            if not killed_by_proof(error):
                raise RuntimeError(error)
            print(f"{name}: killed by verification")
            continue
        differences = compare(exe, cases, env)
        if any(diff[2] == "hand" for diff in differences):
            raise RuntimeError("Hand Rust differs from the oracle")
        failed |= not differences
        print(f"{name}: killed by {len(differences)} cases" if differences else f"{name}: survived")
    return failed


def smoke(exe, backend, rounds, env):
    for cell in CELLS:
        samples = []
        for lane in ("hand", "pruv"):
            cmd = [exe, "perf", rounds, cell, lane]
            if backend == "llvm":
                if os.uname().sysname == "Linux":
                    cmd = ["/usr/bin/time", "-f", "max RSS: %M KiB", *cmd]
                elif os.uname().sysname == "Darwin":
                    cmd = ["/usr/bin/time", "-l", *cmd]
            measurement = run(cmd, env, timeout=600)
            rss = None
            for line in measurement.stderr.splitlines():
                if "max RSS:" in line or "maximum resident set size" in line:
                    print(f"{cell} {lane}: {line.strip()}")
                    rss = int(re.search(r"\d+", line)[0])
            print(measurement.stdout, end="")
            metrics = re.search(r": (\d+) ns/\d+, (\d+) allocations, (\d+) peak heap bytes",
                                measurement.stdout)
            samples.append(tuple(map(int, metrics.groups())) + (rss,))
        ratios = []
        for name, hand, pruv in zip(("time", "allocations", "peak heap", "RSS"), *samples):
            if hand is None or pruv is None:
                continue
            ratio = f"{pruv / hand:.3f}x" if hand else ("1.000x (both zero)" if not pruv else "hand zero")
            ratios.append(f"{name} {ratio}")
        print(f"{cell} pruv/hand: {', '.join(ratios)}")



def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("cases", "mutants", "perf"), default="cases")
    parser.add_argument("--lair-copy", type=lambda value: Path(value).resolve())
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=500)
    parser.add_argument("--rounds", type=int, default=5)
    parser.add_argument("--hand-only", action="store_true", help="run the case oracle against hand Rust")
    parser.add_argument("--pinned-brief", action="store_true",
                        help="stage the assignment's pinned source from .lair-briefs")
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("--rounds must be positive and --random nonnegative")

    if args.hand_only and args.only != "cases":
        parser.error("--hand-only requires --only cases")
    if args.pinned_brief and args.lair_copy is not None:
        parser.error("use only one of --pinned-brief and --lair-copy")
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as temp:
        scratch = Path(temp)
        env = dict(os.environ, TMPDIR=temp, PYTHONDONTWRITEBYTECODE="1")
        compiler = Path(env.get("PRUVC_RS", REPO / "pruvc-rs/target/release/pruvc"))
        if not args.hand_only and not compiler.is_file():
            raise SystemExit(f"Missing Pruv compiler: {compiler}")
        if args.only != "perf":
            if args.pinned_brief:
                source = scratch / "lair"
                target = source / SOURCES[0]
                target.parent.mkdir(parents=True)
                shutil.copyfile(REPO / ".lair-briefs/claude-worker.ts", target)
            else:
                source = pinned_source(args.lair_copy, scratch, env)
            cases = json.loads(run(["node", HERE / "judge.mjs", source, args.seed, args.random], env).stdout)
            if args.hand_only:
                exe = build_harness(None, scratch, env)
                differences = compare(exe, cases, env, lanes=("hand",))
                print(f"hand Rust: {len(cases)} cases, {len(differences)} differences")
                for diff in differences[:8]:
                    print("DIFF", repr(diff)[:1000])
                return bool(differences)
            if args.only == "mutants":
                return mutants(cases, scratch, env)
        failed = False
        for backend in BACKENDS:
            try:
                exe, error = build(HERE / "root.pruv", backend, scratch / backend, env)
                if error:
                    print(error, end="")
                    failed = True
                elif args.only == "cases":
                    differences = compare(exe, cases, env)
                    print(f"rs/{backend}: {len(cases)} cases, {len(differences)} unexplained differences")
                    for diff in differences[:8]:
                        print("DIFF", repr(diff)[:1000])
                    failed |= bool(differences)
                else:
                    print(f"rs/{backend}: smoke only, {args.rounds} rounds")
                    smoke(exe, backend, args.rounds, env)
            except subprocess.CalledProcessError as exc:
                report(exc)
                failed = True
        return failed


def report(exc):
    print(exc)
    print(exc.stdout, end="")
    print(exc.stderr, end="")


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except subprocess.CalledProcessError as exc:
        report(exc)
        raise SystemExit(1)
