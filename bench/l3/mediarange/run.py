#!/usr/bin/env python3
"""Check the media port against the pinned Lair source."""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
LAIR_SOURCE = Path("src/desktop/media.ts")
COMMIT = "8bd72631"
MUTANTS = {
    "suffix_clamp": ("if i64(last) > size { 0 }", "if i64(last) > size { 1 }"),
    "end_min": ("end = i64(last);", "end = i64(last) - 1;"),
    "start_bound": ("if start >= size ||", "if start >= size - 1 ||"),
    "aac_mask": ("sync & 246", "sync & 254"),
    "webm_bound": ("while at <= usize(len(bytes)) - 4", "while at < usize(len(bytes)) - 4"),
    "qt_brand": ("matches4(bytes, 8, 113, 116, 32, 32)", "matches4(bytes, 8, 113, 116, 32, 33)"),
}


def run(args, env, payload=None, check=True):
    result = subprocess.run(list(map(str, args)), cwd=HERE, env=env, input=payload,
                            text=True, encoding="utf-8", capture_output=True, timeout=180)
    if check and result.returncode:
        raise RuntimeError(f"{args[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def compiler_path(env):
    if env.get("PRUVC_RS"):
        return Path(env["PRUVC_RS"]).resolve()
    for target in (REPO / "pruvc-rs/target", REPO / "target"):
        candidate = target / "release/pruvc"
        if candidate.is_file():
            return candidate
    raise RuntimeError("Set PRUVC_RS to a prebuilt pruvc binary.")


def link(out, env, *flags):
    shutil.copyfile(HERE / "harness.rs", out / "harness.rs")
    shutil.copytree(HERE / "hand", out / "hand")
    rustc = env.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    exe = out / "runner"
    run([rustc, "--edition=2021", "-O", out / "harness.rs", "-o", exe, *flags], env)
    return exe


def build(compiler, backend, source, out, env):
    out.mkdir()
    root, binding, ir = (out / name for name in ("root.pruv", "solution.rs", "solution.ll"))
    root.write_text(source, encoding="utf-8")
    manifest = out / "pruv.json"
    shutil.copyfile(HERE / "pruv.json", manifest)
    llvm = backend == "llvm"
    command = [compiler, root, "--manifest", manifest, "--backend", backend,
               "--proof-cache", out.parent / "proof", "--module-cache", out.parent / "modules",
               "--emit", "ll" if llvm else "rs", "-o", ir if llvm else binding]
    if llvm:
        command += ["--rust-bindings", binding]
    result = run(command, env, check=False)
    if result.returncode:
        return None, result.stdout + result.stderr
    flags = []
    if llvm:
        clang = env.get("CLANG") or shutil.which("clang")
        if not clang:
            raise RuntimeError("clang not found")
        generated, runtime = out / "generated.o", out.parent / "runtime.o"
        run([clang, "-O2", "-Wno-override-module", "-c", ir, "-o", generated], env)
        if not runtime.exists():
            run([clang, "-O2", "-std=c11", "-DPRUV_RUST_ALLOCATOR", "-c",
                 REPO / "pruvc/runtime.c", "-o", runtime], env)
        flags = ["--cfg", "pruv_llvm", "-C", f"link-arg={generated}", "-C", f"link-arg={runtime}"]
    return link(out, env, *flags), ""


def load_cases(args, work, env):
    copy = work / "lair"
    path = copy / LAIR_SOURCE
    path.parent.mkdir(parents=True)
    if args.lair_copy:
        shutil.copyfile(args.lair_copy / LAIR_SOURCE, path)
    else:
        repo = env.get("LAIR_REPO", str(Path.home() / "Projects/lair"))
        path.write_text(run(["git", "-C", repo, "show", f"{COMMIT}:{LAIR_SOURCE}"], env).stdout,
                        encoding="utf-8")
    return json.loads(run(["node", HERE / "judge.mjs", copy, args.seed, args.random], env).stdout)


def compare(exe, lane, cases, env):
    lines = run([exe, lane], env, "".join(case["input"] + "\n" for case in cases)).stdout.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"{lane}: result line count {len(lines)} / {len(cases)}")
    return [(i, case["input"][:120], case["expected"], actual)
            for i, (case, actual) in enumerate(zip(cases, lines)) if case["expected"] != actual]


