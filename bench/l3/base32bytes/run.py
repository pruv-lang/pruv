#!/usr/bin/env python3
"""Compare every byte from the pinned Lair decoder and the native lanes."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
SUFFIX = ".exe" if os.name == "nt" else ""
BACKENDS = ("rust", "llvm")
NARROW_BIT_OP = ("type", "small_int_op")


def run(argv, payload=None, *, allow_failure=False):
    command = [str(part) for part in argv]
    proc = subprocess.run(command, input=payload, capture_output=True, text=True,
                          encoding="utf-8", timeout=300)
    if proc.returncode and not allow_failure:
        raise RuntimeError(f"{command}: exit {proc.returncode}\n{proc.stdout}{proc.stderr}")
    if proc.stderr and not allow_failure:
        print(proc.stderr.rstrip(), flush=True)
    return proc


def compile_pruv(compiler, backend, source, directory):
    directory.mkdir()
    root = directory / "root.pruv"
    shutil.copyfile(source, root)
    manifest = directory / "pruv.json"
    shutil.copyfile(HERE / "pruv.json", manifest)
    generated = directory / "generated.rs"
    artifact = generated if backend == "rust" else directory / "generated.ll"
    args = [compiler, root, "--manifest", manifest, "--backend", backend, "--trust-callers",
            "-o", artifact]
    if backend == "llvm":
        args += ["--rust-bindings", generated]
    proc = run(args, allow_failure=True)
    if not proc.returncode:
        if proc.stderr:
            print(proc.stderr.rstrip(), flush=True)
        return artifact
    diagnostics = proc.stdout + proc.stderr
    try:
        kinds = [(msg["stage"], msg["code"]) for msg in map(json.loads, diagnostics.splitlines())]
    except (ValueError, KeyError, TypeError):
        kinds = []
    if kinds and all(kind == NARROW_BIT_OP for kind in kinds):
        print(f"{backend}/{source.name}: {diagnostics.strip()}", flush=True)
        return None
    raise RuntimeError(f"{backend}/{source.name}: exit {proc.returncode}\n{diagnostics}")


def build_runner(directory, rustc, artifact=None):
    harness = HERE / "harness.rs"
    args = [rustc, "--edition=2021", "-C", "opt-level=3", "-C", "target-cpu=native"]
    if artifact is not None:
        host = directory / "harness.rs"
        source = harness.read_text(encoding="utf-8")
        hand = (HERE / "hand/base32bytes.rs").as_posix()
        host.write_text(source.replace("hand/base32bytes.rs", hand), encoding="utf-8")
        harness = host
        args += ["--cfg", "generated"]
        if artifact.suffix == ".ll":
            sys.dont_write_bytecode = True
            sys.path.insert(0, str(REPO / "tests"))
            import llvm_lto
            clang = os.environ.get("PRUV_CLANG", "clang")
            args += llvm_lto.bench_link_args(clang, artifact, REPO / "pruvc/runtime.c", rustc=rustc, native=True)
    exe = directory / f"runner{SUFFIX}"
    run([*args, harness, "-o", exe])
    return exe


def compare(label, exe, cases, payload):
    outputs = run([exe], payload).stdout.splitlines()
    if len(outputs) != len(cases):
        raise RuntimeError(f"{label}: {len(outputs)} outputs for {len(cases)} cases")
    for case, actual in zip(cases, outputs):
        if actual != case["expected"]:
            raise RuntimeError(f"{label}/{case['name']} ({case['spelling']}): "
                               f"expected {case['expected']}, got {actual}")
    print(f"{label}: {len(cases)}/{len(cases)} byte vectors match", flush=True)


def show_buffer_shape(artifact):
    markers = ("buffer_shape", "str length", "reser", ".push(", "arr_push length",
               "pruv_regrow_v2", "pruv_shrink_v2", "shr.same", "1099511627775", "1099511627776")
    for line in artifact.read_text(encoding="utf-8").splitlines():
        if any(marker in line for marker in markers):
            print(line.rstrip(), flush=True)


def run_native(args, cases, work):
    compiler = Path(os.environ.get("PRUVC_RS", REPO / "pruvc-rs/target/release" / f"pruvc{SUFFIX}")).resolve()
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or str(Path.home() / ".cargo/bin/rustc")
    print(f"Machine: {platform.node()} {platform.system()} {platform.machine()}", flush=True)
    digest = hashlib.sha256()
    with compiler.open("rb") as binary:
        for chunk in iter(lambda: binary.read(1024 * 1024), b""):
            digest.update(chunk)
    print(f"Proof-enabled compiler: {compiler} SHA-256 {digest.hexdigest()}", flush=True)
    print(f"Pruv revision: {run(['git', '-C', REPO, 'rev-parse', 'HEAD']).stdout.strip()}", flush=True)
    print(run([rustc, "--version"]).stdout.strip(), flush=True)
    payload = "".join(case["spelling"] + "\n" for case in cases)
    compare("hand Rust", build_runner(work, rustc), cases, payload)

    any_blocked = False
    for backend in BACKENDS:
        build_dir = work / backend
        artifact = compile_pruv(compiler, backend, HERE / "root.pruv", build_dir)
        if artifact is None:
            any_blocked = True
            print(f"verified {backend}: 0/{len(cases)} compared, decoder rejected", flush=True)
            if compile_pruv(compiler, backend, HERE / "repro/u16_shift.pruv",
                            work / f"{backend}-shift") is not None:
                raise RuntimeError(f"{backend}: full decoder rejected but isolated u16 shift compiled")
        else:
            compare(f"verified {backend}", build_runner(build_dir, rustc, artifact), cases, payload)

        probe = compile_pruv(compiler, backend, HERE / "repro/buffer_shape.pruv",
                             work / f"{backend}-buffer")
        if probe is None:
            raise RuntimeError(f"{backend}: capacity/append probe unexpectedly rejected")
        print(f"{backend} capacity/append probe: generated", flush=True)
        if args.show_entries:
            show_buffer_shape(probe)

    if any_blocked:
        print("Timing and memory smoke require matching verified structure.", flush=True)
    return int(any_blocked and not args.allow_known_gap)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group()
    source.add_argument("--lair", type=Path, help="Lair Git checkout")
    source.add_argument("--lair-copy", type=Path, help="tree with the full pinned Lair source")
    parser.add_argument("--oracle-only", action="store_true", help="run the JavaScript witnesses")
    parser.add_argument("--allow-known-gap", action="store_true",
                        help="accept the isolated narrow bit-operation diagnostic")
    parser.add_argument("--show-entries", action="store_true", help="show generated buffer probe lines")
    args = parser.parse_args()
    lair = args.lair_copy or args.lair or Path(os.environ.get("LAIR_REPO", Path.home() / "Projects/lair"))
    mode = "copy" if args.lair_copy else "git"
    raw = run([os.environ.get("NODE", "node"), HERE / "judge.mjs", mode, lair.resolve()]).stdout
    print(f"Fixture SHA-256: {hashlib.sha256(raw.encode()).hexdigest()}", flush=True)
    if args.oracle_only:
        return 0
    with tempfile.TemporaryDirectory(prefix="aho_run_", dir="/tmp") as work:
        print(f"Temporary build directory: {work}", flush=True)
        os.environ["TMPDIR"] = work
        return run_native(args, json.loads(raw), Path(work))


if __name__ == "__main__":
    sys.exit(main())
