#!/usr/bin/env python3
"""Verify and compare the Lair custom-skill rules."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import platform
import re
import statistics
import sys
sys.dont_write_bytecode = True

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402
LAIR = REPO / 'work/lmapqpqqqr/lair'
BACKENDS = ("rust", "llvm")
MUTANTS = (
    ("folder_reject_dot", "c == 46 || c == 95", "c == 47 || c == 95"),
    ("account_cap", "return global && claude && index < 64", "return global && claude && index < 63"),
    ("frontmatter_last_name", "if name.lo < name.hi { selected = name; }", "if name.lo < name.hi && selected.lo == selected.hi { selected = name; }"),
    ("metadata_off_by_one", "return count > 2048;", "return count >= 2048;"),
)
CELLS = ("folder-tiny", "copy-tiny", "record-M", "front-M", "front-L", "summary-L")


def run(cmd, env, *, payload=None, check=True, timeout=240):
    return subprocess.run(list(map(str, cmd)), cwd=HERE, env=env, input=payload, text=True,
                          capture_output=True, check=check, timeout=timeout)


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
    main = out / "main.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                    .replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/customskills.rs")),
                    encoding="utf-8")
    exe = out / "runner"
    rustc = env.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    run([rustc, "--edition=2021", "-O", main, "-o", exe, *link], env)
    if env.get('QP_PERF'):
        run([rustc, '--edition=2021', '-O', '--cfg', 'hand_only', main, '-o', out / 'hand'], env)
    return exe, None


def compare(exe, cases, env):
    output = run([exe], env, payload="".join(case["input"] + "\n" for case in cases)).stdout
    lines = output.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"Expected {len(cases)} output lines, got {len(lines)}")
    differences = []
    for i, (case, line) in enumerate(zip(cases, lines), 1):
        expected = " ".join(case["expected"])
        hand, pruv = line.split("|")
        for lane, actual in (("hand", hand), ("pruv", pruv)):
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
            if diagnostic.get("code") not in ("verify_unknown", "verify_resource_limit", "verify_timeout"):
                return True
    return False


def mutants(cases, scratch, env):
    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    killed = 0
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
            killed += 1
            print(f"{name}: killed by verification")
            continue
        differences = compare(exe, cases, env)
        if any(diff[2] == "hand" for diff in differences):
            raise RuntimeError("Hand Rust differs from the oracle")
        killed += bool(differences)
        print(f"{name}: killed by {len(differences)} cases" if differences else f"{name}: survived")
    print(f'{killed}/{len(MUTANTS)} mutants killed')
    return killed != len(MUTANTS)


def measured(exe, cell, env):
    if platform.system() == "Darwin":
        # A fresh wrapper has exactly one child, so its child peak is per cell.
        child_peak = (
            "import resource, subprocess, sys\n"
            "print(subprocess.check_output(sys.argv[1:], text=True).strip())\n"
            "print(resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss / 1024)\n"
        )
        result = run([sys.executable, "-c", child_peak, exe, cell], env)
        elapsed, peak = map(float, result.stdout.splitlines())
        return elapsed, peak
    result = run(["/usr/bin/time", "-v", exe, cell], env)
    peak = re.search(r"Maximum resident set size \(kbytes\):\s+(\d+)", result.stderr)
    if not peak:
        raise RuntimeError(result.stderr)
    return float(result.stdout), int(peak[1])


def smoke(exe, backend, rounds, env):
    for cell in CELLS:
        samples = ([], [])
        lanes = (exe.with_name("hand"), exe)
        for round_index in range(rounds):
            for lane in (round_index % 2, 1 - round_index % 2):
                samples[lane].append(measured(lanes[lane], cell, env))
        hand, port = [statistics.median(t for t, _ in sample) for sample in samples]
        hand_rss, rss = [max(m for _, m in sample) for sample in samples]
        print(f"rs/{backend} {cell}: {hand:.3f} {port:.3f} {port / hand:.6f} ns/call; "
              f"{hand_rss:.0f} {rss:.0f} {rss / hand_rss:.6f} KiB", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("cases", "mutants", "perf"), default="cases")
    parser.add_argument("--lair-copy", type=lambda value: Path(value).resolve())
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=500)
    parser.add_argument("--rounds", type=int, default=5)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("--rounds must be positive and --random nonnegative")

    work = HERE / ".scratch"
    work.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="run-", dir=work) as temp:
        scratch = Path(temp)
        tempfile.tempdir = temp  # llvm_lto also creates temporary probe files.
        env = dict(os.environ, TMPDIR=temp)
        if args.only != "perf":
            source = args.lair_copy or LAIR
            cases = json.loads(run(["node", HERE / "judge.mjs", source, args.seed, args.random], env).stdout)
            if args.only == "mutants":
                return mutants(cases, scratch, env)
        if args.only == "perf":
            env["QP_PERF"] = "1"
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
    if exc.stdout:
        print(exc.stdout[-1000:], end="")
    print(exc.stderr, end="")


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except subprocess.CalledProcessError as exc:
        report(exc)
        raise SystemExit(1)
