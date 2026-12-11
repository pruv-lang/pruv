#!/usr/bin/env python3
"""Judge terminal history read counts against pinned Lair (LMAP-AKL)."""

import argparse
import hashlib
import os
from pathlib import Path
import platform
import re
import statistics
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto  # noqa: E402

PIN = "a72d4253d93aaa32c1b320870041bf4ed9f6e91c"
SOURCES = {
    "src/renderer/screen-ai-terminal.ts": "b907f3d0e18e47a988668bf2cdb0f7ddb64b4d256eda06f83d6849be75fd5a9c",
    "src/renderer/terminal.ts": "82abfb6c77ce8256b3e2087d7c863fb9ea3d67a401f6a8a68851f0a6306ba8b9",
    "src/renderer/screen-ai-commands.ts": "bf83b6560943fce99452150c955347cc51cb6337687f5c05393d412eb26fc1eb",
    "src/renderer/screen-ai-result.ts": "de169156fba46c8a898936d677a67049702621c0486e73efcec288bbac43849a",
    "src/renderer/project-paths.ts": "71a75c2420fc01be2f1fa3b799ef8e2e25938f85bd88f8db8370062c74068cb3",
    "src/shared/app-action-wire.ts": "248f36be7034c7cbc5dbc44c050774494f0bd1ec4ef9fac86edc73cbc334a58b",
    "src/shared/screen-ai-commands.ts": "a5018c3b39a8118af80cfec67512879760af0f8ba0708f0393d403c899f1c015",
}
FUNCTION = "history_window"


def run(command, **kwargs):
    return subprocess.run(command, check=True, timeout=180, **kwargs)


def pinned(args, out):
    for path, expected in SOURCES.items():
        if args.lair_copy:
            blob = (args.lair_copy / path).read_bytes()
        else:
            blob = run(["git", "-C", args.lair, "show", f"{PIN}:{path}"], capture_output=True).stdout
        actual = hashlib.sha256(blob).hexdigest()
        if actual != expected:
            raise ValueError(f"{path}: expected {expected}, got {actual}")
        destination = out / path
        destination.parent.mkdir(parents=True, exist_ok=True)
        destination.write_bytes(blob)
        print(f"PIN {'copy' if args.lair_copy else 'git'} {PIN} {path} {actual}", flush=True)


def sample(exe, payload, out, cpu):
    # A Python child can inherit the driver's high-water mark until exec.
    # Start a small GNU time process so the reported maximum belongs to the runner.
    with payload.open("rb") as inputs:
        result = run(["taskset", "-c", str(cpu), "/usr/bin/time", "-f", "%M", "-o", out, exe, "bench"],
                     stdin=inputs, stdout=subprocess.PIPE, text=True)
    ns, allocations, peak, digest = result.stdout.split()
    return float(ns), int(allocations), int(peak), int(out.read_text()), int(digest)


def idle_ticks():
    ticks = {}
    for line in Path("/proc/stat").read_text().splitlines():
        name, *fields = line.split()
        if name.startswith("cpu") and name[3:].isdigit():
            parts = list(map(int, fields[:8]))
            ticks[int(name[3:])] = parts[3], sum(parts)
    return ticks


