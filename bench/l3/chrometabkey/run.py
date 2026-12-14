#!/usr/bin/env python3
"""Compare independent hand Rust and proof-checked Pruv with the pinned Lair oracle."""
import argparse
from collections import Counter
import difflib
import json
import os
from pathlib import Path
import re
import shutil
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto  # noqa: E402

CELLS = {"prefix": 5_000_000, "parse-hit": 2_000_000, "parse-bad-number": 2_000_000,
         "parse-unsafe": 2_000_000, "parse-whitespace": 2_000_000}


def normalize(code):
    return re.sub(r"\s+", "", code).split(";")


def rust_shape(source):
    source = re.sub(r"^\s*(?:ensures|invariant|decreases|&&)[^\n]*", "", source, flags=re.M)
    source = source.replace(" ! alloc", "").replace(": ref str", ": &str")
    source = re.sub(r": str\b", ": &str", source)
    source = source.replace("browser_id: String", "pub browser_id: String").replace("tab_id: i64,", "pub tab_id: i64,")
    source = re.sub(r"len\((\w+)\)", r"\1.len()", source)
    source = source.replace('eq_range(id, 0, "chrome:", 0, 7)', 'id.as_bytes()[0..7] == *b"chrome:"')
    source = re.sub(r"\btext\[(\w+)\]", r"text.as_bytes()[\1]", source)
    source = re.sub(r"subview\((\w+), ([^,]+), ([^)]+?)(\(\))?\)(?=;)", r"&\1[\2..\3\4]", source)
    return source.replace("str_parse_i64(decimal)", "decimal.parse::<i64>().ok()").replace(
        "string_from(browser)", "browser.to_owned()")

def structure():
    hand = (HERE / "hand" / f"{HERE.name}.rs").read_text()
    source = (HERE / "root.pruv").read_text()
    expected, actual = normalize(hand), normalize(rust_shape(source))
    if expected != actual:
        diff = "\n".join(difflib.unified_diff(expected, actual, fromfile="hand", tofile="Pruv"))
        raise RuntimeError("Hand/Pruv structure differs\n" + diff)
    print("structure: 0 differences", flush=True)


def run(command, env, payload=None, cwd=HERE):
    result = subprocess.run([str(arg) for arg in command], cwd=cwd, env=env, input=payload,
                            text=True, encoding="utf-8", capture_output=True, timeout=120)
    if result.returncode:
        raise RuntimeError(f"{command[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result.stdout


def build(backend, work, env):
    out = work / backend
    out.mkdir()
    shutil.copyfile(HERE / "harness.rs", out / "harness.rs")
    shutil.copytree(HERE / "hand", out / "hand")
    rustc = env.get("RUSTC", "rustc")
    flags = ["--cfg", "hand_only"]
    if backend != "hand":
        compiler = env.get("PRUVC_RS", REPO / "pruvc-rs/target/release/pruvc")
        for name in ("root.pruv", "pruv.json"):
            shutil.copyfile(HERE / name, out / name)
        is_llvm = backend == "llvm"
        cmd = [compiler, "root.pruv", "--manifest", "pruv.json", "--backend", backend,
               "--proof-cache", work / "proof", "--module-cache", work / "modules"]
        cmd += (["--emit", "ll", "-o", "solution.ll", "--rust-bindings", "solution.rs"] if is_llvm
                else ["--emit", "rs", "-o", "solution.rs"])
        run(cmd, env, cwd=out)
        flags = []
        if is_llvm:
            # The helper also reads the parent process's PRUVC_RS / PRUV_IR_TOOL.
            flags = llvm_lto.bench_link_args(env.get("CLANG", "clang"), out / "solution.ll",
                                            REPO / "pruvc/runtime.c", rustc=rustc, native=True)
    exe = out / "runner"
    run([rustc, "--edition=2021", "-O", "-C", "target-cpu=native", "harness.rs", "-o", exe, *flags],
        env, cwd=out)
    return exe


def compare(exe, lane, cases, env):
    inputs = "".join(case["input"] + "\n" for case in cases)
    lines = run([exe, lane], env, inputs).splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"{lane}: got {len(lines)} results for {len(cases)} cases")
    for case, got in zip(cases, lines):
        if case["expected"] != got:
            raise RuntimeError(f'{case["label"]}: expected {case["expected"]}, got {got}')


