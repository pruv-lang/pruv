#!/usr/bin/env python3
"""Compare independent hand Rust and proof-checked Pruv with the pinned Lair oracle."""
import argparse
import difflib
import json
import math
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

CELLS = ("dark-near", "light-near", "dark-knee", "light-knee")


def structure():
    hand = (HERE / "hand/srgbcontrast.rs").read_text()
    port = (HERE / "root.pruv").read_text()

    # Remove proofs and normalize the corresponding borrow, cast and float syntax.
    port = re.sub(r"(?m)^  (?:requires|ensures) .*\n", "", port)
    port = port.replace("let bytes: ref [u8] = str_bytes(hex);", "let bytes = hex.as_bytes();")
    port = re.sub(r"let (\w+): (?:ref str|f64|\[f64; 3\]) =", r"let \1 =", port)
    port = port.replace(": str", ": &str")
    hand = re.sub(r"bytes\[(\d)\] as i64", r"bytes[\1]", hand)
    hand = hand.replace("[channel as usize]", "[channel]")
    hand = re.sub(r"(?m)^        \((16 \* .*?)\) as f64,?$", r"        f64(\1)", hand)
    hand = hand.replace("((value + 0.055) / 1.055).powf(2.4)", "f64_pow((value + 0.055) / 1.055, 2.4)")
    hand = hand.replace("x.max(y)", "f64_max(x, y)").replace("x.min(y)", "f64_min(x, y)")
    hand = hand.replace("bg_ratio.min(raised_ratio).min(tint_ratio)",
                        "f64_min(f64_min(bg_ratio, raised_ratio), tint_ratio)")
    hand = hand.replace('least.min(ratio(to_rgb("#0d1117"), color))',
                        'f64_min(least, ratio(to_rgb("#0d1117"), color))')

    def normalized_lines(source):
        lines = (re.sub(r"\s+", "", line) for line in source.splitlines())
        return [line.removesuffix(",") for line in lines if line]

    expected, actual = normalized_lines(hand), normalized_lines(port.replace("\n{", " {"))
    if expected != actual:
        delta = "\n".join(difflib.unified_diff(expected, actual, fromfile="hand", tofile="Pruv"))
        raise RuntimeError("Hand/Pruv structure differs\n" + delta)
    print("structure: 0 differences across 11 functions (including four judge adapters)", flush=True)


