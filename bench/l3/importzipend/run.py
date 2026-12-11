#!/usr/bin/env python3
"""LMAP-AGQ correctness judge for the pinned Lair ZIP EOCD scan."""

import argparse
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
HAND = HERE / "hand/importzipend.rs"
LAIR_COMMIT = "8dd71329923844de248a3b5fe9bb167ccb9ba07f"
SOURCE = Path("src/desktop/browser/import/zip.ts")
DEFAULT_SEED = 20261211

sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto  # noqa: E402


# Each mutant must change the exact named fixed witness on both generated lanes.
MUTANTS = (
    ("first-match", "(start..end).rev()", "start..end", "duplicate-signatures"),
    ("exclusive-stop", "(start..end).rev()", "(start + 1..end).rev()", "shifted-window-start"),
    ("21-byte-offset", "n - 22 + 1", "n - 21 + 1", "length-22-after-end"),
)


def command(args, *, payload=None, exits=(0,)):
    result = subprocess.run(list(map(str, args)), input=payload, capture_output=True, timeout=900)
    if result.returncode not in exits:
        diagnostic = (result.stdout + result.stderr).decode(errors="replace")
        raise RuntimeError(f"{args[0]} exited {result.returncode}\n{diagnostic}")
    return result


def executable(name, override):
    return os.environ.get(override) or shutil.which(name) or str(Path.home() / ".cargo/bin" / name)


def runner(out, rustc, generated=None, link=()):
    main = out / "harness.rs"
    source = (HERE / "harness.rs").read_text(encoding="utf-8").replace("@HAND@", str(HAND))
    flags = []
    if generated is not None:
        source = source.replace("@GENERATED@", str(generated))
        flags.extend(("--cfg", "generated"))
    main.write_text(source, encoding="utf-8")
    exe = out / "runner"
    command([rustc, "--edition=2021", "-O", *flags, main, "-o", exe, *link])
    return exe


def build(work, out, compiler, rustc, clang, backend, source, *, verify=True):
    out.mkdir()
    root = out / "root.pruv"
    root.write_text(source, encoding="utf-8")
    manifest = out / "pruv.json"
    shutil.copyfile(HERE / "pruv.json", manifest)
    binding = out / "solution.rs"
    artifact = out / "solution.ll" if backend == "llvm" else binding
    args = [compiler, root, "--manifest", manifest, "--backend", backend,
            "--proof-cache", work / "proofs", "--module-cache", work / "modules", "-o", artifact]
    if backend == "llvm":
        args.extend(("--rust-bindings", binding))
    if not verify:
        args.append("--no-verify")
    command(args)
    link = []
    if backend == "llvm":
        link, error = llvm_lto.host_objects(rustc, clang, artifact, REPO / "pruvc/runtime.c", out, "eocd")
        if error:
            raise RuntimeError(error)
    return runner(out, rustc, binding, link)


def compare(label, exe, payload):
    result = command([exe], payload=payload, exits=(0, 1))
    output = result.stdout.decode().strip()
    print(f"{label}: {output}", flush=True)
    summary = re.search(r"^(\d+) complete results, (\d+) differences$", output, re.M)
    if not summary or bool(int(summary[2])) != bool(result.returncode):
        raise RuntimeError(f"{label}: missing or inconsistent runner summary")
    return int(summary[1]), int(summary[2]), output


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, help="root holding the pinned Lair source tree")
    parser.add_argument("--seed", type=int, default=DEFAULT_SEED)
    parser.add_argument("--random", type=int, default=20_000, metavar="CASES")
    parser.add_argument("--backend", action="append", choices=("rust", "llvm"))
    parser.add_argument("--emit-dir", type=Path, help="copy release source and IR for structural comparison")
    parser.add_argument("--no-mutants", action="store_true")
    args = parser.parse_args()
    if not 0 <= args.seed < 2**32 or args.random < 0:
        parser.error("seed must be a u32 and random case count must be nonnegative")

    compiler = Path(os.environ.get("PRUVC_RS", REPO / "pruvc-rs/target/release/pruvc")).resolve()
    rustc = executable("rustc", "RUSTC")
    clang = os.environ.get("PRUV_CLANG", "clang")
    if not compiler.is_file():
        parser.error(f"release compiler missing at {compiler}; set PRUVC_RS or build pruvc-rs")
    os.environ["PRUVC_RS"] = str(compiler)
    with tempfile.TemporaryDirectory(prefix="pruv-importzipend-") as directory:
        work = Path(directory)
        if args.lair_copy is None:
            oracle = work / "zip.ts"
            git = os.environ.get("LAIR_REPO", Path.home() / "Projects/lair")
            oracle.write_bytes(command(["git", "-C", git, "show", f"{LAIR_COMMIT}:{SOURCE.as_posix()}"]).stdout)
        else:
            oracle = args.lair_copy / SOURCE
        full_packet = work / "cases.bin"
        fixed_packet = work / "witnesses.bin"
        judged = command([os.environ.get("NODE", "node"), HERE / "judge.mjs", oracle,
                          full_packet, fixed_packet, args.seed, args.random])
        print(judged.stdout.decode().strip(), flush=True)
        fixed_summary = re.search(rb"(\d+) fixed \+", judged.stdout)
        fixed_count = int(fixed_summary[1])
        case_count = fixed_count + args.random
        payload = full_packet.read_bytes()
        fixed_payload = fixed_packet.read_bytes()

        hand_out = work / "hand"
        hand_out.mkdir()
        hand = runner(hand_out, rustc)
        count, differences, _ = compare("hand Rust", hand, payload)
        failed = (count != case_count or differences != 0)
        if args.emit_dir:
            args.emit_dir.mkdir(parents=True, exist_ok=True)
            command([rustc, "--edition=2021", "-O", "--crate-type=lib",
                     "--emit=llvm-ir", HAND, "-o", args.emit_dir / "hand.ll"])

        source = (HERE / "root.pruv").read_text(encoding="utf-8")
        for backend in dict.fromkeys(args.backend or ("rust", "llvm")):
            out = work / backend
            exe = build(work, out, compiler, rustc, clang, backend, source)
            count, differences, _ = compare(f"verified Pruv {backend}", exe, payload)
            failed |= count != case_count or differences != 0
            if args.emit_dir:
                shutil.copyfile(out / "solution.rs", args.emit_dir / f"{backend}.rs")
                if backend == "llvm":
                    shutil.copyfile(out / "solution.ll", args.emit_dir / "pruv.ll")
            if args.no_mutants:
                continue
            kills = 0
            for label, before, after, witness in MUTANTS:
                if source.count(before) != 1:
                    raise RuntimeError(f"ambiguous mutation site: {label}")
                mutated = source.replace(before, after, 1)
                # Run intentional wrong results through the release backend for oracle-based kills.
                mutant = build(work, work / f"{backend}-{label}", compiler, rustc, clang,
                               backend, mutated, verify=False)
                count, _, output = compare(f"{backend} mutant {label}", mutant, fixed_payload)
                killed = count == fixed_count and any(line.startswith(f"{witness}: expected ")
                                                       for line in output.splitlines())
                kills += killed
                print(f"{backend} {label}: {'killed by ' + witness if killed else 'expected witness survived'}",
                      flush=True)
            print(f"{backend}: {kills}/{len(MUTANTS)} named mutant witnesses", flush=True)
            failed |= kills != len(MUTANTS)
        return int(failed)


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (OSError, RuntimeError, subprocess.TimeoutExpired) as error:
        raise SystemExit(str(error))
