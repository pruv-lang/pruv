#!/usr/bin/env python3
"""Compare the pinned Lair memory divider and three native lanes on complete verdicts."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto

COMMIT = "bdec96293d22c7dbe69f647d5186e995d2643cc8"
SOURCE = "src/backend/migrate/memory-split.ts"
SHA256 = "6ab95ef12d62474ef3ac8c086031b13c2151cf4539a601382af2860f27e40d0c"
SEED = 0x41AD9E17
FIXED = 44
BACKENDS = ("rust", "llvm")
MUTANTS = {
    "accept-two": (
        "if len(units) < usize(3) {", "if len(units) < usize(2) {", "marker-2d-length-2",
    ),
    "mix-markers": (
        "return unit == first;",
        "return unit == first || unit == 45 || unit == 8211 || unit == 8212 || "
        "unit == 42 || unit == 61 || unit == 95;",
        "mixed-dashes",
    ),
    "drop-em-dash": (" || first == 8212", "", "marker-2014-length-3"),
}


def run(args, *, payload=None, check=True):
    command = list(map(str, args))
    result = subprocess.run(command, input=payload, capture_output=True, timeout=300)
    if check and result.returncode:
        output = (result.stdout + result.stderr).decode("utf-8", errors="replace")
        raise RuntimeError(f"{command[0]} exited {result.returncode}\n{output}")
    return result


def source_bytes(args):
    if args.lair_copy is None:
        lair = os.environ.get("LAIR_REPO", Path.home() / "Projects/lair")
        blob = run(["git", "-C", lair, "cat-file", "blob", f"{COMMIT}:{SOURCE}"]).stdout
        mode = "Git"
    else:
        blob = (args.lair_copy / SOURCE).read_bytes()
        mode = "--lair-copy"
    actual = hashlib.sha256(blob).hexdigest()
    if actual != SHA256:
        raise RuntimeError(f"{mode} {SOURCE}: SHA-256 {actual}, expected {SHA256}")
    print(f"{mode} full pin {COMMIT}:{SOURCE}: {actual}", flush=True)
    return blob


def build_host(directory, binding=None, link=()):
    rustc = os.environ.get("RUSTC", "rustc")
    command = [rustc, "--edition=2021", "-C", "opt-level=3", "-C", "target-cpu=native"]
    host = HERE / "harness.rs"
    if binding is not None:
        command += ["--cfg", "verified"]
        harness = host.read_text(encoding="utf-8")
        host = directory / "harness.rs"
        host.write_text(harness.replace("@GENERATED@", binding.as_posix()), encoding="utf-8")
    runner = directory / ("runner.exe" if os.name == "nt" else "runner")
    run([*command, host, "-o", runner, *link])
    return runner


def build_verified(directory, compiler, backend, source, *, verify=True, expected_reject=False):
    directory.mkdir()
    root = directory / "root.pruv"
    root.write_text(source, encoding="utf-8")
    manifest = directory / "pruv.json"
    manifest.write_bytes((HERE / "pruv.json").read_bytes())
    binding = directory / "generated.rs"
    artifact = directory / "generated.ll" if backend == "llvm" else binding
    command = [compiler, root, "--manifest", manifest, "--backend", backend, "-o", artifact]
    if backend == "llvm":
        command += ["--rust-bindings", binding]
    if not verify:
        command += ["--no-verify"]
    result = run(command, check=not expected_reject)
    if expected_reject:
        messages = [json.loads(line) for line in (result.stdout + result.stderr).splitlines()]
        if not result.returncode or not messages or any(
            (msg.get("stage"), msg.get("code")) != ("verify", "ensures") for msg in messages
        ):
            raise RuntimeError(f"expected a verification rejection, got {messages}")
        return None
    link = []
    if backend == "llvm":
        clang = os.environ.get("PRUV_CLANG", "clang")
        link = llvm_lto.bench_link_args(clang, artifact, REPO / "pruvc/runtime.c", native=True)
    return build_host(directory, binding, link)


def differences(runner, cases, payload):
    values = run([runner], payload=payload).stdout.splitlines()
    if len(values) != len(cases) or any(value not in (b"true", b"false") for value in values):
        raise RuntimeError(f"invalid native output: {len(values)} verdicts for {len(cases)} cases")
    return [case["name"] for value, case in zip(values, cases) if (value == b"true") != case["actual"]]


def judge(args, blob, work):
    file = work / "memory-split.ts"
    file.write_bytes(blob)
    cases = json.loads(run(["node", HERE / "judge.mjs", file, args.seed, args.random]).stdout)
    if len(cases) != FIXED + args.random:
        raise RuntimeError(f"unexpected case count: {len(cases)}")
    payload = "".join(" ".join(f"{unit:x}" for unit in case["units"]) + "\n" for case in cases).encode("ascii")
    print(f"oracle {platform.system()}: {FIXED} fixed + {args.random} seeded, seed {args.seed:#010x}", flush=True)
    return cases, payload


def check_mutants(work, compiler, backend, source, cases, payload):
    for name, (old, new, witness) in MUTANTS.items():
        if source.count(old) != 1:
            raise RuntimeError(f"non-unique mutation site for {name}")
        changed = source.replace(old, new, 1)
        directory = work / f"{backend}-{name}"
        proof_kill = name == "accept-two"
        if proof_kill:
            build_verified(directory, compiler, backend, changed, expected_reject=True)
            directory = work / f"{backend}-{name}-safe"
        runner = build_verified(directory, compiler, backend, changed, verify=not proof_kill)
        if witness not in differences(runner, cases, payload):
            raise RuntimeError(f"{backend}/{name} survived {witness}")
        proof = "verify/ensures and " if proof_kill else ""
        print(f"{backend}/{name} killed by {proof}{witness}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, help="root containing the pinned full Lair source")
    parser.add_argument("--pin-only", action="store_true", help="verify the full source digest and exit")
    parser.add_argument("--seed", type=lambda value: int(value, 0), default=SEED)
    parser.add_argument("--random", type=int, default=20_000, metavar="COUNT")
    args = parser.parse_args()
    if not 0 < args.seed <= 0xffffffff or args.random < 0:
        parser.error("seed must be a nonzero uint32 and count must be nonnegative")
    blob = source_bytes(args)
    if args.pin_only:
        return
    compiler = Path(os.environ.get("PRUVC_RS", REPO / "pruvc-rs/target/release/pruvc")).resolve()
    if not compiler.is_file():
        parser.error(f"release compiler unavailable: {compiler}")
    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    with tempfile.TemporaryDirectory(prefix="ahd_run_", dir="/tmp") as temp:
        work = Path(temp)
        cases, payload = judge(args, blob, work)
        hand = build_host(work)
        for name, runner in [("hand Rust", hand)] + [
            (f"verified {backend}", build_verified(work / backend, compiler, backend, source))
            for backend in BACKENDS
        ]:
            wrong = differences(runner, cases, payload)
            if wrong:
                raise RuntimeError(f"{name}: {len(wrong)} differences, first {wrong[:5]}")
            print(f"{name}: {len(cases)}/{len(cases)} full verdicts match", flush=True)
        for backend in BACKENDS:
            check_mutants(work, compiler, backend, source, cases, payload)


if __name__ == "__main__":
    main()
