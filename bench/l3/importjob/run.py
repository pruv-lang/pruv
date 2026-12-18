
#!/usr/bin/env python3
"""Check Lair import job decisions and run the local performance smoke cells."""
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

SOURCE = Path("src/desktop/browser/import/job.ts")
COMMIT = "5f14b25b"
BACKENDS = ("rust", "llvm")
CELLS = ("login_code-M", "skip_add-tiny", "progress_due-tiny")
MUTANTS = (
    ("drop_bad_otp_verdict", "if has_otp && !otp_ok { return 3; }",
     "if has_otp && !otp_ok { return 0; }"),
    ("ignore_single_skip", "if delta > 0 { return count + delta; }",
     "if delta > 1 { return count + delta; }"),
    ("progress_one_ms_early", "if elapsed >= 200 { return 0; }",
     "if elapsed >= 199 { return 0; }"),
    ("ignore_batch_bad_otp", "if code == 3 { bad_otp = bad_otp + 1; }",
     "if code == 2 { bad_otp = bad_otp + 1; }"),
)


def tool(name):
    return os.environ.get(name.upper()) or shutil.which(name) or Path.home() / ".cargo/bin" / name


def run(cmd, *, payload=None, check=True):
    result = subprocess.run(list(map(str, cmd)), cwd=HERE, input=payload, text=True,
                            capture_output=True, timeout=900)
    if check and result.returncode:
        raise RuntimeError(f"{cmd[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def pinned_copy(copy, work):
    if copy is not None:
        return copy.resolve()
    if (HERE / "_lair").is_dir():
        return HERE / "_lair"
    lair = os.environ.get("LAIR_REPO", Path.home() / "Projects/lair")
    target = work / "lair" / SOURCE
    target.parent.mkdir(parents=True)
    target.write_text(run(["git", "-C", lair, "show", f"{COMMIT}:{SOURCE}"]).stdout, encoding="utf-8")
    return work / "lair"


def compiler_path(work):
    override = os.environ.get("PRUVC_RS")
    if override:
        return Path(override).expanduser().resolve()
    compiler = REPO / "pruvc-rs/target/release/pruvc"
    if compiler.is_file():
        return compiler
    target = work / "target"
    run([tool("cargo"), "build", "--offline", "--release", "--manifest-path",
         REPO / "pruvc-rs/Cargo.toml", "--target-dir", target, "--bin", "pruvc"])
    return target / "release/pruvc"


def build(compiler, backend, source, out):
    out.mkdir()
    root = out / "root.pruv"
    root.write_text(source, encoding="utf-8")
    manifest = out / "pruv.json"
    shutil.copyfile(HERE / "pruv.json", manifest)
    bindings = out / "solution.rs"
    llvm = backend == "llvm"
    artifact = out / "solution.ll" if llvm else bindings
    command = [compiler, root, "--manifest", manifest, "--backend", backend,
               "--proof-cache", out.parent / "proof", "--module-cache", out.parent / "modules",
               "--emit", "ll" if llvm else "rs", "-o", artifact]
    if llvm:
        command += ["--rust-bindings", bindings]
    built = run(command, check=False)
    if built.returncode:
        return None, built.stdout + built.stderr
    link = []
    if llvm:
        clang = os.environ.get("CLANG", "clang")
        link = llvm_lto.bench_link_args(clang, out / "solution.ll", REPO / "pruvc/runtime.c")
    main = out / "main.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                    .replace("@SOL@", str(bindings)).replace("@HAND@", str(HERE / "hand/importjob.rs")),
                    encoding="utf-8")
    exe = out / "runner"
    run([tool("rustc"), "--edition=2021", "-O", main, "-o", exe, *link])
    return exe, ""


def compare(exe, cases):
    payload = "".join(case["input"] + "\n" for case in cases)
    lines = run([exe], payload=payload).stdout.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"expected {len(cases)} output lines, got {len(lines)}")
    differences = []
    for case, line in zip(cases, lines):
        for lane, actual in zip(("hand", "pruv"), line.split("|", 1)):
            if actual != case["expected"]:
                differences.append((case["label"], lane, case["expected"], actual))
        if "|" not in line:
            raise RuntimeError(f"missing lane separator: {line}")
    return differences


def proof_killed(error):
    for line in error.splitlines():
        try:
            diagnostic = json.loads(line)
        except ValueError:
            continue
        if (isinstance(diagnostic, dict) and diagnostic.get("stage") == "verify"
                and diagnostic.get("code") not in ("verify_unknown", "verify_resource_limit", "verify_timeout")):
            return True
    return False


