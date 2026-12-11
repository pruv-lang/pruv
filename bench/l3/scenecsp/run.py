#!/usr/bin/env python3
"""Judge the scene policy against pinned JavaScript and independent hand Rust."""

import argparse
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto

REVISION = "3ecb85021f435c41d8a8c5bc25848120702037f6"
SOURCE = "src/host/theme-stream.ts"
SHA256 = "04b72c0a5704b6c7e6578bf448c473510d319d484dd01ebf0fc36ccecb5f1b91"
APPEND = "    out = string_push_str(move out, "
MUTANTS = {
    "omitted-substitution": (
        APPEND + 'source);\n' + APPEND + '"; img-src ");',
        APPEND + '"; img-src ");',
    ),
    "misplaced-media-token": (
        APPEND + '" data: blob:; media-src ");\n' + APPEND + "source);\n"
        + APPEND + '" blob:; font-src ");',
        APPEND + '" data: blob:; media-src blob: ");\n' + APPEND + "source);\n"
        + APPEND + '"; font-src ");',
    ),
    "altered-final-directive": ("sandbox allow-scripts", "sandbox allow-scriptz"),
}


def run(command, payload=None, check=True):
    result = subprocess.run(list(map(str, command)), input=payload, capture_output=True, timeout=240)
    if check and result.returncode:
        raise SystemExit(f"{command[0]} exited {result.returncode}:\n"
                         + (result.stderr + result.stdout[:2048]).decode("utf-8", "replace"))
    return result


def oracle(copy, work):
    node = os.environ.get("NODE", "node")
    if copy:
        mode = "copy"
        blob = (copy / SOURCE).read_bytes()
    else:
        mode = "git"
        repo = os.environ.get("LAIR_REPO", Path.home() / "Projects/lair")
        blob = run(["git", "-C", repo, "show", f"{REVISION}:{SOURCE}"]).stdout
    digest = hashlib.sha256(blob).hexdigest()
    if digest != SHA256:
        raise SystemExit(f"{SOURCE}: expected whole SHA-256 {SHA256}, got {digest}")
    lines = blob.decode("utf-8").splitlines(keepends=True)
    declaration = "".join(lines[15:18])
    extract = work / "oracle.js"
    extract.write_text(declaration.replace("export function sceneCsp(source: string): string",
                                           "function sceneCsp(source)", 1), encoding="utf-8")
    judged = run([node, HERE / "judge.mjs", extract])
    print(f"Oracle {mode} {REVISION}:{SOURCE} SHA-256 {digest}", flush=True)
    print(f"Node {run([node, '--version']).stdout.decode().strip()}; "
          f"fixture/output SHA-256 {hashlib.sha256(judged.stdout).hexdigest()}", flush=True)
    print(judged.stderr.decode().strip(), flush=True)
    return [row.split(b"\t") for row in judged.stdout.splitlines()]


def build(work, backend, source, compiler, rustc, clang, verify=True):
    work.mkdir(exist_ok=True)
    root = work / "root.pruv"
    root.write_text(source, encoding="utf-8")
    manifest = work / "pruv.json"
    shutil.copyfile(HERE / "pruv.json", manifest)
    binding = work / "port.rs"
    artifact = work / "port.ll" if backend == "llvm" else binding
    cmd = [compiler, root, "--manifest", manifest, "--backend", backend, "-o", artifact]
    if backend == "llvm":
        cmd += ["--rust-bindings", binding]
    if not verify:
        cmd += ["--no-verify"]
    emitted = run(cmd, check=False)
    if emitted.returncode:
        log = (emitted.stderr + emitted.stdout).decode("utf-8")
        if verify and log.strip():
            try:
                diagnostics = [json.loads(line) for line in log.splitlines() if line.strip()]
            except json.JSONDecodeError:
                diagnostics = []
            if diagnostics and all(isinstance(diag, dict) and diag.get("stage") == "verify"
                                   for diag in diagnostics):
                return None, sorted({diag["code"] for diag in diagnostics})
        raise SystemExit(f"{backend} compiler failed:\n{log}")
    link = llvm_lto.bench_link_args(clang, artifact, REPO / "pruvc/runtime.c",
                                   rustc=rustc) if backend == "llvm" else []
    main = work / "harness.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                    .replace("@HAND@", str(HERE / "hand/scenecsp.rs"))
                    .replace("@PORT@", str(binding)), encoding="utf-8")
    exe = work / "runner"
    run([rustc, "--edition=2021", "-O", main, "-o", exe, *link])
    return exe, []


