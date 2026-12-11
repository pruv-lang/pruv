#!/usr/bin/env python3
"""Compare the pinned Lair cut with hand Rust and both verified Pruv backends."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]

COMMIT = "fc7754176"
SOURCE = "src/renderer/browser-agent-pointer.ts"
SHA256 = "3514c76e91448d1fa8f8e0e9d4f7233516eb99751b4e08be34627343059dbcd7"
CUTS = (((8, 19), (33, 129)),)

MUTANTS = (
    ("shared-axis-scale", "y: size.h / size.page_h", "y: size.w / size.page_w"),
    ("box-uses-cursor-clamp", "bounds.at.x * scale.x", "clamp_to(bounds.at.x * scale.x, 1e9)"),
    ("missing-minimum-extent", "w: min_extent(bounds.w * scale.x)", "w: js_round(bounds.w * scale.x)"),
    ("resize-from-display-coordinates", "project(last.at, dimensions, scale)",
     "project(match previous.shown_at { Some(stale) => stale, None => last.at }, dimensions, scale)"),
)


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
    chunks = ["\n".join(line for start, end in ranges for line in lines[start - 1:end])
              for ranges in CUTS]
    destination.write_text("\n// --- judge cut ---\n".join(chunks), encoding="utf-8")


def build(out, compiler, rustc, root=HERE / "root.pruv"):
    out.mkdir()
    binding = out / "solution.rs"
    cmd = [compiler, root, "--manifest", root.with_name("pruv.json"),
           "--backend", "rust", "--proof-cache", out / "proof", "--module-cache", out / "modules"]
    run(cmd + ["--emit", "rs", "-o", binding], text=True)
    harness = (HERE / "harness.rs").read_text(encoding="utf-8")
    hand = HERE / "hand" / (HERE.name + ".rs")
    main = out / "main.rs"
    main.write_text(harness.replace("@SOL@", str(binding)).replace("@HAND@", str(hand)),
                    encoding="utf-8")
    exe = out / "runner"
    run([rustc, "--edition=2021", "-O", "-C", "target-cpu=native", "-C", "panic=abort",
         main, "-o", exe], text=True)
    return exe


def check_llvm_gap(out, compiler):
    root = HERE / "root.pruv"
    cmd = [compiler, root, "--manifest", root.with_name("pruv.json"), "--backend", "llvm",
           "--emit", "ll", "-o", out / "unavailable.ll", "--rust-bindings", out / "unavailable.rs",
           "--proof-cache", out / "llvm-proof", "--module-cache", out / "llvm-modules"]
    result = subprocess.run(list(map(str, cmd)), capture_output=True, text=True, timeout=240)
    if result.returncode == 0:
        raise SystemExit("LLVM now accepts the preserved entry shape. Add the LLVM comparison.")
    for line in (result.stderr + result.stdout).splitlines():
        try:
            diagnostic = json.loads(line)
        except json.JSONDecodeError:
            continue
        if diagnostic.get("stage") == "codegen" and diagnostic.get("code") == "unsupported_type":
            if "f64 (P18a)" in diagnostic.get("message", ""):
                print(f"LLVM entry unavailable: {line}", flush=True)
                return
    raise SystemExit(f"unexpected LLVM diagnostic ({result.returncode}):\n{result.stderr}{result.stdout}")


def rows_from(exe, rows):
    output = run([exe], text=True, input="".join(row[1] + "\n" for row in rows)).stdout.splitlines()
    if len(output) != len(rows):
        raise SystemExit(f"expected {len(rows)} outputs, got {len(output)}")
    return [line.split("\t") for line in output]


def compare(exe, cases):
    for index, ((label, input_, expected), (hand, port)) in enumerate(zip(cases, rows_from(exe, cases)), 1):
        if hand != expected or port != expected:
            raise SystemExit(f"mismatch {index}, {label}, {input_}:\n"
                             f"expected {expected}\nhand {hand}\nport {port}")
    fixed = sum(row[0] != "seeded" for row in cases)
    print(f"oracle/hand/release Rust: {fixed} fixed + {len(cases) - fixed} seeded, 0 excluded; "
          f"LLVM {len(cases)} excluded (R-6z1-7d)", flush=True)


def check_mutants(cases, out, compiler, rustc):
    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    fixed = [row for row in cases if row[0] != "seeded"]
    for name, before, after in MUTANTS:
        if source.count(before) != 1:
            raise SystemExit(f"{name}: expected one mutation site")
        folder = out / name
        folder.mkdir()
        root = folder / "root.pruv"
        root.write_text(source.replace(before, after), encoding="utf-8")
        shutil.copyfile(HERE / "pruv.json", folder / "pruv.json")
        exe = build(folder / "build", compiler, rustc, root)
        witness = None
        for (label, _, expected), (hand, port) in zip(fixed, rows_from(exe, fixed)):
            if hand != expected:
                raise SystemExit(f"{name}: hand differs from oracle on {label}")
            if port != expected and witness is None:
                witness = label
        if witness is None:
            raise SystemExit(f"{name} survived")
        print(f"Pruv release Rust mutant {name}: killed by {witness}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--oracle-only", action="store_true")
    args = parser.parse_args()
    compiler = os.environ.get("PRUVC_RS", str(REPO / "pruvc-rs/target/release/pruvc"))
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or str(Path.home() / ".cargo/bin/rustc")
    with tempfile.TemporaryDirectory(prefix="afiafj_afj_", dir="/tmp") as work:
        out = Path(work)
        print(f"Scratch {out}", flush=True)
        extracted = out / "source.ts"
        extract(args.lair_copy, extracted)
        judged = run([os.environ.get("NODE", "node"), HERE / "judge.mjs", extracted], text=True)
        print(judged.stderr, end="", flush=True)
        if not args.oracle_only:
            cases = [line.split("\t") for line in judged.stdout.splitlines()]
            check_llvm_gap(out, compiler)
            compare(build(out / "rust", compiler, rustc), cases)
            check_mutants(cases, out, compiler, rustc)


if __name__ == "__main__":
    main()
