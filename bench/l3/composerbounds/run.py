#!/usr/bin/env python3
"""Check the pinned composer helpers against hand and proof-checked Pruv."""
import argparse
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
sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto  # noqa: E402

CELLS = ("view-above", "same-top", "missing-prompt", "missing-area", "drag-round")
ITERATIONS = 5_000_000
MUTANTS = (
    ("nonnegative-only-slack", "layout.main_bottom - area_bottom",
     "f64_max(0.0, layout.main_bottom - area_bottom)", "same-top"),
    ("inclusive-vertical-comparison", "layout.view_top < layout.area_top",
     "layout.view_top <= layout.area_top", "same-top"),
    ("missing-margin", "layout.area_bottom + margin", "layout.area_bottom", "same-top"),
    ("missing-reserve", "layout.view_height - f64(REPLY_MIN)", "layout.view_height", "view-above"),
    ("floor-for-round", "f64_round(f64_min", "f64_floor(f64_min", "view-above"),
)


def structure():
    """Compare all function and record tokens after language spelling rewrites."""
    hand = (HERE / "hand/composerbounds.rs").read_text()
    port = (HERE / "root.pruv").read_text()
    hand = re.sub(r"^#\[derive\(Clone, Copy\)\]\n", "", hand, flags=re.M)
    hand = re.sub(r"^( +)pub (\w+: )", r"\1\2", hand, flags=re.M)
    hand = hand.replace("slack += layout.view_height - REPLY_MIN as f64;",
                        "slack = slack + (layout.view_height - f64(REPLY_MIN));")
    hand = hand.replace("(layout.textarea_height + slack).floor()",
                        "f64_floor(layout.textarea_height + slack)")
    hand = hand.replace("layout.min.max(max)", "f64_max(layout.min, max)")
    hand = hand.replace("bounds.max.min(bounds.min.max(value)).round()",
                        "f64_round(f64_min(bounds.max, f64_max(bounds.min, value)))")
    hand = re.sub(r"([\w.]+)\.is_nan\(\)", r"f64_is_nan(\1)", hand)
    port = re.sub(r"^\s*ensures .*?$", "", port, flags=re.M)
    port = re.sub(r"\b(let (?:mut )?\w+): f64 =", r"\1 =", port)
    port = port.replace("None::<Bounds>", "None")
    hand, port = [re.sub(r"\s+|,(?=\s*(?:[}]|None =>))", "", code).split(";") for code in (hand, port)]
    if hand != port:
        diff = "\n".join(difflib.unified_diff(hand, port, fromfile="hand", tofile="Pruv"))
        raise RuntimeError("Hand/Pruv structure differs\n" + diff)
    print("structure: 0 differences (layout_bounds, clamp_to, judge_bounds and all records)", flush=True)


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
        compiler = env["PRUVC_RS"]
        source = (HERE / "root.pruv").read_text()
        if mutant:
            name, before, after, _ = mutant
            if source.count(before) != 1:
                raise RuntimeError(f"Missing or ambiguous mutation site: {name}")
            source = source.replace(before, after, 1)
        (out / "root.pruv").write_text(source)
        shutil.copyfile(HERE / "pruv.json", out / "pruv.json")
        cmd = [compiler, "root.pruv", "--manifest", "pruv.json", "--backend", backend,
               "--proof-cache", work / "proof", "--module-cache", work / "modules"]
        is_llvm = backend == "llvm"
        cmd += (["--emit", "ll", "-o", "solution.ll", "--rust-bindings", "solution.rs"] if is_llvm
                else ["--emit", "rs", "-o", "solution.rs"])
        run(cmd, env, cwd=out)
        flags = []
        if is_llvm:
            flags = llvm_lto.bench_link_args(env.get("CLANG", "clang"), str(out / "solution.ll"),
                                           str(REPO / "pruvc/runtime.c"), rustc=rustc, native=True)
    exe = out / "runner"
    run([rustc, "--edition=2021", "-O", "-C", "target-cpu=native", "harness.rs", "-o", exe, *flags],
        env, cwd=out)
    return exe


def evaluate(exe, lane, cases, env):
    inputs = "".join(case["input"] + "\n" for case in cases)
    outputs = run([exe, lane], env, inputs).splitlines()
    if len(outputs) != len(cases):
        raise RuntimeError(f"{lane}: got {len(outputs)} results for {len(cases)} cases")
    return outputs


def compare(exe, lane, cases, env):
    for case, got in zip(cases, evaluate(exe, lane, cases, env)):
        if case["expected"] != got:
            raise RuntimeError(f'{lane} {case["label"]}: expected {case["expected"]}, got {got}')


def sample(exe, lane, cell, env):
    with subprocess.Popen([str(exe), lane, cell, str(ITERATIONS)], env=env,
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
    for cell in CELLS:
        samples = {"hand": [], "pruv": []}
        checksums = set()
        for index in range(rounds):
            lanes = ("hand", "pruv") if index % 2 == 0 else ("pruv", "hand")
            for lane in lanes:
                metrics, checksum = sample(exe, lane, cell, env)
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
    parser.add_argument("--seed", type=int, default=982909)
    parser.add_argument("--random", type=int, default=20_000)
    parser.add_argument("--rounds", type=int, default=5)
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 5:
        parser.error("--random >= 0 and --rounds >= 5 required")

    structure()
    with TemporaryDirectory(prefix="afcd_afd_", dir="/tmp") as temp:
        work = Path(temp)
        env = dict(os.environ, TMPDIR=temp, XDG_CACHE_HOME=str(work / "cache"))
        compiler = env.setdefault("PRUVC_RS", str(REPO / "pruvc-rs/target/release/pruvc"))
        os.environ.setdefault("PRUVC_RS", compiler)
        os.environ["TMPDIR"] = temp
        if args.only == "perf":
            for backend in ("rust", "llvm"):
                perf(build(backend, work, env), backend, args.rounds, env)
            return

        cases = json.loads(run(["node", HERE / "judge.mjs",
                                args.lair_copy.resolve() if args.lair_copy else "",
                                args.seed, args.random], env))
        print(f"oracle: {len(cases)} ({len(cases) - args.random} fixed, {args.random} seeded), "
              f"seed {args.seed}, no exclusions", flush=True)
        if args.only == "judge":
            return

        if args.only != "mutants":
            for backend in ("hand", "rust", "llvm"):
                lane = "hand" if backend == "hand" else "pruv"
                compare(build(backend, work, env), lane, cases, env)
                print(f"{backend}: {len(cases)} compared, 0 differences, 0 exclusions", flush=True)

        if args.only != "cases":
            lookup = {case["label"]: case for case in cases}
            for mutant in MUTANTS:
                name, _, _, label = mutant
                case = lookup[label]
                [observed] = evaluate(build("rust", work, env, mutant), "pruv", [case], env)
                if observed == case["expected"]:
                    raise RuntimeError(f"Surviving mutant {name}: {label}")
                print(f"mutant killed: {name} ({label})", flush=True)


if __name__ == "__main__":
    main()
