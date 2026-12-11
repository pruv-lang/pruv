#!/usr/bin/env python3
"""Judge registration probe delays against the pinned Lair caller and compare native output."""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import statistics
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
HAND = HERE / "hand" / "webprobedelay.rs"
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto  # noqa: E402

MUTANTS = {
    "exponent-off-by-one": ("if failures < 3 { failures } else { 3 }",
                            "if failures < 2 { failures } else { 2 }", "verify/ensures"),
    "missing-final-cap": ("if delay_ms > 30000 { 30000 } else { delay_ms }",
                          "delay_ms", "verify/ensures"),
    "premature-saturation": ("if delay_ms > 30000 { 30000 } else { delay_ms }",
                             "if delay_ms >= 16000 { 30000 } else { delay_ms }", "verify/ensures"),
    "unbounded-exponent": ("if failures < 3 { failures } else { 3 }",
                           "failures", "verify/shift_range"),
}


def run(*command, input=None, check=True):
    result = subprocess.run(command, input=input, capture_output=True, text=True, timeout=180)
    if check and result.returncode:
        raise RuntimeError(f"{command!r}: exit {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def compile_pruv(compiler, root, backend, out, *flags, check=True):
    return run(compiler, root, "--manifest", HERE / "pruv.json", "--backend", backend, *flags,
               "-o", out, check=check)


def build_runner(rustc, work, name, source, link):
    library = work / f"libprobe_{name}.rlib"
    rust_flags = ("--edition=2021", "-O")
    lto = ("-C", "linker-plugin-lto") if "linker-plugin-lto" in link else ()
    run(rustc, *rust_flags, *lto, "--crate-type=rlib", "--crate-name=probe", source, "-o", library)
    runner = work / f"judge-{name}"
    run(rustc, *rust_flags, HERE / "harness.rs", "--extern", f"probe={library}", "-o", runner, *link)
    return runner


def compare(runner, name, payload, expected):
    actual = run(runner, input=payload).stdout.splitlines()
    if len(actual) != len(expected):
        raise RuntimeError(f"{name}: expected {len(expected)} rows, received {len(actual)}")
    for index, (got, want) in enumerate(zip(actual, expected)):
        if got != want:
            raise RuntimeError(f"{name}: result row {index}: {got!r} != {want!r}")
    print(f"{name}: {len(expected) - 13} scalar cases and 12 caller ticks match")


def show_llvm(path):
    for body in re.findall(r"^define [^\n]+\{\n.*?^\}", path.read_text(), re.M | re.S):
        if "next_probe_delay_ms" in body.splitlines()[0]:
            print(body)


def show_native(runner, name):
    disassembly = run("llvm-objdump", "-d", "--demangle", "--no-show-raw-insn", runner).stdout
    print(f"{name} linked call targets:")
    for block in disassembly.split("\n\n"):
        lines = block.splitlines()
        if lines and "next_probe_delay_ms" in lines[0]:
            print(block)


def smoke(runners, rows, rounds):
    payload = "".join(f"{n}\n" for n, _ in rows)
    repetitions = 512
    expected = sum(ms for _, ms in rows) * repetitions
    names = list(runners)
    samples = {name: [] for name in names}
    for i in range(rounds):
        for name in names if i % 2 == 0 else reversed(names):
            ns, allocs, heap, rss, checksum = map(
                int, run(runners[name], "smoke", str(repetitions), input=payload).stdout.split())
            if checksum != expected:
                raise RuntimeError(f"{name}: smoke checksum {checksum} != {expected}")
            samples[name].append((ns / (len(rows) * repetitions), allocs, heap, rss))
            print(f"smoke round {i + 1} {name}: {samples[name][-1]} (ns/call, allocations, peak bytes, max RSS KiB)",
                  flush=True)
    for name in names:
        medians = tuple(map(statistics.median, zip(*samples[name])))
        ratios = tuple(statistics.median(c / h for c, h in zip(candidate, hand)) if all(hand)
                       else ("equal at zero" if not any(candidate) else "above zero baseline")
                       for candidate, hand in zip(zip(*samples[name]), zip(*samples["hand"])))
        print(f"smoke {name}: medians {medians}; paired ratios {ratios}")


def check_mutants(compiler, work):
    source = (HERE / "root.pruv").read_text()
    for name, (old, new, diagnostic) in MUTANTS.items():
        if source.count(old) != 1:
            raise RuntimeError(f"mutation site missing or ambiguous: {name}")
        root = work / f"{name}.pruv"
        root.write_text(source.replace(old, new))
        # Both release backends use this verifier before lowering.
        result = run(compiler, root, "--backend", "rust", "-o", work / f"{name}.rs", check=False)
        diagnostics = [json.loads(line) for line in result.stdout.splitlines() if line.startswith("{")]
        codes = {f"{entry['stage']}/{entry['code']}" for entry in diagnostics}
        if result.returncode != 1 or diagnostic not in codes:
            raise RuntimeError(f"mutant {name} expected {diagnostic}:\n{result.stdout}{result.stderr}")
        print(f"mutant {name}: {diagnostic}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    oracle = parser.add_mutually_exclusive_group(required=True)
    oracle.add_argument("--lair", type=Path)
    oracle.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", default="0x41494a01")
    parser.add_argument("--random", type=int, default=20000)
    parser.add_argument("--show-shape", action="store_true")
    parser.add_argument("--smoke", type=int, default=0, metavar="ROUNDS",
                        help="run on a quiet machine after inspecting all native shapes (at least five rounds)")
    args = parser.parse_args()
    if args.smoke and args.smoke < 5:
        parser.error("--smoke needs at least five rounds")

    mode, directory = ("--lair", args.lair) if args.lair else ("--lair-copy", args.lair_copy)
    judged = run("node", HERE / "judge.mjs", mode, directory, args.seed, str(args.random))
    print(judged.stderr.strip(), flush=True)
    corpus = json.loads(judged.stdout)
    rows = corpus["rows"]
    payload = corpus["events"] + "\n" + "".join(f"{n}\n" for n, _ in rows)
    expected = [str(corpus["initial"])]
    expected += [f"{requests} {ms if ms is not None else '-'}" for requests, ms in corpus["trace"]]
    expected += [str(ms) for _, ms in rows]
    rustc = os.environ.get("RUSTC") or shutil.which("rustc")
    clang = os.environ.get("PRUV_CLANG") or shutil.which("clang")
    compiler = Path(os.environ.get("PRUVC_RS", REPO / "pruvc-rs/target/release/pruvc")).resolve()
    print(f"compiler: {compiler}; {run(rustc, '--version').stdout.strip()}", flush=True)

    with tempfile.TemporaryDirectory(prefix="pruv-aij-") as tmp:
        work = Path(tmp)
        root = HERE / "root.pruv"
        generated = work / "generated.rs"
        compile_pruv(compiler, root, "rust", generated)
        ir, binding = work / "generated.ll", work / "binding.rs"
        compile_pruv(compiler, root, "llvm", ir, "--rust-bindings", binding)

        if args.show_shape:
            for label, path in (("hand", HAND), ("generated Rust", generated), ("LLVM binding", binding)):
                source = path.read_text()
                body = re.search(r"^pub fn next_probe_delay_ms\([^\n]+\n.*?^}", source, re.M | re.S)
                if not body:
                    raise RuntimeError(f"{label}: could not locate public leaf")
                print(f"{label}:\n{body[0]}")
            show_llvm(ir)

        link = llvm_lto.bench_link_args(clang, ir, REPO / "pruvc/runtime.c", rustc=rustc)
        print(f"LLVM link: {'ThinLTO' if 'linker-plugin-lto' in link else 'native objects'}")
        runners = {}
        for name, source, link_args in (("hand", HAND, []), ("rust", generated, []), ("llvm", binding, link)):
            runner = build_runner(rustc, work, name, source, link_args)
            compare(runner, name, payload, expected)
            if args.show_shape:
                show_native(runner, name)
            runners[name] = runner
        check_mutants(compiler, work)
        if args.smoke:
            smoke(runners, rows, args.smoke)


if __name__ == "__main__":
    main()
