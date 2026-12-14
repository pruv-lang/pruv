#!/usr/bin/env python3
"""Check the pinned JS, hand Rust and verified Rust/LLVM dictation anchor scalars."""
import argparse
import json
import os
import platform
import re
from pathlib import Path
import shutil
import statistics
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto  # noqa: E402

COMMIT = "a72d4253d93aaa32c1b320870041bf4ed9f6e91c"
SOURCE = "src/renderer/dictation-anywhere.ts"
PIECE = "dictationanchoralign"
CELLS = ("expected_right", "aligned")
SEED = 30802


def fixtures(args, work):
    if args.lair_copy:
        blob = args.lair_copy.resolve() / SOURCE
    else:
        repo = os.environ.get("LAIR_REPO", Path.home() / "Projects/lair")
        blob = work / Path(SOURCE).name
        blob.write_bytes(subprocess.check_output(["git", "-C", repo, "show", f"{COMMIT}:{SOURCE}"]))
    judge = ["node", HERE / "judge.mjs", blob, str(args.seed)]
    header, *rows = subprocess.check_output(judge, text=True).splitlines()
    return judge, int(header), [line.rsplit(" ", 1) for line in rows]


def build(backend, work, compiler, rustc, inspect):
    work.mkdir()
    binding = work / "solution.rs"
    ir = work / "solution.ll"
    command = [compiler, HERE / "root.pruv", "--manifest", HERE / "pruv.json", "--backend", backend,
               "--proof-cache", work.parent / "proof", "--module-cache", work.parent / "modules",
               "-o", binding if backend == "rust" else ir]
    if backend == "llvm":
        command += ["--rust-bindings", binding]
    subprocess.run(command, check=True)
    if inspect:
        pattern = r"(?m)^(?:pub fn |define )[^\n]*?(?:" + "|".join(CELLS) + r")[^\n]*\{\n[\s\S]*?^}"
        for path in (binding, ir) if backend == "llvm" else (binding,):
            print(f"shape {backend} {path.name}", flush=True)
            for match in re.finditer(pattern, path.read_text()):
                print(match.group(), flush=True)
    link = []
    if backend == "llvm":
        link = llvm_lto.bench_link_args(os.environ.get("PRUV_CLANG", "clang"), ir,
                                       REPO / "pruvc/runtime.c", rustc=rustc, native=True)
    main = work / "main.rs"
    harness = (HERE / "harness.rs").read_text()
    main.write_text(harness.replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand" / f"{PIECE}.rs")))
    exe = work / "runner"
    subprocess.run([rustc, "--edition=2021", "-O", "-C", "target-cpu=native", main, "-o", exe, *link], check=True)
    return exe


def compare(exe, cells):
    payload = "".join(inputs + "\n" for inputs, _ in cells)
    rows = subprocess.check_output([exe], input=payload, text=True).splitlines()
    if len(rows) != len(cells):
        raise RuntimeError(f"expected {len(cells)} results, received {len(rows)}")
    for index, (row, (inputs, expected)) in enumerate(zip(rows, cells)):
        if row.split() != [expected, expected]:
            raise RuntimeError(f"row {index}: {inputs}, JS {expected}, hand and generated {row}")
    return rows


def sample(exe, lane, cell):
    child = subprocess.Popen([exe, lane, cell], stdout=subprocess.PIPE, text=True)
    with child.stdout:
        output = child.stdout.read()
    _, status, usage = os.wait4(child.pid, 0)
    child.returncode = os.waitstatus_to_exitcode(status)
    if child.returncode:
        raise RuntimeError(f"smoke runner exited {child.returncode}: {output}")
    ns, allocs, peak, rss = output.split()
    fallback_rss = usage.ru_maxrss // 1024 if sys.platform == "darwin" else usage.ru_maxrss
    return float(ns), int(allocs), int(peak), int(rss) or fallback_rss


def cpu_time():
    if sys.platform != "linux":
        return None
    fields = Path("/proc/stat").read_text().splitlines()[0].split()
    times = list(map(int, fields[1:9]))
    return sum(times), times[3]


def smoke(exe, backend, rounds):
    for cell in CELLS:
        before = cpu_time()
        hand, pruv = [], []
        for index in range(rounds):
            order = ((hand, "hand"), (pruv, "pruv"))
            for samples, lane in order if index % 2 == 0 else reversed(order):
                samples.append(sample(exe, lane, cell))
        after = cpu_time()
        if before and after and after[0] > before[0]:
            idle = (after[1] - before[1]) / (after[0] - before[0])
            print(f"rs/{backend} {cell} | system CPU idle during smoke: {idle:.1%}", flush=True)
        machine = os.environ.get("PRUV_SMOKE_MACHINE", platform.system())
        for metric, left, right in zip(("ns/call", "allocations", "peak heap B", "RSS KiB"),
                                       zip(*hand), zip(*pruv)):
            middle = statistics.median
            ratios = [p / h for h, p in zip(left, right) if h]
            ratio = f"{middle(ratios):.6f}x" if ratios else ("1.000000x" if not any(right) else "inf")
            print(f"smoke, {machine} | rs/{backend} {cell} | {metric} | "
                  f"hand {middle(left):.6f} {list(left)} | Pruv {middle(right):.6f} {list(right)} | {ratio}",
                  flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", type=int, default=SEED)
    parser.add_argument("--bench", type=int, default=0, metavar="ROUNDS")
    parser.add_argument("--inspect", action="store_true", help="print generated function bodies for shape comparison")
    args = parser.parse_args()
    if args.bench and args.bench < 5:
        parser.error("--bench needs at least five alternating rounds")
    compiler = Path(os.environ.get("PRUVC_RS", REPO / "pruvc-rs/target/release/pruvc")).resolve()
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    os.environ.setdefault("PRUVC_RS", str(compiler))
    # Keep compiler scratch space scoped to a self-cleaning, workspace-local directory.
    with tempfile.TemporaryDirectory(prefix=f".{PIECE}-", dir=REPO) as temporary:
        work = Path(temporary)
        judge, host_count, cells = fixtures(args, work)
        runners = {}
        for backend in ("rust", "llvm"):
            exe = build(backend, work / backend, compiler, rustc, args.inspect)
            rows = compare(exe, cells)
            for lane in ((0, 1) if backend == "rust" else (1,)):
                replay = {inputs: row.split()[lane]
                          for (inputs, _), row in zip(cells[:host_count], rows[:host_count])}
                subprocess.run([*judge, "replay"], input=json.dumps(replay), text=True, check=True)
            runners[backend] = exe
            print(f"rs/{backend}: verified, {len(cells)} scalar results per lane and host replay, zero differences", flush=True)
        del cells
        if args.bench:
            if hasattr(os, "sched_getaffinity"):
                cpu = min(os.sched_getaffinity(0))
                os.sched_setaffinity(0, {cpu})
                print(f"smoke CPU {cpu}", flush=True)
            for backend, exe in runners.items():
                smoke(exe, backend, args.bench)


if __name__ == "__main__":
    main()
