#!/usr/bin/env python3
"""Compare Claude inspection decisions with the pinned Lair oracle."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto

SOURCE = Path("src/backend/claude-engine.ts")
COMMIT = "5f14b25b"
BACKENDS = ("rust", "llvm")
MUTANTS = (
    ("equal_is_older", "c < z)));", "c <= z)));"),
    ("cap_evicts_wrong_end", "remove: Some(0), append: true", "remove: Some(15), append: true"),
    ("bash_searches_later_git", "if git[i] { return bash[i]; }", "if git[i] && bash[i] { return true; }"),
    ("label_requires_anchored_name", "named(s, head.start, head.end, true)", "named(s, head.start, head.end, false)"),
)


def run(cmd, env, *, payload=None, check=True, timeout=240):
    return subprocess.run(list(map(str, cmd)), cwd=HERE, env=env, input=payload, text=True,
                          capture_output=True, check=check, timeout=timeout)


def pinned_source(copy, scratch, env):
    if copy is not None:
        return copy
    source = scratch / "lair"
    target = source / SOURCE
    target.parent.mkdir(parents=True)
    target.write_text(run(["git", "-C", os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")), "show",
                           f"{COMMIT}:{SOURCE}"], env).stdout, encoding="utf-8")
    return source


def compile_harness(out, binding, env, link=()):
    main = out / "main.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                    .replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/claudeprobe.rs")),
                    encoding="utf-8")
    exe = out / "runner"
    rustc = env.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    run([rustc, "--edition=2021", "-O", main, "-o", exe, *link], env)
    return exe


def build(root, backend, out, env):
    out.mkdir()
    binding = out / "solution.rs"
    llvm = backend == "llvm"
    compiler = env["PRUVC_RS"]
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
    return compile_harness(out, binding, env, link), None


def compare(exe, cases, env, lanes=("hand", "pruv")):
    output = run([exe], env, payload="".join(c["input"] + "\n" for c in cases)).stdout
    lines = output.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"Expected {len(cases)} output lines, got {len(lines)}")
    differences = []
    for i, (case, line) in enumerate(zip(cases, lines), 1):
        expected = " ".join(case["expected"])
        fields = line.split("|")
        if len(fields) != len(lanes):
            raise RuntimeError(f"Invalid lane output for case {i}: {line!r}")
        for lane, actual in zip(lanes, fields):
            if actual != expected:
                differences.append((i, case["label"], lane, expected, actual, case["input"]))
    return differences


def report_cases(label, cases, differences):
    print(f"{label}: {len(cases)} cases, {len(differences)} differences")
    for diff in differences[:8]:
        print("DIFF", repr(diff)[:1000])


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
    root = HERE / "root.pruv"
    source = root.read_text(encoding="utf-8")
    baseline, error = build(root, "rust", scratch / "baseline", env)
    if error:
        raise RuntimeError(error)
    differences = compare(baseline, cases, env)
    if differences:
        report_cases("baseline", cases, differences)
        return 1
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
    return int(failed)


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

    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as temp:
        scratch = Path(temp)
        compiler = os.environ.get("PRUVC_RS", str(REPO / "pruvc-rs/target/release/pruvc"))
        env = dict(os.environ, TMPDIR=temp, PRUVC_RS=compiler)
        if args.only != "perf":
            source = pinned_source(args.lair_copy, scratch, env)
            cases = json.loads(run(["node", HERE / "judge.mjs", source, args.seed, args.random], env).stdout)
        if not shutil.which(compiler):
            if args.only == "cases":
                out = scratch / "hand"
                out.mkdir()
                exe = compile_harness(out, out / "unused.rs", env, ["--cfg", "hand_only"])
                report_cases("hand", cases, compare(exe, cases, env, ("hand",)))
            print(f"rs/rust, rs/llvm blocked: compiler unavailable: {compiler}", file=sys.stderr)
            return 1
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
                    report_cases(f"rs/{backend}", cases, differences)
                    failed |= bool(differences)
                else:
                    print(f"rs/{backend}: smoke only, {args.rounds} rounds")
                    print(run([exe, "perf", args.rounds], env, timeout=600).stdout, end="")
            except (subprocess.CalledProcessError, RuntimeError, OSError) as exc:
                report(exc)
                failed = True
        return int(failed)


def report(exc):
    print(exc, file=sys.stderr)
    if isinstance(exc, subprocess.CalledProcessError):
        print(exc.stdout, end="")
        print(exc.stderr, end="", file=sys.stderr)


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (subprocess.CalledProcessError, RuntimeError, OSError) as exc:
        report(exc)
        raise SystemExit(1)
