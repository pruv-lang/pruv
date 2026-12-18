#!/usr/bin/env python3
"""Compare hand Rust and both Pruv back ends against pinned Lair decisions."""
import argparse
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto

COMMIT = "03f76602a"
LAIR_SOURCES = {
    "request-budget.ts": "src/backend/request-budget.ts",
    "shared-request-budget.ts": "src/shared/request-budget.ts",
}
HAND = HERE / "hand/budgetstate.rs"
BACKENDS = ("rust", "llvm")
MUTANTS = (
    ("inclusive_limit", "b.used.delegations + what.delegations > b.limits.delegations {",
     "b.used.delegations + what.delegations >= b.limits.delegations {"),
    ("wrong_counter", "what.checks > b.limits.checks { return ChargeVerdict::Refuse(Counter::Checks); }",
     "what.checks > b.limits.checks { return ChargeVerdict::Refuse(Counter::Reviews); }"),
    ("unlimited_charges", "if !b.unlimited {", "if b.unlimited {"),
    ("drop_retry", "retries: b.used.retries + what.retries", "retries: b.used.retries"),
    ("timer_at_limit", "if left <= 0 {", "if left < 0 {"),
    ("late_fire", "if state != BState::Open || unlimited { return FireStep::Ignore; }",
     "if state != BState::Open { return FireStep::Ignore; }"),
    ("shrink_limit", "if a >= b { return a; }", "if a <= b { return a; }"),
    ("text_299", "return span.units >= 1 && span.units <= 300;", "return span.units >= 1 && span.units < 300;"),
    ("schedule_carries", "if origin == Origin::Schedule { return UserStep::Replace; }",
     "if origin == Origin::Schedule { return UserStep::ReplaceAndCarry; }"),
    ("allow_six_verify", "if len(verify) > 5 {", "if len(verify) > 6 {"),
)


def run(cmd, env, *, payload=None, check=True, timeout=240):
    return subprocess.run([str(arg) for arg in cmd], cwd=HERE, env=env, input=payload,
                          text=True, capture_output=True, check=check, timeout=timeout)


def structure():
    pat = re.compile(r"^(?:pub )?(fn|struct|enum)\s+(\w+)", re.M)
    hand = pat.findall(HAND.read_text())
    port = pat.findall((HERE / "root.pruv").read_text())
    delta = sum(a != b for a, b in zip(hand, port)) + abs(len(hand) - len(port))
    print(f"structure: {len(hand)} hand, {len(port)} Pruv; {delta} differences")
    if delta:
        print("hand", hand, "\nPruv", port)
    return bool(delta)


def load_cases(args, env):
    lair = Path(env.get("LAIR_REPO", Path.home() / "Projects/lair"))
    sources = {}
    for key, file in LAIR_SOURCES.items():
        if args.lair_copy:
            source = args.lair_copy / file
            if not source.is_file():
                source = args.lair_copy / key
            text = source.read_text(encoding="utf-8")
        else:
            text = run(["git", "-C", lair, "show", f"{COMMIT}:{file}"], env).stdout
        sources[key] = text
    output = run(["node", HERE / "judge.mjs", args.seed, args.random], env,
                 payload=json.dumps(sources, ensure_ascii=False)).stdout
    return json.loads(output)


def compiler(env):
    candidates = (env.get("PRUVC_RS"), shutil.which("pruvc"), REPO / "pruvc-rs/target/fast-release/pruvc",
                  REPO / "pruvc-rs/target/release/pruvc")
    for executable in candidates:
        if executable and Path(executable).is_file():
            return executable
    raise RuntimeError("Set PRUVC_RS or build pruvc with cargo build --profile fast-release -p pruvc-rs")


def build(root, backend, out, env):
    out.mkdir()
    binding = out / "solution.rs"
    ir = out / "solution.ll"
    llvm = backend == "llvm"
    cmd = [compiler(env), root, "--manifest", root.with_name("pruv.json"), "--backend", backend,
           "--proof-cache", out.parent / "proof", "--module-cache", out.parent / "modules",
           "--emit", "ll" if llvm else "rs", "-o", ir if llvm else binding]
    if llvm:
        cmd += ["--rust-bindings", binding]
    result = run(cmd, env, check=False)
    if result.returncode:
        return None, result.stdout + result.stderr
    rustc = env.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    link = []
    if llvm:
        clang = env.get("CLANG", "clang")
        link = ["--cfg", "llvm", *llvm_lto.bench_link_args(clang, ir, REPO / "pruvc/runtime.c", rustc=rustc)]
    main = out / "main.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                    .replace("@SOL@", str(binding)).replace("@HAND@", str(HAND)), encoding="utf-8")
    exe = out / "runner"
    run([rustc, "--edition=2021", "-O", "-Awarnings", main, "-o", exe, *link], env)
    return exe, None