def smoke(executables, rounds, payload, out):
    shapes = {}
    for lane, exe in executables.items():
        assembly = run(["objdump", "-d", "--no-show-raw-insn", "--disassemble=evaluate", exe],
                       capture_output=True, text=True).stdout
        instructions = re.findall(r"^ *[0-9a-f]+:\s+(.+)$", assembly, re.MULTILINE)
        assert instructions, (lane, "missing linked leaf")
        shapes[lane] = tuple(" ".join(line.split()) for line in instructions)
        print(f"LINKED SHAPE {lane}: {' | '.join(shapes[lane])}", flush=True)
    if len(set(shapes.values())) != 1:
        raise SystemExit("SHAPE GAP: linked leaves differ; timing gated")
    before = idle_ticks()
    time.sleep(0.5)
    after = idle_ticks()
    idle = {cpu: (after[cpu][0] - before[cpu][0]) / max(1, after[cpu][1] - before[cpu][1])
            for cpu in os.sched_getaffinity(0)}
    cpu = max(idle, key=idle.get)
    print(f"SMOKE PC Linux CPU {cpu}, sampled idle {idle[cpu]:.1%}", flush=True)
    if idle[cpu] < 0.95:
        raise SystemExit("SMOKE deferred: no quiet CPU")
    samples = {lane: [] for lane in executables}
    order = list(executables)
    for i in range(rounds):
        rotated = order[i % len(order):] + order[:i % len(order)]
        for lane in rotated if i % 2 == 0 else rotated[::-1]:
            samples[lane].append(sample(executables[lane], payload, out / "smoke.txt", cpu))
    print(f"SMOKE load avg after: {os.getloadavg()}")
    assert len({row[4] for lane in samples.values() for row in lane}) == 1, "smoke digest mismatch"
    medians = {lane: list(map(statistics.median, zip(*rows))) for lane, rows in samples.items()}
    for lane, block in samples.items():
        print(f"SMOKE {lane} {platform.system()} ns/entry, allocations, peak bytes, max RSS KiB, digest: {block}")
    for lane in order[1:]:
        for index, metric in enumerate(("time", "allocations", "peak_heap", "max_rss")):
            baseline, measured = medians["hand"][index], medians[lane][index]
            ratio = f"{measured / baseline:.6f}x" if baseline else ("equal zero" if measured == 0 else "above zero")
            print(f"SMOKE {lane} {metric}: hand {baseline}, generated {measured}, ratio {ratio}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    oracle = parser.add_mutually_exclusive_group(required=True)
    oracle.add_argument("--lair", type=Path)
    oracle.add_argument("--lair-copy", type=Path)
    parser.add_argument("--pin-only", action="store_true")
    parser.add_argument("--bench", type=int, default=0, metavar="ROUNDS",
                        help="measure on Linux after a separate successful judge and shape review")
    parser.add_argument("--pruvc", type=Path, default=REPO / "pruvc-rs/target/release/pruvc")
    parser.add_argument("--clang", default="clang")
    parser.add_argument("--rustc", default="rustc")
    parser.add_argument("--node", default=os.environ.get("NODE", "node"))
    args = parser.parse_args()
    if args.bench and (args.bench < 5 or sys.platform != "linux"):
        parser.error("--bench needs at least five alternating rounds after shape review")

    with tempfile.TemporaryDirectory(prefix="lmap-akl-") as directory:
        out = Path(directory)
        pinned(args, out)
        if args.pin_only:
            return
        print(f"TEMP {out} ({platform.machine()})", flush=True)
        replay = [args.node, "--disable-warning=ExperimentalWarning", HERE / "judge.mjs", out, out]
        run(replay)
        payload = out / "input.txt"
        expected = (out / "expected.txt").read_bytes().splitlines()
        harness = (HERE / "harness.rs").read_text()
        executables = {}

        def judge(lane, module, link=()):
            driver = out / f"{lane}_driver.rs"
            driver.write_text(harness.replace("@MODULE@", str(module)))
            runner = out / lane
            run([args.rustc, "--edition=2021", "-O", driver, "-o", runner, *link])
            executables[lane] = runner
            with payload.open("rb") as inputs:
                result = run([runner], stdin=inputs, capture_output=True).stdout
            actual = result.splitlines()
            assert len(actual) == len(expected), (lane, len(actual), len(expected))
            first_error = next((i for i, pair in enumerate(zip(actual, expected), 1) if pair[0] != pair[1]), None)
            assert first_error is None, (lane, first_error)
            print(f"PASS {lane}: {len(expected)} scalar results", flush=True)
            result_path = out / f"{lane}.txt"
            result_path.write_bytes(result)
            run([*replay, result_path])

        judge("hand", HERE / "hand.rs")
        for lane in ("rust", "llvm"):
            module = out / f"{lane}.rs"
            artifact = out / "solution.ll" if lane == "llvm" else module
            flags = ["--rust-bindings", module] if lane == "llvm" else []
            trusted = ["--trust-callers"] if args.bench else []
            run([args.pruvc, HERE / "root.pruv", "--manifest", HERE / "pruv.json",
                 *trusted, "--backend", lane, "-o", artifact, *flags])
            pattern = rf"^(?:pub fn |fn |define )[^\n]*{FUNCTION}[^\n]*\n.*?^}}"
            bodies = re.findall(pattern, artifact.read_text(), re.MULTILINE | re.DOTALL)
            assert bodies, (lane, FUNCTION)
            print(f"SHAPE {lane}\n" + "\n".join(bodies), flush=True)
            link = []
            if lane == "llvm":
                print(f"LLVM link: {llvm_lto.plan(args.rustc, args.clang)}", flush=True)
                link = llvm_lto.bench_link_args(args.clang, artifact, REPO / "pruvc/runtime.c",
                                               rustc=args.rustc)
            judge(lane, module, link)
        if args.bench:
            smoke(executables, args.bench, out / "mixed.txt", out)


if __name__ == "__main__":
    main()
