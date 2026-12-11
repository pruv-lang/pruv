#!/usr/bin/env python3
"""Judge the project panel visibility port with a pinned Node oracle."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

LAIR_COMMIT = "fc7754176"
LAIR_SOURCE = "src/renderer/project-panel.ts"
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto  # noqa: E402


def run(command, *, cwd=HERE, payload=None):
    command = list(map(str, command))
    result = subprocess.run(command, cwd=cwd, input=payload, text=True,
                            encoding="utf-8", capture_output=True, timeout=180)
    if result.returncode:
        raise RuntimeError(f"{command!r} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result.stdout


def build(lane, work, show_shape):
    out = work / lane
    out.mkdir()
    rustc = os.environ.get("RUSTC", "rustc")
    shutil.copyfile(HERE / "harness.rs", out / "harness.rs")
    flags = []
    if lane == "hand":
        shutil.copytree(HERE / "hand", out / "hand")
        flags = ["--cfg", "hand_only"]
    else:
        compiler = os.environ.get("PRUVC_RS", REPO / "pruvc-rs/target/release/pruvc")
        source = (HERE / "root.pruv").read_text()
        if lane == "llvm":
            # Keep the core at its original signature. Export only the test bridge.
            assert source.count("pub fn visibility(") == 1
            source = source.replace("pub fn visibility(", "fn visibility(")
            source += "\n" + (HERE / "llvm_bridge.pruv").read_text()
        (out / "root.pruv").write_text(source)
        shutil.copyfile(HERE / "pruv.json", out / "pruv.json")
        command = [compiler, "root.pruv", "--manifest", "pruv.json", "--backend", lane,
                   "--proof-cache", work / "proof", "--module-cache", work / "modules"]
        if lane == "llvm":
            run(command + ["--emit", "ll", "-o", "solution.ll", "--rust-bindings", "solution.rs"], cwd=out)
            flags = ["--cfg", "llvm_bridge"]
            flags += llvm_lto.bench_link_args(os.environ.get("CLANG", "clang"), out / "solution.ll",
                                             REPO / "pruvc/runtime.c", rustc=rustc)
            print(f"llvm link: {'ThinLTO' if 'linker-plugin-lto' in ' '.join(flags) else 'objects'}",
                  flush=True)
        else:
            run(command + ["--emit", "rs", "-o", "solution.rs"], cwd=out)
        if show_shape:
            rs = (out / "solution.rs").read_text()
            functions = re.findall(r"(?m)^(?:pub )?fn [^\n]*(?:visibility|decide)[^\n]*\{\n.*?^\}", rs, re.S | re.M)
            pair = re.search(r"(?m)^pub struct Visibility[^\n]*", rs)
            print(f"{lane} binding and core:\n{pair.group()}\n" + "\n".join(functions), flush=True)
            if lane == "llvm":
                ir = (out / "solution.ll").read_text()
                functions = re.findall(r"^define [^\n]*(?:visibility|decide)[^\n]*\{\n.*?^\}", ir, re.S | re.M)
                print("%pruv_t_Visibility = type { i1, i1 }" if re.search(
                    r"^%pruv_t_Visibility = type \{ i1, i1 \}", ir, re.M) else "Unexpected pair layout",
                    flush=True)
                print("\n".join(functions), flush=True)
    exe = out / "runner"
    run([rustc, "--edition=2021", "-O", "harness.rs", "-o", exe, *flags], cwd=out)
    return exe


def compare(lane, exe, cases, payload):
    layout = run([exe, "--layout"]).strip()
    if layout != "2 1 0 1":
        raise RuntimeError(f"{lane}: unexpected size, alignment, tail offset, More offset: {layout}")
    actual = run([exe], payload=payload).splitlines()
    if len(actual) != len(cases):
        raise RuntimeError(f"{lane}: got {len(actual)} results for {len(cases)} cases")
    for cs, flags in zip(cases, actual):
        if flags != cs["expected"]:
            raise RuntimeError(f'{lane}: {cs["label"]}, input {cs["input"]}, expected {cs["expected"]}, got {flags}')
    print(f"{lane}: {len(cases)} exact comparisons, 0 differences, 0 exclusions, pair layout {layout}",
          flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, help=f"directory containing {LAIR_SOURCE}")
    parser.add_argument("--seed", type=int, default=246)
    parser.add_argument("--random", type=int, default=20_000)
    parser.add_argument("--lane", choices=("js", "hand", "rust", "llvm"))
    parser.add_argument("--show-shape", action="store_true")
    args = parser.parse_args()
    if not 0 <= args.seed <= 0xffffffff or args.random < 0:
        parser.error("an unsigned 32-bit seed and a non-negative random case count are required")

    copy = args.lair_copy.resolve() if args.lair_copy else ""
    data = json.loads(run(["node", HERE / "judge.mjs", copy, args.seed, args.random]))
    cases = data["cases"]
    payload = "".join(cs["input"] + "\n" for cs in cases)
    corpus = "".join(cs["input"] + " => " + cs["expected"] + "\n" for cs in cases)
    digest = hashlib.sha256(corpus.encode("ascii")).hexdigest()
    print(f'JS {data["commit"]} {data["path"]} SHA-256 {data["sha"]}; '
          f'{data["fixed"]} fixed + {args.random} seeded, seed {args.seed}, corpus SHA-256 {digest}',
          flush=True)
    for name, witness in data["killed"]:
        print(f"mutant killed: {name} ({witness})", flush=True)
    if args.lane != "js":
        with TemporaryDirectory(prefix="lmapagi-projectoverflow-") as tmp:
            for lane in (args.lane,) if args.lane else ("hand", "rust", "llvm"):
                compare(lane, build(lane, Path(tmp), args.show_shape), cases, payload)


if __name__ == "__main__":
    main()
