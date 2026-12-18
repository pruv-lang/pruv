#!/usr/bin/env python3
"""Verify the reap/start bundle and compare it with the pinned Lair oracle."""
import argparse
import json
import os
from pathlib import Path
import platform
import re
import shutil
from statistics import median
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
WORK = HERE / ".scratch"
DEFAULT_LAIR = REPO / "work/lmapqpqqqr/lair"
BACKENDS = ("rust", "llvm")
CELLS = ("stat-M", "body-L", "reap-tiny", "ladder-tiny")
MUTANTS = (
    ("reject_negative_unbound", "b[i] == 45", "b[i] == 43"),
    ("accept_nondigit_windows", "(windows && !digits(b, start, end))", "(!windows && !digits(b, start, end))"),
    ("require_no_error_for_i18n", "include_i18n: has_id && has_error && truthy_i18n", "include_i18n: has_id && !has_error && truthy_i18n"),
    ("shorten_reap_wait", "reap_wait: if kill { 3000 }", "reap_wait: if kill { 2000 }"),
)
sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto


def run(cmd, env, *, payload=None, check=True, timeout=240, cwd=HERE):
    return subprocess.run(list(map(str, cmd)), cwd=cwd, env=env, input=payload,
                          text=True, capture_output=True, check=check, timeout=timeout)


def compiler(env):
    if "PRUVC_RS" in env:
        return Path(env["PRUVC_RS"]).resolve()
    default = REPO / "pruvc-rs/target/release/pruvc"
    if default.is_file():
        return default
    local = WORK / "target/release/pruvc"
    if not local.is_file():
        cargo = shutil.which("cargo") or Path.home() / ".cargo/bin/cargo"
        print("Building pruvc in bench scratch", flush=True)
        run([cargo, "build", "--release", "--locked", "--bin", "pruvc"],
            dict(env, CARGO_TARGET_DIR=str(WORK / "target")),
            cwd=REPO / "pruvc-rs", timeout=1200)
    return local


def build(root, backend, out, env, pruvc):
    out.mkdir()
    binding = out / "solution.rs"
    llvm = backend == "llvm"
    cmd = [pruvc, root, "--manifest", root.with_name("pruv.json"), "--backend", backend,
           "--proof-cache", out.parent / "proof", "--module-cache", out.parent / "modules",
           "--emit", "ll" if llvm else "rs", "-o", out / "solution.ll" if llvm else binding]
    if llvm:
        cmd += ["--rust-bindings", binding]
    verification = run(cmd, env, check=False)
    if verification.returncode:
        return None, verification.stdout + verification.stderr

    rustc = env.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    link = []
    if llvm:
        # The helper's probes inherit the current process environment.
        clang = env.get("CLANG", "clang")
        print(f"LLVM link plan: {llvm_lto.plan(str(rustc), clang)}", flush=True)
        link = ["--cfg", "llvm", *llvm_lto.bench_link_args(
            clang, out / "solution.ll", REPO / "pruvc/runtime.c", rustc=str(rustc))]
    main = out / "main.rs"
    main.write_text((HERE / "harness.rs").read_text().replace("@SOL@", str(binding))
                    .replace("@HAND@", str(HERE / "hand/reapstart.rs")))
    exe = out / "runner"
    run([rustc, "--edition=2021", "-O", main, "-o", exe, *link], env)
    return exe, None


def compare(exe, cases, env):
    lines = run([exe], env, payload="".join(case["input"] + "\n" for case in cases)).stdout.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"Expected {len(cases)} output lines, got {len(lines)}")
    differences = {"hand": [], "pruv": []}
    for case, line in zip(cases, lines):
        expected = " ".join(case["expected"])
        hand, pruv = line.split("|")
        for lane, actual in zip(differences, (hand, pruv)):
            if actual != expected:
                differences[lane].append((case["input"], expected, actual))
    return differences


def proof_rejected(diagnostics):
    for line in diagnostics.splitlines():
        try:
            data = json.loads(line)
        except ValueError:
            continue
        if isinstance(data, dict) and data.get("stage") == "verify" and data.get("code") not in ("verify_unknown", "verify_resource_limit", "verify_timeout"):
            return True
    return False


