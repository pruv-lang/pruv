#!/usr/bin/env python3
"""LMAP-AGR correctness judge for the pinned Lair tick loop."""

import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
HAND = HERE / "hand/replyticks.rs"
ROOT = HERE / "root.pruv"
LAIR_COMMIT = "8dd71329923844de248a3b5fe9bb167ccb9ba07f"
SOURCE = Path("src/renderer/reply-chart.ts")
SEED = 20261211

sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto  # noqa: E402


MUTANTS = (
    ("omitted-last", "for i in 0..count", "for i in 0..ticks", "one-interval"),
    ("inverted-axis", "TOP + plot_height - ((value - lo) / (hi - lo)) * plot_height",
     "TOP + ((value - lo) / (hi - lo)) * plot_height", "ten-intervals"),
    # Scientific notation at 11 fractional places keeps 12 significant digits.
    ("early-rounding", "let value = lo + i as f64 * step;",
     'let value = lo + i as f64 * step;\n        let value: f64 = format!("{value:.11e}").parse().unwrap();',
     "rounding-witness"),
)


def command(args, *, payload=None, exits=(0,)):
    result = subprocess.run(list(map(str, args)), input=payload, capture_output=True, timeout=900)
    if exits is not None and result.returncode not in exits:
        diagnostic = (result.stdout + result.stderr).decode(errors="replace")
        raise RuntimeError(f"{args[0]} exited {result.returncode}\n{diagnostic}")
    return result


def rust_runner(out, rustc, *, hand=HAND, generated=None, link=()):
    out.mkdir(exist_ok=True)
    harness = (HERE / "harness.rs").read_text(encoding="utf-8").replace("@HAND@", str(hand))
    flags = []
    if generated is not None:
        harness = harness.replace("@GENERATED@", str(generated))
        flags.extend(("--cfg", "generated"))
    (out / "harness.rs").write_text(harness, encoding="utf-8")
    exe = out / "runner"
    command([rustc, "--edition=2021", "-O", *flags, out / "harness.rs", "-o", exe, *link])
    return exe


def generated_runner(out, compiler, rustc, clang, backend, emit_dir):
    out.mkdir()
    binding = out / "solution.rs"
    artifact = out / "solution.ll" if backend == "llvm" else binding
    args = [compiler, ROOT, "--manifest", HERE / "pruv.json", "--backend", backend, "-o", artifact]
    if backend == "llvm":
        args.extend(("--rust-bindings", binding))
    compiled = command(args, exits=None)
    diagnostic = (compiled.stdout + compiled.stderr).decode(errors="replace")
    if emit_dir and diagnostic:
        (emit_dir / f"{backend}.log").write_text(diagnostic, encoding="utf-8")
    if compiled.returncode != 0:
        try:
            error = json.loads(diagnostic)
        except json.JSONDecodeError:
            error = {}
        if (compiled.returncode == 1 and isinstance(error, dict)
                and error.get("stage") == "type" and error.get("code") == "type_mismatch"
                and error.get("message") == "f64 expects i64, found usize"):
            print(f"verified Pruv {backend}: blocked before proof by R-6z1-4, 0 results", flush=True)
            return None
        raise RuntimeError(f"unexpected {backend} compile failure ({compiled.returncode})\n{diagnostic}")

    if emit_dir:
        shutil.copyfile(binding, emit_dir / f"{backend}.rs")
        if backend == "llvm":
            shutil.copyfile(artifact, emit_dir / "pruv.ll")
    link = []
    if backend == "llvm":
        link = llvm_lto.bench_link_args(clang, artifact, REPO / "pruvc/runtime.c", "replyticks", rustc)
    return rust_runner(out, rustc, generated=binding, link=link)


def compare(label, exe, payload):
    result = command([exe], payload=payload, exits=(0, 1))
    lines = result.stdout.decode().splitlines()
    summary = re.fullmatch(r"(\d+) complete results, (\d+) differences", lines[-1]) if lines else None
    if not summary or bool(int(summary[2])) != bool(result.returncode):
        raise RuntimeError(f"{label}: missing or inconsistent runner summary")
    print(f"{label}: {lines[-1]}", flush=True)
    if int(summary[2]) and "mutant" not in label:
        print("\n".join(lines[: min(int(summary[2]), 10)]), flush=True)
    return int(summary[1]), int(summary[2]), lines[:-1]