def compare(exe, cases):
    payload = b"".join(source + b"\n" for _, source, _ in cases)
    rows = run([exe], payload).stdout.splitlines()
    if len(rows) != len(cases):
        raise SystemExit(f"{exe}: expected {len(cases)} outputs, got {len(rows)}")
    differences = []
    for (name, _, expected), row in zip(cases, rows):
        hand, port = row.split(b"\t")
        if hand != expected:
            raise SystemExit(f"hand/oracle mismatch on {name.decode()}")
        if port != expected:
            differences.append(name.decode())
    return differences


def emitted_shape(work):
    rust = (work / "rust/port.rs").read_text(encoding="utf-8")
    llvm = (work / "llvm/port.ll").read_text(encoding="utf-8")
    print("Generated Rust formatter entry and body")
    for function in re.findall(r"^(?:pub )?fn scene_csp\w*\(.*?^}", rust, re.M | re.S):
        print(function, flush=True)
    print("Generated LLVM formatter definitions, calls and comparisons")
    for signature, body in re.findall(r"^define ([^\n]*scene_csp[^\n]*)\n(.*?)^}", llvm, re.M | re.S):
        calls = Counter(re.findall(r"\bcall\b[^\n]*?@([^\s(]+)\(", body))
        copies = [line.strip() for line in body.splitlines() if "call" in line and "memcpy" in line]
        print(f"{signature}: calls={dict(calls)}, icmp={body.count(' icmp ')}", flush=True)
        for copy in copies:
            print(copy, flush=True)
    print("Generated LLVM Rust binding")
    binding = (work / "llvm/port.rs").read_text(encoding="utf-8")
    for function in re.findall(r"^pub fn scene_csp\w*\(.*?^}", binding, re.M | re.S):
        print(function, flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--oracle-only", action="store_true")
    parser.add_argument("--show-shape", action="store_true", help="print the generated formatter structure")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="pruv-lmapaik-") as tmp:
        work = Path(tmp)
        print(f"Scratch {work}", flush=True)
        cases = oracle(args.lair_copy, work)
        if args.oracle_only:
            return
        compiler = Path(os.environ.get("PRUVC_RS", REPO / "pruvc-rs/target/release/pruvc")).resolve()
        rustc = os.environ.get("RUSTC", "rustc")
        clang = os.environ.get("CLANG", "clang")
        print(f"Checkout {run(['git', 'rev-parse', 'HEAD']).stdout.decode().strip()}; "
              f"release compiler SHA-256 {hashlib.sha256(compiler.read_bytes()).hexdigest()}; "
              f"{run([rustc, '--version']).stdout.decode().strip()}", flush=True)
        llvm_plan = llvm_lto.plan(rustc, clang)
        print(f"LLVM link: {llvm_plan.get('reason') or 'ThinLTO ' + llvm_plan['clang']}", flush=True)
        source = (HERE / "root.pruv").read_text(encoding="utf-8")
        fixed = [case for case in cases if not case[0].startswith(b"seeded-")]
        for backend in ("rust", "llvm"):
            exe, diagnostics = build(work / backend, backend, source, compiler, rustc, clang)
            if diagnostics:
                raise SystemExit(f"{backend} proof rejected: {diagnostics}")
            differences = compare(exe, cases)
            if differences:
                raise SystemExit(f"{backend}/oracle mismatch on {differences[0]}")
            print(f"{backend}: JS / hand / verified port {len(cases)}/{len(cases)} full outputs", flush=True)
            for name, (before, after) in MUTANTS.items():
                if source.count(before) != 1:
                    raise SystemExit(f"{name}: expected one mutation site")
                mutant = source.replace(before, after)
                mutation_dir = work / f"{backend}-{name}"
                exe, diagnostics = build(mutation_dir, backend, mutant, compiler, rustc, clang)
                if diagnostics:
                    exe, _ = build(mutation_dir, backend, mutant, compiler, rustc, clang, verify=False)
                differences = compare(exe, fixed)
                if not differences:
                    raise SystemExit(f"{backend}: {name} survived")
                proof = ", ".join(diagnostics) if diagnostics else "proof accepted"
                print(f"{backend}: killed {name} on {differences[0]} "
                      f"({len(differences)}/{len(fixed)} fixed; {proof})", flush=True)
        if args.show_shape:
            emitted_shape(work)


if __name__ == "__main__":
    main()
