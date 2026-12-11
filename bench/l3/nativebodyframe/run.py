#!/usr/bin/env python3
"""Run the pinned JS and hand judge, then reproduce the byte-vector compiler gap."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto  # noqa: E402

MUTANTS = {
    "big_endian": ("to_le_bytes()", "to_be_bytes()"),
    "length_plus_four": ("(body.len() as u32)", "((body.len() + 4) as u32)"),
    "drop_last_byte": ("extend_from_slice(body)", "extend_from_slice(&body[..body.len().saturating_sub(1)])"),
}
PROBES = {
    "byte_vector": "pub fn bytes() -> Vec<u8> ! alloc { return vec_new::<u8>(); }",
    "fixed_header": """pub fn header_size(word: i64) -> i64 {
  let mut header: [u8; 4] = [0, 0, 0, 0];
  store_le(inout header, 0, word, 4);
  return len(header);
}""",
}


def run(*cmd, **kwargs):
    return subprocess.run(cmd, check=True, **kwargs)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--compiler", type=Path, default=REPO / "pruvc-rs/target/release/pruvc")
    parser.add_argument("--pin-only", action="store_true")
    args = parser.parse_args()
    oracle = ["node", HERE / "judge.mjs"]
    if args.lair_copy is not None:
        oracle += ["--lair-copy", args.lair_copy]
    if args.pin_only:
        run(*oracle, "--pin-only")
        return

    with tempfile.TemporaryDirectory(prefix="agu_", dir="/tmp") as temp:
        print(f"temporary directory: {temp}", flush=True)
        work = Path(temp)
        (work / "hand").mkdir()
        hand = HERE / "hand/nativebodyframe.rs"
        body = hand.read_text()
        shutil.copyfile(HERE / "harness.rs", work / "harness.rs")
        runners = []
        rustc = os.environ.get("RUSTC", "rustc")
        for name, source in [("hand", body), *((name, body.replace(*change)) for name, change in MUTANTS.items())]:
            (work / "hand/nativebodyframe.rs").write_text(source)
            exe = work / f"{name}_runner"
            run(rustc, "--edition=2021", "-O", "--cfg", "hand", work / "harness.rs", "-o", exe)
            label = name if name == "hand" else f"mutant:{name}"
            runners.append(f"{label}={exe}")

        for lane in ("rust", "llvm"):
            here = work / lane
            here.mkdir()
            bindings = here / "solution.rs"
            artifact = here / "gen.ll" if lane == "llvm" else bindings
            cmd = [args.compiler, HERE / "root.pruv", "--manifest", HERE / "pruv.json",
                   "--backend", lane, "-o", artifact]
            if lane == "llvm":
                cmd += ["--rust-bindings", bindings]
            compiled = subprocess.run(cmd, capture_output=True, text=True)
            print(f"{lane}/candidate: exit={compiled.returncode} {compiled.stdout}{compiled.stderr}", flush=True)
            if compiled.returncode == 0:
                shutil.copyfile(HERE / "harness.rs", here / "harness.rs")
                flags = [] if lane == "rust" else llvm_lto.bench_link_args(
                    os.environ.get("PRUV_CLANG", "clang"), artifact, REPO / "pruvc/runtime.c"
                )
                exe = here / "runner"
                run(rustc, "--edition=2021", "-O", here / "harness.rs", "-o", exe, *flags)
                runners.append(f"{lane}={exe}")
            for name, source in PROBES.items():
                probe = here / f"{name}.pruv"
                probe.write_text(source)
                checked = subprocess.run([args.compiler, probe, "--backend", lane, "-o", here / "out"],
                                         capture_output=True, text=True)
                print(f"{lane}/{name}: exit={checked.returncode} {checked.stdout}{checked.stderr}", flush=True)
        run(*oracle, "--runners", *runners)


if __name__ == "__main__":
    main()