def compare(exe, cases, env):
    output = run([exe], env, payload="".join(case["input"] + "\n" for case in cases)).stdout.splitlines()
    if len(output) != len(cases):
        raise RuntimeError(f"Expected {len(cases)} output lines, got {len(output)}")
    differences = []
    for i, (case, line) in enumerate(zip(cases, output), 1):
        hand, port = line.split("|")
        for lane, actual in (("hand", hand), ("port", port)):
            if actual != case["expected"]:
                differences.append((i, case["label"], lane, case["expected"], actual))
    return differences


def mutants(cases, work, env):
    source = (HERE / "root.pruv").read_text()
    killed = 0
    for name, before, after in MUTANTS:
        if source.count(before) != 1:
            raise RuntimeError(f"Stale mutant {name}")
        folder = work / name
        folder.mkdir()
        shutil.copyfile(HERE / "pruv.json", folder / "pruv.json")
        root = folder / "root.pruv"
        root.write_text(source.replace(before, after))
        exe, error = build(root, "rust", folder / "rust", env)
        if error:
            diagnostics = [json.loads(line) for line in error.splitlines() if line.startswith("{")]
            proof_kill = any(d.get("stage") == "verify" and d.get("code") not in ("verify_unknown", "verify_resource_limit", "verify_timeout")
                             for d in diagnostics)
            killed += proof_kill
            print(f"{name}: {'killed by proof' if proof_kill else error.strip()}")
            continue
        diff = compare(exe, cases, env)
        if any(row[2] == "hand" for row in diff):
            raise RuntimeError("Hand Rust differs from the oracle")
        killed += bool(diff)
        print(f"{name}: killed by {len(diff)} cases" if diff else f"{name}: survived")
    print(f"mutants: {killed}/{len(MUTANTS)} killed")
    return killed != len(MUTANTS)


def perf(executables, rounds, env):
    darwin = platform.system() == "Darwin"
    # A fresh sampler has exactly one child, so its child high-water mark
    # belongs to this lane. On macOS time -l also needs a clockrate sysctl.
    darwin_sampler = (
        "import resource, subprocess, sys\n"
        "result = subprocess.run(sys.argv[1:])\n"
        "print('max RSS:', resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss, file=sys.stderr)\n"
        "sys.exit(result.returncode)\n"
    )
    lanes = [(executables["rust"], "hand", "hand"), *(
        (executables[b], "port", f"rs/{b}") for b in BACKENDS)]
    for round_no in range(rounds):
        offset = round_no % len(lanes)
        for exe, mode, name in lanes[offset:] + lanes[:offset]:
            timer = [sys.executable, "-c", darwin_sampler] if darwin else ["/usr/bin/time", "-v"]
            result = run([*timer, exe, mode], env, timeout=600)
            pattern = r"max RSS:\s*(\d+)" if darwin else r"Maximum resident set size \(kbytes\):\s*(\d+)"
            rss = re.search(pattern, result.stderr)
            if rss is None:
                raise RuntimeError("Missing max RSS: " + result.stderr)
            print(f"round {round_no + 1}, {name}, max RSS {rss[1]} {'bytes' if darwin else 'KiB'}")
            print(result.stdout, end="")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("cases", "mutants", "structure", "perf"), default="cases")
    parser.add_argument("--lair-copy", type=lambda p: Path(p).resolve())
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=300)
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1:
        parser.error("--random must be nonnegative and --rounds must be positive")
    if args.only == "structure":
        return structure()
    work = HERE / "work"
    work.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="bench-", dir=work) as folder:
        # llvm_lto also creates temporary compiler probes in the current Python process.
        tempfile.tempdir = folder
        env = dict(os.environ, TMPDIR=folder)
        cases = load_cases(args, env) if args.only != "perf" else []
        if args.only == "mutants":
            return mutants(cases, Path(folder), env)
        failed = False
        executables = {}
        for backend in BACKENDS:
            try:
                exe, error = build(HERE / "root.pruv", backend, Path(folder) / backend, env)
                if error:
                    raise RuntimeError(error)
                executables[backend] = exe
                if args.only == "cases":
                    diff = compare(exe, cases, env)
                    print(f"rs/{backend}: {len(cases)} cases, {len(diff)} differences")
                    for row in diff[:10]:
                        print("DIFF", repr(row)[:700])
                    failed |= bool(diff)
            except (subprocess.CalledProcessError, RuntimeError) as exc:
                report(exc)
                failed = True
        if args.only == "perf" and not failed:
            perf(executables, args.rounds, env)
        return failed


def report(exc):
    print(exc, file=sys.stderr)
    if isinstance(exc, subprocess.CalledProcessError):
        print(exc.stdout, exc.stderr, file=sys.stderr)


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (subprocess.CalledProcessError, RuntimeError, OSError) as exc:
        report(exc)
        raise SystemExit(1)