def report(exe, lane, label, cases, env):
    diffs = compare(exe, lane, cases, env)
    kd = dict(Counter(case["kd"] for case in cases if case["kd"]))
    print(f"{label}: {len(cases)} cases, unexplained differences {len(diffs)}, KD {kd}", flush=True)
    for diff in diffs[:10]:
        print(diff, flush=True)
    return bool(diffs)


def proof_failure(error):
    if not error.strip():
        return False
    try:
        return all(json.loads(line).get("stage") == "verify" for line in error.splitlines() if line.strip())
    except (ValueError, AttributeError):
        return False


def mutations(compiler, backend, source, work, cases, env):
    killed = 0
    for name, (old, new) in MUTANTS.items():
        if source.count(old) != 1:
            raise RuntimeError(f"mutant site is not unique: {name}")
        exe, error = build(compiler, backend, source.replace(old, new, 1),
                           work / f"{backend}-{name}", env)
        if exe:
            outcome = "oracle" if compare(exe, "pruv", cases, env) else "survived"
        elif proof_failure(error):
            outcome = "proof"
        else:
            outcome = "build error"
            print(error.rstrip(), flush=True)
        killed += outcome in ("oracle", "proof")
        print(f"rs/{backend} {name}: {outcome}", flush=True)
    print(f"rs/{backend}: {killed}/{len(MUTANTS)} mutants killed", flush=True)
    return killed != len(MUTANTS)


def perf_cells():
    yield "byte_range M", f"range 1 4194304 {b'  bytes=1048576-2097151  '.hex()}", 100000
    yield "byte_range suffix", f"range 1 4194304 {b'bytes=-1048576'.hex()}", 100000
    audio = bytes.fromhex("fff9") + bytes(62)
    video = b"0000ftypqt  " + bytes(52)
    large = bytes.fromhex("1a45dfa3") + bytes(4096 - 8) + b"webm"
    yield "container_type M audio", f"container 1 {audio.hex()}", 100000
    yield "container_type M video", f"container 0 {video.hex()}", 100000
    yield "container_type L", f"container 0 {large.hex()}", 10000


def measure(exe, label, rounds, env, paired=True):
    for cell, payload, repeats in perf_cells():
        samples = {"hand": [], "pruv": []}
        checksum = None
        for i in range(rounds):
            order = ("hand", "pruv") if i % 2 == 0 else ("pruv", "hand")
            for lane in order if paired else ("hand",):
                result = run([exe, lane, repeats], env, payload + "\n")
                value = int(result.stdout)
                if checksum is not None and value != checksum:
                    raise RuntimeError(f"{label} {cell} {lane}: checksum {value} != {checksum}")
                checksum = value
                samples[lane].append(float(result.stderr))
        hand = statistics.median(samples["hand"])
        summary = f"{label} {cell}: hand {hand:.1f} ns"
        if paired:
            pruv = statistics.median(samples["pruv"])
            summary += f", Pruv {pruv:.1f} ns, ratio {pruv / hand:.3f}"
        print(f"{summary}, checksum {checksum}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("hand", "cases", "mutants", "perf"))
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=100)
    parser.add_argument("--smoke", action="store_true")
    parser.add_argument("--rounds", type=int, default=4)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("--rounds >= 1, --random >= 0")
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as tmp:
        work = Path(tmp)
        env = dict(os.environ, TMPDIR=str(work))
        cases = [] if args.only == "perf" else load_cases(args, work, env)
        failed = False
        if cases:
            hand_dir = work / "hand-only"
            hand_dir.mkdir()
            hand = link(hand_dir, env, "--cfg", "hand_only")
            failed = report(hand, "hand", "hand", cases, env)
        if args.only == "hand":
            if args.smoke:
                measure(hand, "hand", args.rounds, env, paired=False)
            return int(failed)
        compiler = compiler_path(env)
        source = (HERE / "root.pruv").read_text(encoding="utf-8")
        for backend in ("rust", "llvm"):
            label = f"rs/{backend}"
            exe, error = build(compiler, backend, source, work / backend, env)
            if not exe:
                print(f"{label}: base compilation failed\n{error.rstrip()}", flush=True)
                failed = True
                continue
            if cases:
                different = report(exe, "pruv", label, cases, env)
                failed |= different
                if args.only in (None, "mutants") and not different:
                    failed |= mutations(compiler, backend, source, work, cases, env)
            if args.only == "perf" or args.smoke:
                measure(exe, label, args.rounds, env)
        return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
