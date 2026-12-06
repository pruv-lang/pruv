#!/usr/bin/env python3
"""Check both rs backends against the pinned Codex account probe."""
import argparse
import json
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto

COMMIT = "5f14b25b"
SOURCE = Path("src/backend/codex-account.ts")
CELLS = ("limited_code-M", "account_kind-tiny", "auth_rejection-tiny", "window_end-tiny")
MUTANTS = {
    "auth_ignores_http_status": (" || auth_token(k5, t5);", ";"),
    "text_loses_one_unit": ("if units + count > 200", "if units + count > 199"),
    "window_requires_over_100": (
        "if (percent_kind == 2 || (percent_kind == 1 && percent_floor >= 100))",
        "if (percent_kind == 2 || (percent_kind == 1 && percent_floor > 100))"),
}


def run(cmd, env, *, payload=None, check=True):
    cmd = list(map(str, cmd))
    result = subprocess.run(cmd, cwd=HERE, env=env, input=payload, text=True,
                            capture_output=True, timeout=600)
    if check and result.returncode:
        raise RuntimeError(f"{cmd[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def pinned_source(copy, work, env):
    if copy:
        return copy
    if (HERE / "_lair").is_dir():
        return HERE / "_lair"
    copy = work / "lair"
    target = copy / SOURCE
    target.parent.mkdir(parents=True)
    lair = env.get("LAIR_REPO", str(Path.home() / "Projects/lair"))
    target.write_text(run(["git", "-C", lair, "show", f"{COMMIT}:{SOURCE}"], env).stdout,
                      encoding="utf-8")
    return copy


def build(source, backend, out, env):
    out.mkdir()
    for name in ("pruv.json", "isotime.pruv"):
        shutil.copyfile(HERE / name, out / name)
    root = out / "root.pruv"
    root.write_text(source, encoding="utf-8")
    binding = out / "solution.rs"
    llvm = backend == "llvm"
    compiler = env.get("PRUVC_RS", REPO / "pruvc-rs/target/release/pruvc")
    cmd = [compiler, root, "--manifest", out / "pruv.json", "--backend", backend,
           "--proof-cache", out.parent / "proof", "--module-cache", out.parent / "modules",
           "--emit", "ll" if llvm else "rs", "-o", out / "solution.ll" if llvm else binding]
    if llvm:
        cmd += ["--rust-bindings", binding]
    built = run(cmd, env, check=False)
    if built.returncode:
        return None, built.stdout + built.stderr
    link = []
    if llvm:
        clang = env.get("CLANG", "clang")
        llvm_link = llvm_lto.bench_link_args(clang, out / "solution.ll", REPO / "pruvc/runtime.c")
        link = ["--cfg", "llvm", *llvm_link]
    main = out / "main.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                    .replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/codexprobe.rs")),
                    encoding="utf-8")
    exe = out / "runner"
    rustc = env.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    run([rustc, "--edition=2021", "-O", main, "-o", exe, *link], env)
    return exe, ""


def compare(exe, cases, env):
    output = run([exe], env, payload="".join(case["input"] + "\n" for case in cases)).stdout
    lines = output.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"Expected {len(cases)} output lines, got {len(lines)}")
    differences = []
    for case, line in zip(cases, lines):
        hand, pruv = line.split("|")
        for lane, actual in (("hand", hand), ("pruv", pruv)):
            if actual != case["expected"]:
                differences.append((case["label"], lane, case["expected"], actual))
    return differences


def killed_by_proof(error):
    for line in error.splitlines():
        try:
            diagnostic = json.loads(line)
        except ValueError:
            continue
        if isinstance(diagnostic, dict) and diagnostic.get("stage") == "verify":
            if diagnostic.get("code") in {"ensures", "postcondition_failed", "ensures_failed", "postcondition"}:
                return True
    return False


