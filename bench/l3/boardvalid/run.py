#!/usr/bin/env python3
"""Compare hand Rust and verified Pruv with the Lair 5f14b25b oracle."""
import argparse
import json
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto  # noqa: E402

COMMIT = "5f14b25b"
SOURCES = ("src/backend/boards.ts", "src/shared/contracts.ts")
CELLS = ("card_ids_dedup-L", "name_clean-M", "png_width-tiny", "uuid_ok-tiny")
MUTANTS = {
    "png_accepts_32": ("return len(head) >= 33", "return len(head) >= 32"),
    "name_cap_59": ("points < 60", "points < 59"),
    "cards_cap_499": ("while count < 500", "while count < 499"),
}


def run(command, env, *, payload=None, check=True):
    result = subprocess.run(list(map(str, command)), cwd=HERE, env=env, text=True,
                            input=payload, capture_output=True, timeout=900)
    if check and result.returncode:
        raise RuntimeError(f"{command[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def tool(name):
    return shutil.which(name) or Path.home() / ".cargo/bin" / name


def pinned_copy(path, scratch, env):
    local = HERE / "_lair"
    if path is not None or local.is_dir():
        return path or local
    copy = scratch / "lair"
    lair = env.get("LAIR_REPO", str(Path.home() / "Projects/lair"))
    for source in SOURCES:
        target = copy / source
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(run(["git", "-C", lair, "show", f"{COMMIT}:{source}"], env).stdout,
                          encoding="utf-8")
    return copy


def build(compiler, backend, source, out, env, *, verify=True):
    out.mkdir()
    root = out / "root.pruv"
    root.write_text(source, encoding="utf-8")
    manifest = out / "pruv.json"
    shutil.copyfile(HERE / "pruv.json", manifest)
    binding = out / "solution.rs"
    llvm = backend == "llvm"
    artifact = out / "solution.ll" if llvm else binding
    command = [compiler, root, "--manifest", manifest, "--backend", backend,
               "--proof-cache", out.parent / "proof", "--module-cache", out.parent / "modules",
               "-o", artifact]
    if llvm:
        command += ["--rust-bindings", binding]
    if not verify:
        command.append("--no-verify")
    result = run(command, env, check=False)
    if result.returncode:
        diagnostic = result.stdout + result.stderr
        messages = []
        for line in diagnostic.splitlines():
            try:
                messages.append(json.loads(line))
            except json.JSONDecodeError:
                pass
        if messages and all(isinstance(m, dict) and m.get("stage") == "verify" for m in messages):
            return None, diagnostic, messages
        raise RuntimeError(diagnostic)
    link = []
    if llvm:
        clang = env.get("CLANG") or shutil.which("clang") or "clang"
        link = ["--cfg", "pruv_llvm", *llvm_lto.bench_link_args(clang, out / "solution.ll", REPO / "pruvc/runtime.c")]
    main = out / "main.rs"
    harness = (HERE / "harness.rs").read_text(encoding="utf-8")
    main.write_text(harness.replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/boardvalid.rs")),
                    encoding="utf-8")
    exe = out / "runner"
    rustc = env.get("RUSTC") or tool("rustc")
    run([rustc, "--edition=2021", "-O", main, "-o", exe, *link], env)
    return exe, "", []


def compare(exe, cases, env):
    payload = "".join(case["input"] + "\n" for case in cases)
    lines = run([exe], env, payload=payload).stdout.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"Expected {len(cases)} lines, got {len(lines)}")
    differences = []
    for case, line in zip(cases, lines):
        hand, pruv = line.split("|")
        for lane, actual in (("hand", hand), ("pruv", pruv)):
            if actual != case["expected"]:
                differences.append((lane, case["label"], case["expected"], actual))
    return differences


def timed(exe, lane, cell, env):
    with subprocess.Popen([str(exe), "bench", lane, cell], cwd=HERE, env=env,
                          stdout=subprocess.PIPE, text=True) as child:
        output = child.stdout.read()
        _, status, usage = os.wait4(child.pid, 0)
        child.returncode = os.waitstatus_to_exitcode(status)
    if child.returncode:
        raise RuntimeError(f"{cell}/{lane} exited {child.returncode}")
    ns, kib, count, peak = output.split()
    rss = usage.ru_maxrss // 1024 if sys.platform == "darwin" else usage.ru_maxrss
    return float(ns), int(count), int(peak), int(kib) or rss


def ratio(pruv, hand):
    if hand:
        return f"{pruv / hand:.3f}x"
    return "0/0" if not pruv else f"{pruv:g}/0"


