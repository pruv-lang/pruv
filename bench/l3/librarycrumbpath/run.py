#!/usr/bin/env python3
"""Compare complete witness/corpus values and check the release compiler gaps."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
DIAGNOSTICS = {
    "root": ("parse", "for_iterable"),
    "contains": ("type", "unknown_method"),
    "join": ("type", "unknown_fn"),
    "prefix": ("type", "borrow_signature"),
    "record_borrow": {"rust": None, "llvm": ("codegen", "small_int_unsupported")},
    "record_result": {"rust": None, "llvm": ("codegen", "small_int_unsupported")},
    "split": ("parse", "for_iterable"),
}


def run(args, data=None, check=True):
    result = subprocess.run(args, input=data, capture_output=True, timeout=300)
    if check and result.returncode != 0:
        raise RuntimeError(f"{args}: {result.returncode}\n{result.stdout.decode()}{result.stderr.decode()}")
    return result


def compare(args, work):
    node = os.environ.get("NODE", "node")
    judge = run([node, "--disable-warning=ExperimentalWarning", HERE / "judge.mjs",
                 str(args.lair_copy.resolve()) if args.lair_copy else "", str(args.seed), str(args.random)])
    print(judge.stderr.decode(), end="", flush=True)
    cases = json.loads(judge.stdout)
    rustc = shutil.which("rustc") or str(Path.home() / ".cargo/bin/rustc")
    print(f"{platform.node()} {platform.system()} {platform.machine()}; "
          f"{run([rustc, '--version']).stdout.decode().strip()}", flush=True)
    hand = work / "hand"
    run([rustc, "-O", "--edition=2021", HERE / "harness.rs", "-o", hand])
    wire = "".join(case["wire"] + "\n" for case in cases).encode()
    expected = "".join(case["expected"] + "\n" for case in cases).encode()
    actual = run([hand], data=wire).stdout
    if actual != expected:
        rows = actual.decode().split("\n")
        if len(rows) != len(cases) + 1:
            raise RuntimeError(f"Hand lane returned {len(rows) - 1} rows for {len(cases)} cases")
        for case, row in zip(cases, rows):
            if row != case["expected"]:
                raise RuntimeError(f"Hand lane difference in {case['name']}: {row!r} != {case['expected']!r}")
        raise RuntimeError("Hand output framing differs")
    print(f"Hand Rust: {len(cases)} compared, 0 excluded, 0 differences; "
          f"corpus SHA-256 {sha256(wire).hexdigest()}, output SHA-256 {sha256(expected).hexdigest()}",
          flush=True)
    return len(cases)


def compiler_probe(compiler, work, total):
    print(f"Release compiler {compiler}, SHA-256 {sha256(compiler.read_bytes()).hexdigest()}", flush=True)
    sources = [HERE / "root.pruv", *sorted((HERE / "repro").glob("*.pruv"))]
    for backend in ("rust", "llvm"):
        for index, source in enumerate(sources):
            output = work / f"{backend}-{index}.{'rs' if backend == 'rust' else 'll'}"
            cmd = [compiler, source, "--backend", backend, "-o", output,
                   "--proof-cache", work / "proof"]
            if source.stem == "root":
                cmd += ["--manifest", HERE / "pruv.json"]
            result = run(cmd, check=False)
            print(f"{backend}/{source.stem} exit={result.returncode}\n"
                  f"{(result.stdout + result.stderr).decode().strip()}", flush=True)
            expected = DIAGNOSTICS[source.stem]
            if isinstance(expected, dict):
                expected = expected[backend]
            if expected is None:
                if result.returncode != 0:
                    raise RuntimeError(f"{backend}/{source.stem}: expected successful verification")
            else:
                diagnostics = [json.loads(line) for line in
                               (result.stdout + result.stderr).splitlines() if line.startswith(b"{")]
                codes = {(diag.get("stage"), diag.get("code")) for diag in diagnostics}
                if result.returncode != 1 or expected not in codes:
                    raise RuntimeError(f"{backend}/{source.stem}: expected {expected}")
        print(f"{backend}/port: 0 compared, {total} excluded by shape gaps", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, help="tree containing the exact pinned source blob")
    lane = parser.add_mutually_exclusive_group(required=True)
    lane.add_argument("--compiler", type=Path, help="pinned release pruvc binary")
    lane.add_argument("--hand-only", action="store_true", help="run the original JS and hand Rust lanes only")
    parser.add_argument("--seed", type=int, default=244031)
    parser.add_argument("--random", type=int, default=20_000)
    args = parser.parse_args()
    if not 0 < args.seed <= 0xffffffff or args.random < 0:
        parser.error("require a nonzero uint32 seed and nonnegative random count")
    with tempfile.TemporaryDirectory(prefix=HERE.name + "-") as scratch:
        work = Path(scratch)
        print(f"Scratch (automatically removed): {work}", flush=True)
        total = compare(args, work)
        if args.compiler:
            compiler_probe(args.compiler.resolve(), work, total)


if __name__ == "__main__":
    main()
