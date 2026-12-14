#!/usr/bin/env python3
"""Compare the pinned Lair cut with hand Rust and both verified Pruv backends."""

import argparse
from collections import Counter
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto

COMMIT = "fc7754176"
SOURCE = "src/desktop/message-box.ts"
SHA256 = "3dcb4ade91dfa6b022466a15393d3f181cd01f3d47f9f300126efbf0a2fec9fb"
CUT = (9, 173)


def run(args, **kwargs):
    result = subprocess.run(list(map(str, args)), capture_output=True, timeout=240, **kwargs)
    if result.returncode:
        raise SystemExit(f"{args[0]} failed ({result.returncode}):\n{result.stderr}\n{str(result.stdout)[:1000]}")
    return result


def extract(lair_copy, destination):
    lair = Path(os.environ.get("LAIR_REPO", Path.home() / "Projects/lair"))
    blob = ((lair_copy / SOURCE).read_bytes() if lair_copy
            else run(["git", "-C", lair, "show", f"{COMMIT}:{SOURCE}"]).stdout)
    digest = hashlib.sha256(blob).hexdigest()
    if digest != SHA256:
        raise SystemExit(f"{SOURCE}: expected whole SHA-256 {SHA256}, got {digest}")
    print(f"Oracle {COMMIT}:{SOURCE} SHA-256 {digest}", flush=True)
    lines = blob.decode("utf-8").splitlines()
    start, end = CUT
    destination.write_text("\n".join(lines[start - 1:end]) + "\n", encoding="utf-8")


def build(backend, out, compiler, rustc):
    out.mkdir()
    root = HERE / "root.pruv"
    manifest = root.with_name("pruv.json")
    flags = []
    if backend == "llvm":
        # SPEC R-6z1-7c does not include usize fields in a mixed f64 return.
        # Keep the original implementation private so only settlement is linked.
        source = root.read_text(encoding="utf-8")
        if source.count("pub fn choices(") != 1:
            raise SystemExit("expected one choices entry declaration")
        root = out / root.name
        root.write_text(source.replace("pub fn choices(", "fn choices("), encoding="utf-8")
        manifest = out / manifest.name
        shutil.copyfile(HERE / manifest.name, manifest)
    else:
        flags += ["--cfg", "pruv_choices"]
    binding, ir = out / "solution.rs", out / "solution.ll"
    cmd = [compiler, root, "--manifest", manifest,
           "--backend", backend, "--proof-cache", out / "proof", "--module-cache", out / "modules"]
    if backend == "rust":
        cmd += ["--emit", "rs", "-o", binding]
    else:
        cmd += ["--emit", "ll", "-o", ir, "--rust-bindings", binding]
    run(cmd, text=True)
    link = []
    if backend == "llvm":
        link = llvm_lto.bench_link_args(os.environ.get("CLANG", "clang"), ir,
                                       REPO / "pruvc/runtime.c", rustc=rustc, native=True)
    harness = (HERE / "harness.rs").read_text(encoding="utf-8")
    hand = HERE / "hand" / (HERE.name + ".rs")
    main = out / "main.rs"
    main.write_text(harness.replace("@SOL@", str(binding)).replace("@HAND@", str(hand)),
                    encoding="utf-8")
    exe = out / "runner"
    run([rustc, "--edition=2021", "-O", "-C", "target-cpu=native", "-C", "panic=abort",
         main, "-o", exe, *flags, *link], text=True)
    return exe



def compare(backend, exe, rows):
    payload = "".join(data + "\n" for _, data, _ in rows)
    outputs = run([exe], text=True, input=payload).stdout.splitlines()
    if len(outputs) != len(rows):
        raise SystemExit(f"{backend}: expected {len(rows)} rows, got {len(outputs)}")
    counts = Counter()
    differences = Counter()
    for (label, data, expected), output in zip(rows, outputs):
        group = "seeded" if label == "seeded" else "fixed"
        expected_config = data.split(" ", 1)[0]
        expected_start, expected_verdicts = expected.split(" ", 1)
        hand, port = output.split("\t")
        for lane, actual in [("hand", hand), (backend, port)]:
            config, trace = actual.split("|", 1)
            start, verdicts = trace.split(" ", 1)
            if lane == "llvm":
                expected_marker = "-" if expected_start == "-" else "unported"
                if config != "unported" or start != expected_marker:
                    raise SystemExit(f"{label}: LLVM unexpectedly reported a choices entry")
                counts[(lane, "choices", group, "excluded")] += 1
            else:
                counts[(lane, "choices", group, "compared")] += 1
                if config != expected_config or start != expected_start:
                    differences[(lane, "choices")] += 1
                    if sum(differences.values()) <= 5:
                        print(f"DIFF {lane} {label} choices {expected_config}/{expected_start} vs {config}/{start}")
            counts[(lane, "settlement", group, "compared")] += 1
            if verdicts != expected_verdicts:
                differences[(lane, "settlement")] += 1
                if sum(differences.values()) <= 5:
                    print(f"DIFF {lane} {label} {data[:140]}\n  {expected_verdicts}\n  {verdicts}", flush=True)
    print(f"{backend} rows: {dict(counts)}; differences={dict(differences)}", flush=True)
    return not differences


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--oracle-only", action="store_true", help="verify the full pin and run JS witnesses")
    args = parser.parse_args()
    compiler = os.environ.get("PRUVC_RS", str(REPO / "pruvc-rs/target/release/pruvc"))
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or str(Path.home() / ".cargo/bin/rustc")
    with tempfile.TemporaryDirectory(prefix="lmap_dialoganswer_") as work:
        out = Path(work)
        extracted = out / "source.ts"
        extract(args.lair_copy, extracted)
        judged = run([os.environ.get("NODE", "node"), HERE / "judge.mjs", extracted], text=True)
        print(judged.stderr, end="", flush=True)
        rows = [line.split("\t") for line in judged.stdout.splitlines()]
        counts = Counter("seeded" if label == "seeded" else "fixed" for label, _, _ in rows)
        print(f"Oracle rows: {dict(counts)}", flush=True)
        if counts["seeded"] != 20000:
            raise SystemExit("wrong seeded case count")
        if args.oracle_only:
            return
        passed = []
        for backend in ("rust", "llvm"):
            exe = build(backend, out / backend, compiler, rustc)
            passed.append(compare(backend, exe, rows))
        if not all(passed):
            raise SystemExit("correctness comparison failed")


if __name__ == "__main__":
    main()
