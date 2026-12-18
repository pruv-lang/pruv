#!/usr/bin/env python3
"""Verify and compare the pinned Lair GitHub rules."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import platform
import sys
sys.dont_write_bytecode = True
import os as _os, sys as _sys
_sys.path.insert(0, _os.path.join(_os.path.dirname(_os.path.abspath(__file__)), '..', '..', '..', 'tests'))
import llvm_lto  # noqa: E402

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
COMMIT = "5f14b25b"
SOURCES = (Path("src/backend/github.ts"),)
BACKENDS = ("rust", "llvm")
MUTANTS = (
    ("unknown_flag", 'at(t, i, "unknown flag", true)', 'at(t, i, "unknown flags", true)'),
    ("retain_git_suffix", 'at(t, e - 4, ".git", true)', 'at(t, e - 4, ".git", false)'),
    ("pending_before_fail", "else if r.fail > 0 { r.kind = SummaryKind::Fail; }",
     "else if r.fail > 0 && r.pending == 0 { r.kind = SummaryKind::Fail; }"),
)
CELLS = ("classify_L", "remote_M", "summary_L", "bucket_tiny", "login_tiny")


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


def build(root, backend, out, env):
    out.mkdir()
    binding = out / "solution.rs"
    llvm = backend == "llvm"
    compiler = env.get("PRUVC_RS", REPO / "pruvc-rs/target/release/pruvc")
    if shutil.which(str(compiler)) is None:
        return None, f"rs/{backend}: compiler not found: {compiler}\n"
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
        llvm_link = llvm_lto.bench_link_args(clang, out / "solution.ll", REPO / "pruvc/runtime.c", rustc=env.get("RUSTC"))
        link = ["--cfg", "llvm", *llvm_link]
    main = out / "main.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                    .replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/ghparse.rs")),
                    encoding="utf-8")
    exe = out / "runner"
    rustc = env.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    run([rustc, "--edition=2021", "-O", main, "-o", exe, *link], env)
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


def perf(exe, backend, rounds, env):
    for cell in CELLS:
        for lane in ("hand", "pruv"):
            cmd = [exe, "perf", rounds, lane, cell]
            if backend == "llvm":
                mode = "-l" if platform.system() == "Darwin" else "-v"
                result = run(["/usr/bin/time", mode, *cmd], env, timeout=600)
                rss = next(line.strip() for line in result.stderr.splitlines()
                           if "maximum resident set size" in line.lower())
                print(result.stdout.strip(), rss)
            else:
                print(run(cmd, env, timeout=600).stdout, end="")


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
        env = dict(os.environ, TMPDIR=temp)
        if args.only != "perf":
            source = pinned_source(args.lair_copy, scratch, env)
            cases = json.loads(run(["node", HERE / "judge.mjs", source, args.seed, args.random], env).stdout)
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
                    perf(exe, backend, args.rounds, env)
            except subprocess.CalledProcessError as exc:
                report(exc)
                failed = True
            except (OSError, RuntimeError) as exc:
                print(f"rs/{backend}: {exc}")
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
