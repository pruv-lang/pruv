#!/usr/bin/env python3
"""Check the pinned visibleColumns declaration and its borrowed-record port."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
COMMIT = "351386e5da2f1772219758259002f02ea099e1b4"
SOURCE = "src/renderer/md-table.ts"
SHA256 = "a532d2ef4e71055cd9759544988e236bd78dd530486b365fd7e84e58f595f544"


def pin(lair_copy):
    if lair_copy:
        blob = (lair_copy / SOURCE).read_bytes()
    else:
        lair = os.environ.get("LAIR_REPO", Path.home() / "Projects/lair")
        blob = subprocess.check_output(["git", "-C", lair, "show", f"{COMMIT}:{SOURCE}"])
    digest = hashlib.sha256(blob).hexdigest()
    if digest != SHA256:
        raise SystemExit(f"{SOURCE}: expected full SHA-256 {SHA256}, got {digest}")
    print(f"Pin {'copy' if lair_copy else 'git'} {COMMIT}:{SOURCE} SHA-256={digest}", flush=True)
    return blob


def compare(exe, cases):
    payload = "".join(data + "\n" for _, data, _ in cases)
    output = subprocess.check_output([exe], input=payload, text=True).splitlines()
    if len(output) != len(cases):
        raise SystemExit(f"Expected {len(cases)} results, got {len(output)}")
    for index, ((label, data, expected), actual) in enumerate(zip(cases, output)):
        if actual != expected:
            raise SystemExit(f"Hand mismatch {index} {label}: {data}, expected {expected}, got {actual}")
    print(f"JS/hand: {len(cases)} full counts agree", flush=True)


def probe(compiler, out):
    probe_dir = out / "repro"
    probe_dir.mkdir()
    (probe_dir / "root.pruv").write_bytes((HERE / "repro_record_slice.pruv").read_bytes())
    (probe_dir / "pruv.json").write_bytes((HERE / "pruv.json").read_bytes())
    for backend, fmt in (("rust", "rs"), ("llvm", "ll")):
        for name in ("root", "repro_record_slice"):
            project = HERE if name == "root" else probe_dir
            args = [compiler, project / "root.pruv", "--backend", backend,
                    "--manifest", project / "pruv.json", "--emit", fmt,
                    "--proof-cache", out / "proof", "--module-cache", out / "modules",
                    "-o", out / f"{name}.{fmt}"]
            check = subprocess.run(args, capture_output=True, text=True, check=False)
            diagnostic = (check.stderr + check.stdout).strip()
            print(f"{backend}/{name} exit={check.returncode}: {diagnostic}", flush=True)
            if check.returncode != 1:
                raise SystemExit(f"{backend}/{name}: record slice rejection changed")
            detail = json.loads(diagnostic)
            if (detail["stage"], detail["code"], detail["message"]) != (
                "type", "type_argument", "crate::Column cannot be an array element"
            ):
                raise SystemExit(f"{backend}/{name}: unexpected record slice diagnostic")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--pin-only", action="store_true")
    args = parser.parse_args()
    blob = pin(args.lair_copy)
    if args.pin_only:
        return
    compiler = os.environ.get("PRUVC_RS", REPO / "pruvc-rs/target/release/pruvc")
    rustc = os.environ.get("RUSTC", "rustc")
    with tempfile.TemporaryDirectory(prefix="tablecolumncount-") as directory:
        out = Path(directory)
        extracted = out / "visibleColumns.ts"
        extracted.write_bytes(b"\n".join(blob.splitlines()[25:32]) + b"\n")
        judged = subprocess.check_output([os.environ.get("NODE", "node"), HERE / "judge.mjs", extracted], text=True)
        cases = [line.split("\t") for line in judged.splitlines()]
        exe = out / "hand"
        subprocess.run([rustc, "--edition=2021", "-O", HERE / "harness.rs", "-o", exe], check=True)
        compare(exe, cases)
        probe(compiler, out)


if __name__ == "__main__":
    main()
