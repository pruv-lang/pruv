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
    "budget-wiring.ts": "src/backend/budget-wiring.ts",
}
HAND = HERE / "hand/budgetwire.rs"
BACKENDS = ("rust", "llvm")
MUTANTS = (
    ("reverse_size", "size_rank(value) >= size_rank(size)", "size_rank(value) <= size_rank(size)"),
    ("allow_ai_size", "if ai_sent { return None; }", "if !ai_sent { return None; }"),
    ("ignore_preparation", "if !string_eq(vec_get::<Prep>(preps, j).session, me) &&", "if string_eq(vec_get::<Prep>(preps, j).session, me) &&"),
    ("follow_same_session", "if !same_session && followed", "if same_session && followed"),
    ("reuse_closed", "if value != BState::Closed { return RefPick::Explicit; }", "if value == BState::Closed { return RefPick::Explicit; }"),
    ("ignore_reopen_failure", "if state == BState::Closed && !reopened", "if state == BState::Closed && reopened"),
    ("gate_human", "if human || !has_ref", "if !human || !has_ref"),
    ("skip_segment_cut", "if !human && delegations != 0 && segment_over", "if !human && delegations != 0 && segment_over && !has_ref"),
    ("skip_carry_pending", "if item.state == QState::Pending { return Carry::Move; }", "if item.state == QState::Waiting { return Carry::Move; }"),
)


def run(cmd, env, *, payload=None, check=True, timeout=240):
    return subprocess.run([str(arg) for arg in cmd], cwd=HERE, env=env, input=payload,
                          text=True, capture_output=True, check=check, timeout=timeout)


def declarations(path):
    source = path.read_text(encoding="utf-8")
    pattern = re.compile(
        r"^(pub )?(?:(fn) (\w+)\(([^)]*)\) -> ([\w<>& ]+)"
        r"|(struct|enum) (\w+)\s*\{([^}]*)\})", re.M
    )
    def normalize(fields):
        fields = re.sub(r"\bpub\s+", "", fields)
        fields = re.sub(r"&\[(\w+)\]", r"Vec<\1>", fields)
        return re.sub(r"\s+|&", "", fields).rstrip(",")

    return [
        (bool(public), kind or data, name or type_name, normalize(fields or params or ""), normalize(result or ""))
        for public, kind, name, params, result, data, type_name, fields in pattern.findall(source)
    ]


def structure():
    hand = declarations(HAND)
    port = declarations(HERE / "root.pruv")
    delta = sum(a != b for a, b in zip(hand, port)) + abs(len(hand) - len(port))
    print(f"structure: {len(hand)} hand, {len(port)} Pruv; {delta} differences")
    if delta:
        from itertools import zip_longest
        for left, right in zip_longest(hand, port):
            if left != right:
                print("DIFF", left, right)
    return bool(delta)


def load_cases(args, env):
    lair = Path(env.get("LAIR_REPO", Path.home() / "Projects/lair"))
    sources = {}
    for key, file in LAIR_SOURCES.items():
        if args.lair_copy:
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
            for cell in ("is_quiet", "largest_size", "pick_ref", "delivery_hold", "charge_step"):
                result = run([*timer, exe, mode, cell], env, timeout=600)
                pattern = r"max RSS:\s*(\d+)" if darwin else r"Maximum resident set size \(kbytes\):\s*(\d+)"
                rss = re.search(pattern, result.stderr)
                if rss is None:
                    raise RuntimeError("Missing max RSS: " + result.stderr)
                print(f"round {round_no + 1}, {name}, {result.stdout.strip()}, "
                      f"max RSS {rss[1]} {'bytes' if darwin else 'KiB'}")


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

