#!/usr/bin/env python3
"""Compare the pinned dirname and reproduce the native reverse-search gap."""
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
sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto

SEED = 0x41A10019
RANDOM = 20_000
FIXED = 19


def run(*argv, **kwargs):
    return subprocess.run(argv, check=True, timeout=240, **kwargs)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def judge(args):
    result = run(os.environ.get("NODE", "node"), HERE / "judge.mjs",
                 str(args.lair_copy or ""), args.lair, str(SEED), str(RANDOM),
                 stdout=subprocess.PIPE)
    rows = [row.split(b"\t") for row in result.stdout.splitlines()]
    if len(rows) != FIXED + RANDOM:
        raise RuntimeError(f"Expected {FIXED + RANDOM} judge rows, got {len(rows)}")
    inputs, expected = zip(*rows)
    corpus_hash = digest(b"\n".join(inputs))
    output_hash = digest(b"\n".join(expected))
    print(f"Corpus SHA-256 {corpus_hash}; full outputs SHA-256 {output_hash}", flush=True)
    return inputs, expected


def compare(work, rustc, label, inputs, expected, control=False, link=()):
    executable = work / "lane"
    cmd = [rustc, "--edition=2021", "-O", work / "harness.rs", "-o", executable, *link]
    if control:
        cmd += ["--cfg", "prefix_control"]
    run(*cmd)
    # Endpoints are oracle data for the isolated slicing control only.
    wire = b"".join(path + b"\t" + (str(len(prefix) // 2).encode() if control else b"") + b"\n"
                    for path, prefix in zip(inputs, expected))
    actual = run(executable, input=wire, stdout=subprocess.PIPE).stdout.splitlines()
    if len(actual) != len(expected):
        raise RuntimeError(f"{label}: expected {len(expected)} outputs, got {len(actual)}")
    empty_alias_misses = nonempty_alias_misses = 0
    first_miss = None
    for index, (row, want) in enumerate(zip(actual, expected)):
        prefix, alias = row.split(b"\t")
        if prefix != want or alias not in (b"0", b"1"):
            raise RuntimeError(f"{label} fixture {index}: expected {want!r}, got {row!r}")
        if alias == b"0":
            if first_miss is None:
                first_miss = index
            if prefix:
                nonempty_alias_misses += 1
            else:
                empty_alias_misses += 1
    print(f"{label}: {len(actual)} byte-exact, {empty_alias_misses} empty alias misses, "
          f"{nonempty_alias_misses} nonempty alias misses, first miss {first_miss}", flush=True)
    if nonempty_alias_misses or (label != "llvm prefix control" and empty_alias_misses):
        raise RuntimeError(f"{label}: unexpectedly lost source provenance")


def compiler_probe(compiler, source, backend, output, work, extra=()):
    return subprocess.run([compiler, source, "--backend", backend, "-o", output,
                           "--proof-cache", work / "proof", *extra], timeout=240,
                          stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)


def require_reverse_gap(compiler, source, backend, output, work, extra=()):
    result = compiler_probe(compiler, source, backend, output, work, extra)
    print(f"{backend}/{source.stem}: exit {result.returncode}\n{result.stdout.strip()}", flush=True)
    diagnostics = [json.loads(line) for line in result.stdout.splitlines() if line.startswith("{")]
    if result.returncode != 1 or not any(
        (entry.get("stage"), entry.get("code")) == ("type", "unknown_method")
        and "rfind" in json.dumps(entry) for entry in diagnostics
    ):
        raise RuntimeError("Expected the isolated reverse-search method diagnostic")


def show_hand_shape(rustc, work):
    asm = work / "hand.s"
    run(rustc, "--crate-type=lib", "--edition=2021", "-O", "--emit=asm", HERE / "hand.rs", "-o", asm)
    block = re.search(r"(?m)^\S*dirname\S*:\n(.*?)(?=^\s*\.cfi_endproc)", asm.read_text(), re.S | re.M)
    print("Optimized hand dirname:\n" + (block[0] if block else asm.read_text()), flush=True)


def show_control_shape(backend, binding, artifact):
    rust = binding.read_text()
    for match in re.finditer(r"(?m)^(?:pub )?fn \w*prefix_at\w*(?:<[^\n>]*>)?\(.*?^}", rust, re.S):
        print(f"{backend} prefix control:\n{match[0]}", flush=True)
    if backend == "llvm":
        for match in re.finditer(r"(?m)^define [^\n]*prefix_at[^\n]*\{\n.*?^}", artifact.read_text(), re.S):
            print(f"{backend} prefix control IR:\n{match[0]}", flush=True)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--lair", type=Path, default=Path.home() / "Projects/lair")
    cli.add_argument("--lair-copy", type=Path)
    cli.add_argument("--compiler", type=Path, default=REPO / "pruvc-rs/target/release/pruvc")
    cli.add_argument("--pin-only", action="store_true")
    cli.add_argument("--show-shape", action="store_true")
    args = cli.parse_args()
    inputs, expected = judge(args)
    if args.pin_only:
        return
    compiler = args.compiler.resolve()
    rustc = os.environ.get("RUSTC", "rustc")
    print(f"{platform.node()} {platform.system()} {platform.machine()}; "
          f"{run(rustc, '--version', stdout=subprocess.PIPE, text=True).stdout.strip()}; "
          f"release pruvc SHA-256 {digest(compiler.read_bytes())}", flush=True)
    with tempfile.TemporaryDirectory(prefix="pruv-aih-") as directory:
        work = Path(directory)
        print(f"Scratch (removed on exit): {work}", flush=True)
        binding = work / "lane.rs"
        shutil.copyfile(HERE / "harness.rs", work / "harness.rs")
        shutil.copyfile(HERE / "hand.rs", binding)
        compare(work, rustc, "hand Rust", inputs, expected)
        if args.show_shape:
            show_hand_shape(rustc, work)
        for backend in ("rust", "llvm"):
            artifact = binding if backend == "rust" else work / "lane.ll"
            extra = ("--rust-bindings", binding) if backend == "llvm" else ()
            require_reverse_gap(compiler, HERE / "root.pruv", backend, artifact, work,
                                ("--manifest", HERE / "pruv.json"))
            require_reverse_gap(compiler, HERE / "repro/reverse_search.pruv", backend, artifact, work)
            print(f"{backend}/dirname: 0 compared, {len(expected)} blocked by reverse search", flush=True)
            result = compiler_probe(compiler, HERE / "repro/borrow_prefix.pruv", backend, artifact, work, extra)
            if result.returncode:
                raise RuntimeError(f"{backend} prefix control: {result.stdout}")
            print(f"{backend} prefix control verified", flush=True)
            if args.show_shape:
                show_control_shape(backend, binding, artifact)
            link = llvm_lto.bench_link_args(os.environ.get("CLANG", "clang"), artifact,
                                           REPO / "pruvc/runtime.c", rustc=rustc) if backend == "llvm" else ()
            compare(work, rustc, f"{backend} prefix control", inputs, expected, control=True, link=link)


if __name__ == "__main__":
    main()