def mutants(source, backend, work, cases, env):
    killed = 0
    for name, (old, new) in MUTANTS.items():
        if source.count(old) != 1:
            raise RuntimeError(f"Expected a unique mutation site for {name}")
        exe, error = build(source.replace(old, new), backend, work / f"{backend}-{name}", env)
        if killed_by_proof(error):
            killed += 1
            print(f"rs/{backend} {name}: killed by verification", flush=True)
        elif error:
            print(f"rs/{backend} {name}: unverified mutant build\n{error}", flush=True)
        else:
            differences = compare(exe, cases, env)
            if any(lane == "hand" for _, lane, _, _ in differences):
                raise RuntimeError("Hand lane changed during mutation testing")
            killed += bool(differences)
            print(f"rs/{backend} {name}: killed by {len(differences)} cases" if differences else
                  f"rs/{backend} {name}: survived all judged cases", flush=True)
    return killed


def timed(exe, lane, cell, env):
    with subprocess.Popen([str(exe), "bench", lane, cell], cwd=HERE, env=env,
                          stdout=subprocess.PIPE, text=True) as child:
        output = child.stdout.read()
        _, status, usage = os.wait4(child.pid, 0)
        child.returncode = os.waitstatus_to_exitcode(status)
        if child.returncode:
            raise RuntimeError(f"{lane} {cell} exited {child.returncode}")
    ns, _, allocs, heap = output.split()
    rss = usage.ru_maxrss / 1024 if sys.platform == "darwin" else usage.ru_maxrss
    return float(ns), int(allocs), int(heap), rss


def bench(exe, backend, rounds, env):
    for cell in CELLS:
        samples = {"hand": [], "pruv": []}
        for index in range(rounds):
            for lane in ("hand", "pruv") if index % 2 == 0 else ("pruv", "hand"):
                samples[lane].append(timed(exe, lane, cell, env))
        hand, pruv = [[statistics.median(column) for column in zip(*samples[lane])]
                      for lane in ("hand", "pruv")]
        ratio = statistics.median(p[0] / h[0] for h, p in zip(samples["hand"], samples["pruv"]))
        print(f"rs/{backend} {cell}: ns hand/Pruv {hand[0]:.4f}/{pruv[0]:.4f}, time {ratio:.3f}x, "
              f"allocs {hand[1]:g}/{pruv[1]:g}, peak heap B {hand[2]:g}/{pruv[2]:g}, "
              f"max RSS KiB {hand[3]:g}/{pruv[3]:g}, RSS {pruv[3]/hand[3]:.3f}x", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=lambda v: Path(v).resolve())
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=400)
    parser.add_argument("--backend", choices=("rust", "llvm"), action="append")
    parser.add_argument("--bench", type=int, default=0, metavar="ROUNDS")
    args = parser.parse_args()
    if min(args.random, args.bench) < 0:
        parser.error("--random and --bench must be nonnegative")
    with tempfile.TemporaryDirectory(prefix=".codexprobe-", dir=HERE) as temp:
        work = Path(temp)
        # llvm_lto also invokes tools and allocates temporaries in this process.
        os.environ["TMPDIR"] = temp
        tempfile.tempdir = temp
        env = dict(os.environ)
        copy = pinned_source(args.lair_copy, work, env)
        judged = run([env.get("CODEX_NODE", "node"), "--disable-warning=ExperimentalWarning",
                      HERE / "judge.mjs", copy, args.seed, args.random], env)
        cases = json.loads(judged.stdout)
        print(f"judge: {len(cases)} cases; {judged.stderr.strip()}", flush=True)
        source = (HERE / "root.pruv").read_text(encoding="utf-8")
        failed = False
        for backend in dict.fromkeys(args.backend or ("rust", "llvm")):
            try:
                exe, error = build(source, backend, work / backend, env)
                if error:
                    raise RuntimeError(error)
                differences = compare(exe, cases, env)
                print(f"rs/{backend}: {len(cases)} cases per lane, "
                      f"{len(differences)} unexplained differences", flush=True)
                for diff in differences[:10]:
                    print(diff)
                failed |= bool(differences)
                if not differences:
                    killed = mutants(source, backend, work, cases, env)
                    print(f"rs/{backend}: {killed}/{len(MUTANTS)} mutants killed", flush=True)
                    failed |= killed != len(MUTANTS)
                    if args.bench:
                        bench(exe, backend, args.bench, env)
            except (OSError, RuntimeError, subprocess.TimeoutExpired) as error:
                print(f"rs/{backend}: {error}", file=sys.stderr, flush=True)
                failed = True
        return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
