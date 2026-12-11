#!/usr/bin/env python3
"""Verify the pinned oracle and native lanes, optionally measuring matched bodies."""
import argparse
import difflib
import json
import os
from pathlib import Path
import re
import statistics
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto


def run(cmd, **kwargs):
    result = subprocess.run(cmd, text=True, capture_output=True, **kwargs)
    if result.returncode:
        raise RuntimeError(f"{cmd[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result.stdout


def judge(args, mode, *extra):
    return run([os.getenv("NODE", "node"), "--disable-warning=ExperimentalWarning", HERE / "judge.mjs",
                mode, args.lair_copy or "", str(args.seed), str(args.random), *extra],
               cwd=REPO)


def build(work, backend, compiler):
    directory = work / backend
    directory.mkdir()
    (directory / "hand").mkdir()
    for source in (HERE / "harness.rs", HERE / "hand" / f"{HERE.name}.rs"):
        destination = directory / source.relative_to(HERE)
        destination.write_bytes(source.read_bytes())
    rustc = os.getenv("RUSTC", "rustc")
    flags = []
    if backend == "hand":
        flags = ["--cfg", "hand_only"]
    else:
        llvm = backend == "llvm"
        binding = directory / "solution.rs"
        ir = directory / "solution.ll"
        cmd = [compiler, HERE / "root.pruv", "--manifest", HERE / "pruv.json",
               "--backend", backend, "--emit", "ll" if llvm else "rs", "-o", ir if llvm else binding,
               "--proof-cache", work / "proof", "--module-cache", work / "modules"]
        if llvm:
            cmd.extend(("--rust-bindings", binding))
        run(cmd, cwd=directory)
        if llvm:
            flags = llvm_lto.bench_link_args(os.getenv("CLANG", "clang"), ir,
                                             REPO / "pruvc/runtime.c", rustc=rustc)
    exe = directory / ("runner.exe" if os.name == "nt" else "runner")
    run([rustc, "--edition=2021", "-O", directory / "harness.rs", "-o", exe, *flags], cwd=directory)
    return exe


def strip_contracts(text):
    return re.sub(r"^\s*(?:requires |ensures |invariant |decreases |ghost let ).*$", "",
                  text, flags=re.M)


def normalized(text):
    text = re.sub(r"//[^\n]*", "", text)
    return re.sub(r"\s+", "", text).replace(",", ",\n").replace(";", ";\n").splitlines()


def structure():
    hand = (HERE / "hand/participantproj.rs").read_text()
    pruv = strip_contracts((HERE / "root.pruv").read_text())
    hand = hand.replace("    assert_eq!(element_kinds.len(), candidates.len());", "")
    pruv = re.sub(r"^    (projects|person|run):", r"    pub \1:", pruv, flags=re.M)
    pruv = pruv.replace("text: str", "text: &str").replace(" ! alloc", "")
    pruv = pruv.replace("element_kinds: [u8]", "element_kinds: &[u8]").replace("candidates: Vec<String>", "candidates: &[String]")
    pruv = pruv.replace("let bytes: ref [u8] = str_bytes(text);", "let bytes = text.as_bytes();")
    pruv = pruv.replace("let byte: u8 =", "let byte =")
    pruv = re.sub(r"len\((\w+)\)", r"\1.len()", pruv)
    pruv = pruv.replace("vec_new::<String>()", "Vec::new()")
    pruv = pruv.replace("let candidate: ref str = vec_get::<String>(candidates, i);", "let candidate = candidates[i].as_str();")
    pruv = pruv.replace("projects = vec_push::<String>(move projects, string_from(candidate));", "projects.push(candidate.to_owned());")
    pruv = pruv.replace("string_from(person_text)", "person_text.to_owned()")
    pruv = pruv.replace("projects: move projects, person: move person, run: run", "projects, person, run")
    expected, actual = normalized(hand), normalized(pruv)
    if expected != actual:
        difference = "\n".join(difflib.unified_diff(expected, actual, fromfile="hand", tofile="Pruv"))
        raise RuntimeError("Hand/Pruv structure differs\n" + difference)
    print("structure: 0 source differences across two projection functions", flush=True)


def measure(args, binaries, work):
    if not sys.platform.startswith("linux") or not Path("/usr/bin/time").is_file():
        raise RuntimeError("The performance lane requires Linux with GNU time for max RSS")
    workloads = [json.loads(line) for line in judge(args, "perf").splitlines()]
    for backend, exe in binaries.items():
        for case in workloads:
            samples = {"hand": [], "pruv": []}
            rows = case["rows"]
            input_text = "\n".join(rows) + "\n"
            call_target = {"guard": 1048576, "mixed": 32768, "long": 32768}[case["name"]]
            repeats = (call_target + len(rows) - 1) // len(rows)
            calls = repeats * len(rows)
            rss = work / "rss"
            for round_number in range(args.rounds):
                order = ("hand", "pruv") if round_number % 2 == 0 else ("pruv", "hand")
                for lane in order:
                    numbers = run(["/usr/bin/time", "-f", "%M", "-o", rss, exe, lane, str(repeats)],
                                  input=input_text).split()
                    ns, allocs, peak = map(int, numbers)
                    samples[lane].append((ns / calls, allocs / calls, peak, int(rss.read_text())))
            for metric, hand, pruv in zip(("ns/call", "allocs/call", "peak B", "max RSS KiB"),
                                          map(statistics.median, zip(*samples["hand"])),
                                          map(statistics.median, zip(*samples["pruv"]))):
                ratio = pruv / hand if hand else (float("inf") if pruv else 1.0)
                print(f"perf {backend}/{case['name']} {metric}: {pruv:.8g} / {hand:.8g} = {ratio:.4f}x"
                      f" ({calls} calls, K={args.rounds})", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=lambda path: str(Path(path).resolve()))
    parser.add_argument("--only", choices=("cases", "mutants", "structure", "perf"))
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=20000)
    parser.add_argument("--rounds", type=int, default=5)
    parser.add_argument("--hand-only", action="store_true")
    args = parser.parse_args()
    if args.random < 0 or (args.only == "perf" and (args.rounds < 5 or args.hand_only)):
        parser.error("performance needs both backends and K >= 5; fixture count must be nonnegative")
    if args.only in ("structure", "perf"):
        structure()
        if args.only == "structure":
            return
    if args.only in (None, "mutants"):
        print(judge(args, "mutants"), end="", flush=True)
        if args.only == "mutants":
            return

    compiler = Path(os.environ.get("PRUVC_RS", REPO / "pruvc-rs/target/release/pruvc")).resolve()
    with TemporaryDirectory(prefix="aeuv_participantproj_", dir="/tmp" if os.name != "nt" else None) as temp:
        work = Path(temp)
        os.environ["TMPDIR"] = temp
        if args.only in (None, "cases"):
            hand = build(work, "hand", compiler)
            print(judge(args, "cases", hand, "hand"), end="", flush=True)
        if args.hand_only:
            return
        binaries = {}
        failures = []
        for backend in ("rust", "llvm"):
            try:
                binaries[backend] = build(work, backend, compiler)
                if args.only in (None, "cases"):
                    print(f"{backend}: ", end="", flush=True)
                    print(judge(args, "cases", binaries[backend], "pruv"), end="", flush=True)
            except RuntimeError as error:
                failures.append(f"{backend}: {error}")
        if failures:
            raise RuntimeError("\n".join(failures))
        if args.only == "perf":
            measure(args, binaries, work)


if __name__ == "__main__":
    main()