def run(command, env, payload=None, cwd=HERE):
    result = subprocess.run([str(arg) for arg in command], cwd=cwd, env=env, input=payload,
                            text=True, encoding="utf-8", capture_output=True, timeout=120)
    if result.returncode:
        raise RuntimeError(f"{command[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result.stdout


def build(backend, work, env, mutant=None):
    out = work / (mutant[0] if mutant else backend)
    out.mkdir()
    shutil.copyfile(HERE / "harness.rs", out / "harness.rs")
    shutil.copytree(HERE / "hand", out / "hand")
    rustc = env.get("RUSTC", "rustc")
    flags = ["--cfg", "hand_only"]
    if backend != "hand":
        compiler = env.get("PRUVC_RS", REPO / "pruvc-rs/target/release/pruvc")
        for name in ("root.pruv", "pruv.json"):
            shutil.copyfile(HERE / name, out / name)
        if mutant:
            (out / "root.pruv").write_text(mutant[1])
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
        if not agrees(case, got):
            raise RuntimeError(f'{case["label"]}: expected {case["expected"]}, got {got}')


def agrees(case, got):
    fields = got.split()
    score, *decision = case["expected"]
    actual = float(fields[0])
    return (math.isfinite(actual) and abs(score - actual) <= 1e-12
            and decision == [int(field) for field in fields[1:]])


def test_mutants(work, env, data):
    source = (HERE / "root.pruv").read_text()
    cases = {case["label"]: case for case in data["cases"]}

    def replace(old, new):
        if source.count(old) != 1:
            raise RuntimeError(f"Mutation anchor drift: {old}")
        return source.replace(old, new)

    linear_mix = source
    for at in range(3):
        old = f"front[{at}] * amount + base[{at}] * (1.0 - amount)"
        new = f"from_linear(to_linear(front[{at}]) * amount + to_linear(base[{at}]) * (1.0 - amount))"
        if linear_mix.count(old) != 1:
            raise RuntimeError(f"Mutation anchor drift: {old}")
        linear_mix = linear_mix.replace(old, new)
    linear_mix += """
fn from_linear(value: f64) -> f64 {
    let clamped: f64 = f64_max(0.0, f64_min(1.0, value));
    if clamped <= 0.0031308 {
        return 255.0 * (clamped * 12.92);
    }
    return 255.0 * (1.055 * f64_pow(clamped, 1.0 / 2.4) - 0.055);
}
"""
    mutations = {
        "swapped-luminance-weights": replace(
            "0.2126 * to_linear(rgb[0]) + 0.7152 * to_linear(rgb[1])",
            "0.7152 * to_linear(rgb[0]) + 0.2126 * to_linear(rgb[1])"),
        "linear-space-tint": linear_mix,
        "omitted-raised-background": replace(
            "f64_min(f64_min(bg_ratio, raised_ratio), tint_ratio)", "f64_min(bg_ratio, tint_ratio)"),
        "wrong-tint-fraction": replace("mix(color, amount, bg)", "mix(color, 0.1, bg)"),
        "omitted-dark-ink": replace('return f64_min(least, ratio(to_rgb("#0d1117"), color));', "return least;"),
    }
    if set(mutations) != {name for name, _ in data["mutants"]}:
        raise RuntimeError("Mismatched oracle and Pruv mutant lists")
    for name, witness in data["mutants"]:
        case = cases[witness]
        exe = build("rust", work, env, mutant=(name, mutations[name]))
        got = run([exe, "pruv"], env, case["input"] + "\n").strip()
        if agrees(case, got):
            raise RuntimeError(f"Surviving Pruv mutant: {name} ({witness})")
        print(f"Pruv mutant killed: {name} ({witness})", flush=True)


def sample(exe, lane, cell, iterations, env):
    with subprocess.Popen([str(exe), lane, cell, str(iterations)], env=env,
                          stdout=subprocess.PIPE, text=True) as child:
        output = child.stdout.read()
        _, status, usage = os.wait4(child.pid, 0)
        child.returncode = os.waitstatus_to_exitcode(status)
        if child.returncode:
            raise RuntimeError(f"{lane} {cell}: timing process exited {child.returncode}")
    ns, allocs, heap, rss, score = output.split()
    rss = int(rss) or (usage.ru_maxrss if sys.platform == "darwin" else usage.ru_maxrss * 1024)
    return (float(ns), int(allocs), int(heap), rss), float(score)


def perf(exe, backend, rounds, env):
    for cell in CELLS:
        iterations = 500_000
        samples = {"hand": [], "pruv": []}
        scores = []
        for index in range(rounds):
            lanes = ("hand", "pruv") if index % 2 == 0 else ("pruv", "hand")
            for lane in lanes:
                metrics, score = sample(exe, lane, cell, iterations, env)
                samples[lane].append(metrics)
                scores.append(score)
        if not all(math.isfinite(score) for score in scores) or max(scores) - min(scores) > 1e-12:
            raise RuntimeError(f"{backend} {cell}: score mismatch")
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
    parser.add_argument("--seed", type=int, default=18469)
    parser.add_argument("--random", type=int, default=20_000)
    parser.add_argument("--rounds", type=int, default=5)
    args = parser.parse_args()
    if not 0 <= args.seed < 2**32 or args.random < 0 or args.rounds < 5:
        parser.error("Require 32-bit unsigned seed, --random >= 0 and --rounds >= 5")
    structure()
    with TemporaryDirectory(prefix="afcd_srgb_", dir="/tmp") as temp:
        work = Path(temp)
        env = dict(os.environ, TMPDIR=temp, XDG_CACHE_HOME=str(work / "cache"))
        if args.only != "perf":
            data = json.loads(run(["node", HERE / "judge.mjs",
                                   args.lair_copy.resolve() if args.lair_copy else "",
                                   args.seed, args.random], env))
            cases = data["cases"]
            print(f'oracle: {data["fixed"]} fixed, {args.random} seeded, seed {args.seed}, exclusions 0')
            for dark, side, hex_color, score in data["thresholdWitnesses"]:
                print(f'threshold witness: dark={dark} {side} {hex_color} {score:.15g}')
            for name, witness in data["mutants"]:
                print(f"oracle mutant killed: {name} ({witness})")
            if args.only == "judge":
                return
            if args.only == "mutants":
                test_mutants(work, env, data)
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