def mutants(cases, scratch, env, pruvc):
    source = (HERE / "root.pruv").read_text()
    killed = 0
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise RuntimeError(f"Stale mutant {name}")
        directory = scratch / name
        directory.mkdir()
        shutil.copyfile(HERE / "pruv.json", directory / "pruv.json")
        root = directory / "root.pruv"
        root.write_text(source.replace(old, new))
        exe, error = build(root, "rust", directory / "rust", env, pruvc)
        if error:
            if not proof_rejected(error):
                raise RuntimeError(error)
            print(f"{name}: killed by verification")
            killed += 1
        else:
            differences = compare(exe, cases, env)
            if differences["hand"]:
                raise RuntimeError(f"Hand Rust differs from oracle: {differences['hand'][0]}")
            count = len(differences["pruv"])
            print(f"{name}: killed by {count} cases" if count else f"{name}: survived")
            killed += bool(count)
    print(f"{killed}/{len(MUTANTS)} mutants killed")
    return killed < 3


def measure(exe, lane, cell, env):
    if platform.system() == "Darwin":
        # A fresh sampler has exactly one child. Darwin reports ru_maxrss in bytes.
        sampler = """import resource, subprocess, sys
subprocess.run(sys.argv[1:], check=True)
print(resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss)
"""
        result = run([sys.executable, "-c", sampler, exe, lane, cell], env)
        nanos, rss_bytes = map(int, result.stdout.splitlines())
        return nanos / 1e6, rss_bytes / 1024
    result = run(["/usr/bin/time", "-v", exe, lane, cell], env)
    match = re.search(r"Maximum resident set size \(kbytes\):\s*(\d+)", result.stderr)
    if match is None:
        raise RuntimeError(f"Missing max RSS from time: {result.stderr}")
    return int(result.stdout.strip()) / 1e6, int(match[1])


def smoke(exe, backend, rounds, env):
    for cell in CELLS:
        samples = {lane: [] for lane in ("hand", "pruv")}
        for i in range(rounds):
            for lane in (("hand", "pruv") if i % 2 == 0 else ("pruv", "hand")):
                samples[lane].append(measure(exe, lane, cell, env))
        (ht, hm), (pt, pm) = [tuple(map(median, zip(*samples[lane]))) for lane in samples]
        rss_ratio = f"{pm / hm:.6f}x" if hm else "unavailable"
        print(f"rs/{backend} {cell}: {ht:.4f}/{pt:.4f} ms ({pt / ht:.6f}x), "
              f"{hm:g}/{pm:g} KiB ({rss_ratio}) [hand/Pruv]", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("cases", "mutants", "perf"), default="cases")
    parser.add_argument("--lair-copy", type=Path, default=DEFAULT_LAIR)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=500)
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("--rounds must be positive and --random nonnegative")

    WORK.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=WORK) as temp:
        scratch = Path(temp)
        os.environ["TMPDIR"] = temp
        tempfile.tempdir = temp
        env = dict(os.environ, LC_ALL="C")
        pruvc = compiler(env)
        if args.only != "perf":
            cases = json.loads(run(["node", HERE / "judge.mjs", args.lair_copy.resolve(),
                                    args.seed, args.random], env).stdout)
            if args.only == "mutants":
                return mutants(cases, scratch, env, pruvc)

        failed = False
        for backend in BACKENDS:
            try:
                exe, error = build(HERE / "root.pruv", backend, scratch / backend, env, pruvc)
                if error:
                    print(error, end="")
                    failed = True
                elif args.only == "perf":
                    smoke(exe, backend, args.rounds, env)
                else:
                    differences = compare(exe, cases, env)
                    count = sum(map(len, differences.values()))
                    print(f"rs/{backend}: {len(cases)} cases, {count} unexplained differences")
                    for lane, entries in differences.items():
                        for entry in entries[:8]:
                            print(lane, repr(entry)[:1000])
                    failed |= bool(count)
            except (RuntimeError, subprocess.CalledProcessError) as exc:
                report(exc)
                failed = True
        return failed


def report(exc):
    print(exc, file=sys.stderr)
    if isinstance(exc, subprocess.CalledProcessError):
        print(exc.stdout, exc.stderr, file=sys.stderr)


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (RuntimeError, subprocess.CalledProcessError) as exc:
        report(exc)
        raise SystemExit(1)