def bench(exe, backend, rounds, env):
    median = statistics.median
    for cell in CELLS:
        samples = {"hand": [], "pruv": []}
        for i in range(rounds):
            for lane in (("hand", "pruv") if i % 2 == 0 else ("pruv", "hand")):
                samples[lane].append(timed(exe, lane, cell, env))
        hand, pruv = (tuple(map(median, zip(*samples[lane]))) for lane in ("hand", "pruv"))
        time = median(p[0] / h[0] for h, p in zip(samples["hand"], samples["pruv"]))
        print(f"rs/{backend} {cell}: hand {hand[0]:.3f} ns, Pruv {pruv[0]:.3f} ns, time {time:.3f}x; "
              f"allocs {hand[1]:.0f}/{pruv[1]:.0f} ({ratio(pruv[1], hand[1])}); "
              f"peak heap {hand[2]:g}/{pruv[2]:g} B ({ratio(pruv[2], hand[2])}); "
              f"max RSS {hand[3]:g}/{pruv[3]:g} KiB ({ratio(pruv[3], hand[3])})", flush=True)


def mutants(compiler, backend, source, cases, work, env):
    killed = 0
    for name, (old, new) in MUTANTS.items():
        if source.count(old) != 1:
            raise RuntimeError(f"Stale mutation site: {name}")
        mutated = source.replace(old, new)
        out = work / f"{backend}-{name}"
        exe, _, messages = build(compiler, backend, mutated, out, env)
        if exe is None:
            if any(message.get("code") not in ("verify_unknown", "verify_resource_limit", "verify_timeout") for message in messages):
                killed += 1
                print(f"rs/{backend} {name}: killed by proof", flush=True)
                continue
            exe, _, _ = build(compiler, backend, mutated, work / f"{out.name}-nv", env, verify=False)
        differences = compare(exe, cases, env)
        hits = [diff for diff in differences if diff[0] == "pruv"]
        killed += bool(hits)
        print(f"rs/{backend} {name}: " +
              (f"killed by {len(hits)} cases (first {hits[0][1]})" if hits else
               "survived: verification and generated cases did not distinguish the change"), flush=True)
    return killed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=lambda value: Path(value).resolve())
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=400)
    parser.add_argument("--backend", choices=("rust", "llvm"), action="append")
    parser.add_argument("--bench", type=int, default=0, metavar="ROUNDS")
    args = parser.parse_args()
    if min(args.random, args.bench) < 0:
        parser.error("--random and --bench must be nonnegative")

    with tempfile.TemporaryDirectory(prefix=".boardvalid-", dir=HERE) as directory:
        work = Path(directory)
        # The shared LLVM linker helper starts its own subprocesses.
        os.environ["TMPDIR"] = directory
        tempfile.tempdir = directory
        env = os.environ.copy()
        copy = pinned_copy(args.lair_copy, work, env)
        judged = run(["node", "--disable-warning=ExperimentalWarning", HERE / "judge.mjs",
                      copy, args.seed, args.random], env)
        cases = json.loads(judged.stdout)
        print(f"judge: {len(cases)} cases; {judged.stderr.strip()}", flush=True)
        compiler = Path(env.get("PRUVC_RS", REPO / "pruvc-rs/target/release/pruvc")).expanduser().resolve()
        if not compiler.is_file():
            target = work / "target"
            run([tool("cargo"), "build", "--offline", "--release", "--locked",
                 "--manifest-path", REPO / "pruvc-rs/Cargo.toml", "--target-dir", target, "--bin", "pruvc"], env)
            compiler = target / "release/pruvc"

        source = (HERE / "root.pruv").read_text(encoding="utf-8")
        failed = False
        for backend in dict.fromkeys(args.backend or ("rust", "llvm")):
            try:
                exe, error, _ = build(compiler, backend, source, work / backend, env)
                if exe is None:
                    raise RuntimeError(error)
                differences = compare(exe, cases, env)
                for diff in differences[:10]:
                    print(diff, flush=True)
                killed = mutants(compiler, backend, source, cases, work, env)
                print(f"rs/{backend}: {len(cases)} cases per lane, {len(differences)} unexplained differences, "
                      f"{killed}/{len(MUTANTS)} mutants killed", flush=True)
                failed |= bool(differences) or killed != len(MUTANTS)
                if args.bench and not differences:
                    bench(exe, backend, args.bench, env)
            except RuntimeError as error:
                print(f"rs/{backend} failed: {error}", file=sys.stderr, flush=True)
                failed = True
        return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
