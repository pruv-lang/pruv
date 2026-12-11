#!/usr/bin/env python3
"""Judge the pinned JavaScript, hand Rust and both verified release backends."""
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
sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto

BACKENDS = ("rust", "llvm")
SUFFIX = ".exe" if os.name == "nt" else ""


def run(argv, payload=None):
    command = [str(arg) for arg in argv]
    proc = subprocess.run(command, input=payload, capture_output=True, text=True,
                          encoding="utf-8", timeout=900)
    if proc.returncode:
        raise RuntimeError(f"{command} exited {proc.returncode}\n{proc.stdout}{proc.stderr}")
    if proc.stderr:
        print(proc.stderr.rstrip(), flush=True)
    return proc.stdout


def build(directory, compiler, backend):
    directory.mkdir()
    binding = directory / "port.rs"
    artifact = directory / "port.ll" if backend == "llvm" else binding
    command = [compiler, HERE / "root.pruv", "--manifest", HERE / "pruv.json",
               "--backend", backend, "-o", artifact]
    if backend == "llvm":
        command += ["--rust-bindings", binding]
    run(command)
    rustc = (os.environ.get("RUSTC") or shutil.which("rustc")
             or str(Path.home() / ".cargo/bin" / f"rustc{SUFFIX}"))
    link = []
    cfg = []
    if backend == "llvm":
        clang = os.environ.get("PRUV_CLANG") or shutil.which("clang") or "clang"
        plan = llvm_lto.plan(rustc, clang)
        print(f'LLVM link: {plan.get("reason") or "ThinLTO " + plan["clang"]}', flush=True)
        link, error = llvm_lto.host_objects(rustc, clang, artifact, REPO / "pruvc/runtime.c",
                                           directory, "port")
        if error:
            raise RuntimeError(error)
        cfg = ["--cfg", "pruv_llvm"]
    host = directory / "main.rs"
    harness = (HERE / "harness.rs").read_text(encoding="utf-8")
    hand = HERE / "hand/accessalphabet.rs"
    host.write_text(harness.replace("@HAND@", hand.as_posix()).replace("@PORT@", binding.as_posix()),
                    encoding="utf-8")
    exe = directory / f"runner{SUFFIX}"
    run([rustc, "--edition=2021", "-O", host, "-o", exe, *cfg, *link])
    return exe


def check(exe, label, lane, cases, payload):
    actual = run([exe, lane], payload).splitlines()
    if len(actual) != len(cases):
        raise RuntimeError(f"{label}: {len(actual)} results for {len(cases)} cases")
    for case, output in zip(cases, actual):
        if output != case["expected"]:
            raise RuntimeError(f"{label}/{case['name']} ({case['wire']}): "
                               f"expected {case['expected']!r}, got {output!r}")
    print(f"{label}: {len(cases)} compared, 0 excluded, 0 differences", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    oracle = parser.add_mutually_exclusive_group()
    oracle.add_argument("--lair", type=Path)
    oracle.add_argument("--lair-copy", type=Path)
    parser.add_argument("--oracle-only", action="store_true")
    parser.add_argument("--emit-dir", type=Path, help="retain artifacts in a new directory")
    args = parser.parse_args()

    default_lair = Path(os.environ.get("LAIR_REPO", Path.home() / "Projects/lair"))
    directory = args.lair_copy or args.lair or default_lair
    raw = run([os.environ.get("NODE", "node"), HERE / "judge.mjs",
               "copy" if args.lair_copy else "git", directory.resolve()])
    print(f"Fixture SHA-256 {hashlib.sha256(raw.encode()).hexdigest()}", flush=True)
    if args.oracle_only:
        return
    cases = json.loads(raw)
    payload = "".join(case["wire"] + "\n" for case in cases)
    print(f"Machine: {platform.node()} {platform.system()} {platform.machine()}", flush=True)
    compiler = Path(os.environ.get("PRUVC_RS",
                    REPO / "pruvc-rs/target/release" / f"pruvc{SUFFIX}")).resolve()
    print(f"Proof-enabled compiler: {compiler}", flush=True)

    def verify(directory):
        print(f"Build artifacts: {directory}", flush=True)
        for backend in BACKENDS:
            exe = build(directory / backend, compiler, backend)
            if backend == "rust":
                check(exe, "hand Rust", "hand", cases, payload)
            check(exe, f"verified {backend}", "port", cases, payload)

    if args.emit_dir:
        directory = args.emit_dir.resolve()
        directory.mkdir(parents=True, exist_ok=False)
        verify(directory)
    else:
        with tempfile.TemporaryDirectory(prefix="lmapagj_") as temp:
            verify(Path(temp))


if __name__ == "__main__":
    main()
