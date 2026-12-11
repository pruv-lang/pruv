#!/usr/bin/env python3
"""Judge the pinned Lair leaf and its native implementations."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
PIN = "1f721b8cbb1aa173a92073f4153a8ff3426b502e"
SOURCE = "src/backend/migrate/markdown-file.ts"
SHA256 = "2601324e208a15b02313d6b8fcb0ff50ee90fb5b1d34311b6753fce30c19ebaf"
CASES = 20015
sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto


def run(*argv, check=True, **kwargs):
    return subprocess.run(argv, check=check, timeout=240, **kwargs)


def fixtures(args):
    if args.lair_copy:
        blob = (args.lair_copy / SOURCE).read_bytes()
    else:
        blob = run("git", "-C", args.lair, "show", f"{PIN}:{SOURCE}",
                   stdout=subprocess.PIPE).stdout
    digest = hashlib.sha256(blob).hexdigest()
    if digest != SHA256:
        raise RuntimeError(f"{SOURCE}: expected {SHA256}, got {digest}")
    mode = "copy" if args.lair_copy else "git"
    print(f"Oracle {mode}: {PIN}:{SOURCE} SHA-256 {digest}", flush=True)
    rows = run(os.environ.get("NODE", "node"), HERE / "judge.mjs",
               input=blob, stdout=subprocess.PIPE).stdout
    print(f"Fixture SHA-256: {hashlib.sha256(rows).hexdigest()}", flush=True)
    cases = [row.split(b"\t", 2) for row in rows.splitlines()]
    if len(cases) != CASES:
        raise RuntimeError(f"expected {CASES} oracle cases, got {len(cases)}")
    return cases


def compare(label, cases, source, scratch, link=()):
    rustc = os.environ.get("RUSTC", "rustc")
    exe = scratch / ("runner.exe" if os.name == "nt" else "runner")
    run(rustc, "--edition=2021", "-O", HERE / "harness.rs", "-o", exe, *link,
        env={**os.environ, "AIG_LANE_SOURCE": str(source)})
    payload = b"".join(hex_bytes + b"\n" for _, hex_bytes, _ in cases)
    outputs = run(exe, input=payload, stdout=subprocess.PIPE).stdout.splitlines()
    if len(outputs) != len(cases):
        raise RuntimeError(f"{label}: expected {len(cases)} outputs, got {len(outputs)}")
    for actual, (name, _, want) in zip(outputs, cases):
        if actual != want:
            raise RuntimeError(f"{label}/{name.decode()}: expected {want!r}, got {actual!r}")
    print(f"{label}: {len(outputs)} complete integers agree, 0 excluded", flush=True)


def compile_lane(compiler, source, backend, scratch):
    binding = scratch / "lane.rs"
    artifact = scratch / "lane.ll" if backend == "llvm" else binding
    command = [compiler, source, "--backend", backend, "-o", artifact]
    if source == HERE / "root.pruv":
        command += ["--manifest", HERE / "pruv.json"]
    if backend == "llvm":
        command += ["--rust-bindings", binding]
    result = run(*command, check=False, capture_output=True, text=True)
    return result, artifact, binding


def show_shape(artifact, function):
    print(f"Entry evidence for {function} in {artifact.name}:", flush=True)
    lines = artifact.read_text(encoding="utf-8").splitlines()
    active = False
    for line in lines:
        if re.search(r"^(?:pub .*fn |fn |define ).*" + re.escape(function), line):
            active = True
        if active:
            print(line, flush=True)
        if active and line == "}":
            active = False


def check_lanes(compiler, cases, scratch):
    hand = HERE / "hand/mdreplacementcount.rs"
    compare("hand Rust", cases, hand, scratch)
    blocked = False
    for backend in ("rust", "llvm"):
        lane_dir = scratch / backend
        lane_dir.mkdir()
        result, artifact, binding = compile_lane(compiler, HERE / "root.pruv", backend, lane_dir)
        diagnostics = result.stdout + result.stderr
        if result.returncode:
            try:
                diagnostic = json.loads(diagnostics)
            except json.JSONDecodeError:
                diagnostic = {}
            if (not isinstance(diagnostic, dict)
                    or (diagnostic.get("stage"), diagnostic.get("code")) != ("type", "unknown_method")
                    or diagnostic.get("message") != "type 'str' has no method 'matches'"):
                raise RuntimeError(f"unexpected {backend} rejection:\n{diagnostics}")
            print(f"{backend}: {len(cases)} entry results blocked\n{diagnostics}", flush=True)
            probe = lane_dir / "probe"
            probe.mkdir()
            result, artifact, binding = compile_lane(
                compiler, HERE / "repro/borrow_length.pruv", backend, probe,
            )
            if result.returncode:
                raise RuntimeError(f"{backend} entry probe failed:\n{result.stdout}{result.stderr}")
            show_shape(artifact, "decoded_byte_length")
            blocked = True
            continue
        show_shape(artifact, "replacement_count")
        link = ()
        if backend == "llvm":
            rustc = os.environ.get("RUSTC", "rustc")
            clang = os.environ.get("PRUV_CLANG") or shutil.which("clang") or "clang"
            link, error = llvm_lto.host_objects(
                rustc, clang, artifact, REPO / "pruvc/runtime.c", lane_dir, "port",
            )
            if error:
                raise RuntimeError(error)
        compare(f"verified release {backend}", cases, binding, lane_dir, link)
    return 2 if blocked else 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--lair", type=Path, help="Git checkout with the pinned Lair commit")
    source.add_argument("--lair-copy", type=Path, help="root containing the complete pinned source file")
    parser.add_argument("--oracle-only", action="store_true")
    parser.add_argument("--pruvc", type=Path, default=REPO / "pruvc-rs/target/release/pruvc")
    args = parser.parse_args()
    cases = fixtures(args)
    if args.oracle_only:
        return 0
    print(f"Machine: {platform.node()} {platform.system()} {platform.machine()}", flush=True)
    run(os.environ.get("RUSTC", "rustc"), "--version")
    print(f"Compiler SHA-256: {hashlib.sha256(args.pruvc.read_bytes()).hexdigest()}", flush=True)
    with tempfile.TemporaryDirectory(prefix="lmapaig-") as temp:
        scratch = Path(temp)
        print(f"Scratch: {scratch}", flush=True)
        return check_lanes(args.pruvc.resolve(), cases, scratch)


if __name__ == "__main__":
    sys.exit(main())