def check_mutants(work, rustc, payload, expected_count):
    source = HAND.read_text(encoding="utf-8")
    kills = 0
    for name, before, after, witness in MUTANTS:
        if source.count(before) != 1:
            raise RuntimeError(f"ambiguous mutation site: {name}")
        out = work / name
        out.mkdir()
        hand = out / "mutant.rs"
        hand.write_text(source.replace(before, after, 1), encoding="utf-8")
        runner = rust_runner(out, rustc, hand=hand)
        count, _, differences = compare(f"hand mutant {name}", runner, payload)
        killed = count == expected_count and any(line.startswith(f"{witness}: expected ")
                                                 for line in differences)
        kills += killed
        print(f"{name}: {'killed by ' + witness if killed else 'expected witness survived'}", flush=True)
    print(f"hand Rust: {kills}/{len(MUTANTS)} named mutant witnesses", flush=True)
    return kills == len(MUTANTS)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, help="root holding the pinned Lair source tree")
    parser.add_argument("--seed", type=int, default=SEED)
    parser.add_argument("--random", type=int, default=20_000, metavar="CASES")
    parser.add_argument("--backend", action="append", choices=("hand", "rust", "llvm"))
    parser.add_argument("--emit-dir", type=Path, help="copy generated artifacts and compiler diagnostics")
    parser.add_argument("--no-mutants", action="store_true")
    parser.add_argument("--require-generated", action="store_true",
                        help="fail when a requested generated lane is blocked")
    args = parser.parse_args()
    if not 0 <= args.seed < 2**32 or args.random < 0:
        parser.error("seed must be a u32 and random case count must be nonnegative")

    backends = tuple(dict.fromkeys(args.backend or ("rust", "llvm")))
    compiler = Path(os.environ.get("PRUVC_RS", REPO / "pruvc-rs/target/release/pruvc")).resolve()
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or str(Path.home() / ".cargo/bin/rustc")
    clang = os.environ.get("PRUV_CLANG", "clang")
    if any(backend != "hand" for backend in backends):
        if not compiler.is_file():
            parser.error(f"release compiler missing at {compiler}; set PRUVC_RS or choose --backend hand")
        os.environ["PRUVC_RS"] = str(compiler)
    if args.emit_dir:
        args.emit_dir.mkdir(parents=True, exist_ok=True)

    with tempfile.TemporaryDirectory(prefix="pruv-replyticks-") as directory:
        work = Path(directory)
        if args.lair_copy is None:
            oracle = work / SOURCE.name
            git = os.environ.get("LAIR_REPO", Path.home() / "Projects/lair")
            oracle.write_bytes(command(["git", "-C", git, "show", f"{LAIR_COMMIT}:{SOURCE.as_posix()}"]).stdout)
        else:
            oracle = args.lair_copy / SOURCE
        cases, fixed = work / "cases.txt", work / "fixed.txt"
        judged = command([os.environ.get("NODE", "node"), HERE / "judge.mjs", oracle,
                          cases, fixed, args.seed, args.random])
        print(judged.stdout.decode().strip(), flush=True)
        full_payload, fixed_payload = cases.read_bytes(), fixed.read_bytes()
        fixed_count = fixed_payload.count(b"\n")
        expected_count = fixed_count + args.random
        hand = rust_runner(work / "hand", rustc)
        count, differences, _ = compare("hand Rust", hand, full_payload)
        failed = count != expected_count or differences != 0
        if args.emit_dir:
            command([rustc, "--edition=2021", "-O", "--crate-type=lib",
                     "--emit=llvm-ir", HAND, "-o", args.emit_dir / "hand.ll"])

        if not args.no_mutants:
            failed |= not check_mutants(work, rustc, fixed_payload, fixed_count)
        for backend in backends:
            if backend == "hand":
                continue
            runner = generated_runner(work / backend, compiler, rustc, clang, backend, args.emit_dir)
            if runner is None:
                failed |= args.require_generated
                continue
            count, differences, _ = compare(f"verified Pruv {backend}", runner, full_payload)
            failed |= count != expected_count or differences != 0
        return int(failed)


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (OSError, RuntimeError, subprocess.TimeoutExpired) as error:
        raise SystemExit(str(error))