def sample(exe, lane, cell, iterations, env):
    with subprocess.Popen([str(exe), lane, cell, str(iterations)], env=env,
                          stdout=subprocess.PIPE, text=True) as child:
        output = child.stdout.read()
        _, status, usage = os.wait4(child.pid, 0)
        child.returncode = os.waitstatus_to_exitcode(status)
        if child.returncode:
            raise RuntimeError(f"{lane} {cell}: timing process exited {child.returncode}")
    ns, allocs, heap, rss, checksum = output.split()
    rss = int(rss) or (usage.ru_maxrss if sys.platform == "darwin" else usage.ru_maxrss * 1024)
    return (float(ns), int(allocs), int(heap), rss), checksum


def perf(exe, backend, rounds, env):
    for cell, iterations in CELLS.items():
        samples = {"hand": [], "pruv": []}
        checksums = set()
        for index in range(rounds):
            lanes = ("hand", "pruv") if index % 2 == 0 else ("pruv", "hand")
            for lane in lanes:
                metrics, checksum = sample(exe, lane, cell, iterations, env)
                samples[lane].append(metrics)
                checksums.add(checksum)
        if len(checksums) != 1:
            raise RuntimeError(f"{backend} {cell}: checksum mismatch")
        hand, pruv = [tuple(median(col) for col in zip(*samples[lane])) for lane in samples]
        pairs = ", ".join(f"{h:g}/{p:g} {unit}" for h, p, unit in zip(
            hand, pruv, ("ns/call", "allocs/call", "peak heap bytes", "max RSS bytes")))
        ratios = ", ".join(f"{p / h:.3f}" if h else ("1.000" if not p else "inf")
                           for h, p in zip(hand, pruv))
        print(f"rs/{backend} {cell}: {pairs} hand/Pruv, ratios {ratios}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--only", choices=("judge", "cases", "mutants", "perf"))
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=20_000)
    parser.add_argument("--rounds", type=int, default=5)
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 5:
        parser.error("--random >= 0 and --rounds >= 5 required")
    structure()
    with TemporaryDirectory(prefix="aewx_" + HERE.name + "_", dir="/tmp") as temp:
        work = Path(temp)
        env = dict(os.environ, TMPDIR=temp, XDG_CACHE_HOME=str(work / "cache"),
                   AEWX_MUTANTS="1" if args.only in (None, "mutants") else "0")
        if args.only != "perf":
            data = json.loads(run(["node", HERE / "judge.mjs",
                                   args.lair_copy.resolve() if args.lair_copy else "",
                                   args.seed, args.random], env))
            cases = data["cases"]
            counts = Counter(case["label"].split("-")[1] if case["label"].startswith("seed-")
                             else "fixed" for case in cases)
            print(f'oracle: {len(cases)} comparisons {dict(counts)}, exclusions {data["excluded"]}')
            for name, witness in data["mutants"]:
                print(f"oracle mutant killed: {name} ({witness})")
            if args.only in ("judge", "mutants"):
                return
        for backend in ("hand", "rust", "llvm"):
            if args.only == "perf" and backend == "hand":
                continue
            exe = build(backend, work, env)
            if args.only == "perf":
                perf(exe, backend, args.rounds, env)
            else:
                compare(exe, "hand" if backend == "hand" else "pruv", cases, env)
                print(f"{backend}: {len(cases)} comparisons, 0 differences, "
                      f'{len(data["excluded"])} exclusions', flush=True)


if __name__ == "__main__":
    main()