def mutants(compiler, backend, source, work, cases):
    killed = 0
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise RuntimeError(f"stale mutant {name}")
        exe, error = build(compiler, backend, source.replace(old, new), work / f"{backend}-{name}")
        if exe is None:
            if not proof_killed(error):
                print(f"rs/{backend} {name}: unresolved build failure\n{error}", flush=True)
                continue
            reason = "killed by verification"
        else:
            diffs = compare(exe, cases)
            if any(lane == "hand" for _, lane, _, _ in diffs):
                raise RuntimeError("hand lane differs from the oracle in mutant run")
            reason = f"killed by {len(diffs)} oracle cases" if diffs else "survived: no case differed"
        killed += reason.startswith("killed")
        print(f"rs/{backend} {name}: {reason}", flush=True)
    return killed


def bench_sample(exe, lane, cell):
    with subprocess.Popen([exe, "bench", lane, cell], cwd=HERE, stdout=subprocess.PIPE, text=True) as child:
        line = child.stdout.read()
        _, status, usage = os.wait4(child.pid, 0)
        child.returncode = os.waitstatus_to_exitcode(status)
        if child.returncode:
            raise RuntimeError(f"bench {lane} {cell} exited {child.returncode}")
    ns, rss, allocs, heap = line.split()
    rss_kib = usage.ru_maxrss / 1024 if sys.platform == "darwin" else usage.ru_maxrss
    return float(ns), int(allocs), int(heap), int(rss) or rss_kib


def ratio(hand, pruv):
    if hand == 0:
        return "0/0" if pruv == 0 else "inf"
    return f"{pruv / hand:.5f}x"


def bench(exe, backend, rounds):
    for cell in CELLS:
        samples = {"hand": [], "pruv": []}
        for i in range(rounds):
            for lane in (("hand", "pruv") if i % 2 == 0 else ("pruv", "hand")):
                samples[lane].append(bench_sample(exe, lane, cell))
        hand, pruv = (list(map(statistics.median, zip(*samples[lane]))) for lane in ("hand", "pruv"))
        time = statistics.median(p[0] / h[0] for h, p in zip(samples["hand"], samples["pruv"]))
        print(f"rs/{backend} {cell}: ns {hand[0]:.5f}/{pruv[0]:.5f} ({time:.5f}x); "
              f"allocs {hand[1]:.0f}/{pruv[1]:.0f} ({ratio(hand[1], pruv[1])}); "
              f"heap bytes {hand[2]:.0f}/{pruv[2]:.0f} ({ratio(hand[2], pruv[2])}); "
              f"max RSS KiB {hand[3]:g}/{pruv[3]:g} ({ratio(hand[3], pruv[3])})", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=400)
    parser.add_argument("--backend", choices=BACKENDS)
    parser.add_argument("--bench", type=int, default=0, metavar="ROUNDS")
    args = parser.parse_args()
    if min(args.random, args.bench) < 0:
        parser.error("--random and --bench must be non-negative")

    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as temp:
        work = Path(temp)
        os.environ["TMPDIR"] = temp
        tempfile.tempdir = temp
        copy = pinned_copy(args.lair_copy, work)
        judged = run(["node", "--disable-warning=ExperimentalWarning", HERE / "judge.mjs",
                      copy, args.seed, args.random])
        cases = json.loads(judged.stdout)
        print(f"judge: {len(cases)} cases ({judged.stderr.strip()})", flush=True)
        compiler = compiler_path(work)
        source = (HERE / "root.pruv").read_text(encoding="utf-8")
        failed = False
        for backend in (args.backend,) if args.backend else BACKENDS:
            try:
                exe, error = build(compiler, backend, source, work / backend)
                if exe is None:
                    raise RuntimeError(error)
                diffs = compare(exe, cases)
                print(f"rs/{backend}: {len(cases)} cases per lane, {len(diffs)} unexplained differences",
                      flush=True)
                for diff in diffs[:10]:
                    print(repr(diff)[:1200])
                killed = mutants(compiler, backend, source, work, cases)
                print(f"rs/{backend}: {killed}/{len(MUTANTS)} mutants killed", flush=True)
                failed |= bool(diffs) or killed != len(MUTANTS)
                if args.bench and not diffs:
                    bench(exe, backend, args.bench)
            except (RuntimeError, OSError, subprocess.TimeoutExpired) as exc:
                print(f"rs/{backend}: {exc}", file=sys.stderr, flush=True)
                failed = True
        return int(failed)


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (RuntimeError, OSError, subprocess.TimeoutExpired) as exc:
        raise SystemExit(str(exc))
