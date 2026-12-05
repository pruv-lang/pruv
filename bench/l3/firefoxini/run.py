#!/usr/bin/env python3
"""Compare the hand port and compiler outputs with the pinned Lair oracle."""
import argparse
import json
import os
from pathlib import Path
import re
from difflib import unified_diff
import shutil
from statistics import median
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
HAND = HERE / "hand/firefoxini.rs"
CELLS = {"M": 100_000, "L": 2_000}
MUTANTS = {
    "ignore-relative-key": ('"IsRelative"', '"IsRelativE"'),
    "ignore-install": ('"Install"', '"Ignored"'),
    "empty-name": ("if name.start < name.end {", "if name.start == name.end {"),
    "zero-is-relative": ("{ 0 } else { 1 };", "{ 1 } else { 0 };"),
    "wrong-default-match": ("if bytes_equal(b, start, end, b, first, last)",
                            "if !bytes_equal(b, start, end, b, first, last)"),
}


def run(cmd, env, payload=None, check=True, cwd=HERE):
    result = subprocess.run([str(arg) for arg in cmd], cwd=cwd, env=env, input=payload,
                            text=True, encoding="utf-8", capture_output=True, timeout=600)
    if check and result.returncode:
        raise RuntimeError(f"{cmd[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def structure(hand, source):
    source = re.sub(r"^pred fn .*?^}\n", "", source, flags=re.M | re.S)
    source = re.sub(r"^\s*(?:requires|ensures|invariant|decreases|assert)\b[^\n]*",
                    "", source, flags=re.M)
    source = source.replace("! alloc", "")
    source = source.replace("text: str", "text: &str")
    head, entry = source.split("pub fn firefox_profiles", 1)
    entry = entry.replace("-> Vec<i64>  {", "-> Vec<i64> {")
    entry = re.sub(r"(\{\n)(\s+let mut entries:)", r"\1    let b = text.as_bytes();\n\2", entry, count=1)
    entry = re.sub(r"\btext(?=[,\[]|\))", "b", entry).replace("b.as_bytes()", "text.as_bytes()")
    source = head + "pub fn firefox_profiles" + entry
    source = re.sub(r"\b(a|b): str", r"\1: &[u8]", source)
    source = re.sub(r'"([A-Za-z0-9]+)"', r'"\1".as_bytes()', source)
    source = re.sub(r"usize\(len\((\w+)\)\)|len\((\w+)\)",
                    lambda m: (m[1] or m[2]) + ".len()", source)
    source = source.replace("first: usize, last: usize) -> Span", "mut start: usize, mut end: usize) -> Span")
    source = re.sub(r"    let mut start: usize = first;\n    let mut end: usize = last;\n", "", source)
    source = source.replace("take prior: Vec<i64>", "mut out: Vec<i64>")
    source = re.sub(r"    let mut out: Vec<i64> = move prior;\n", "", source)
    source = re.sub(r"\b(value|name): Span(?=[,)])", r"\1: &Span", source)
    source = source.replace("defaults: Vec<i64>)", "defaults: &Vec<i64>)")
    source = re.sub(r"flush\(move (\w+), ([25]), (\w+), name,", r"flush(\1, \2, &\3, &name,", source)
    source = re.sub(r"(rank_of\(b, usize.*), defaults\)\);", r"\1, &defaults));", source)
    source = re.sub(r"vec_new::<i64>\(\);\s*vec_reserve::<i64>\(inout \w+, (?:i64\((count)\)|(entries\.len\(\)))\);",
                    lambda m: "Vec::with_capacity(" + (m[1] or m[2]) + ");", source)
    source = source.replace("vec_new::<i64>()", "Vec::new()")
    source = re.sub(r"(\w+) = vec_push::<i64>\(move \1, (.*)\);", r"\1.push(\2);", source)
    source = re.sub(r"vec_get::<i64>\((\w+), i64\(([^)]+)\)\)", r"\1[\2]", source)
    source = re.sub(r"(\w+)\[i64\(([^)]+)\)\]", r"\1[\2]", source)
    source = re.sub(r"\b(usize|i64)\(([\w.]+(?:\[[^]]+\])?)\)", r"\2 as \1", source)
    source = re.sub(r"(\blet (?:mut )?\w+): [\w<>]+ =", r"\1 =", source)
    source = source.replace("return move out", "return out")

    def normalize(code):
        code = re.sub(r"\n\s*\{", " {", code)
        code = re.sub(r"//[^\n]*", "", code)
        return [re.sub(r"\s+", "", line) for line in code.splitlines() if line.strip()]

    left, right = normalize(hand), normalize(source)
    if left != right:
        diff = "\n".join(unified_diff(left, right, fromfile="hand", tofile="Pruv"))
        raise RuntimeError("Hand/Pruv structure differs\n" + diff)
    print("structure: 0 differences", flush=True)


def compiler_path():
    override = os.environ.get("PRUVC_RS")
    if override:
        return Path(override).resolve()
    for folder in (REPO / "pruvc-rs/target", REPO / "target"):
        for profile in ("release", "debug"):
            if (folder / profile / "pruvc").is_file():
                return folder / profile / "pruvc"
    candidate = shutil.which("pruvc") or shutil.which("pruvc-rs")
    if candidate:
        return candidate
    raise RuntimeError("Set PRUVC_RS to an existing Rust Pruv compiler executable")


def build(backend, compiler, source, hand, out, env):
    out.mkdir()
    exe = out / "runner"
    shutil.copyfile(HERE / "harness.rs", out / "harness.rs")
    (out / "hand").mkdir()
    (out / "hand/firefoxini.rs").write_text(hand, encoding="utf-8")
    flags = []
    if backend == "hand":
        flags = ["--cfg", "hand_only"]
    else:
        root, binding, ir = (out / name for name in ("root.pruv", "solution.rs", "solution.ll"))
        llvm = backend == "llvm"
        root.write_text(source, encoding="utf-8")
        shutil.copyfile(HERE / "pruv.json", out / "pruv.json")
        cmd = [compiler, root, "--manifest", out / "pruv.json", "--backend", backend,
               "--proof-cache", out.parent / "proof", "--module-cache", out.parent / "modules",
               "--emit", "ll" if llvm else "rs", "-o", ir if llvm else binding]
        if llvm:
            cmd.extend(("--rust-bindings", binding))
        result = run(cmd, env, check=False, cwd=out)
        if result.returncode:
            return None, result.stdout + result.stderr
        if not llvm:
            generated_rust = binding.read_text(encoding="utf-8")
            for vector in ("ranks", "out"):
                if not re.search(rf"let mut {vector}: [^\n]+ = ::std::vec::Vec::with_capacity\(", generated_rust):
                    raise RuntimeError(f"Rust lowering did not fold reserve for {vector}")
        if llvm:
            clang = env.get("CLANG", "clang")
            generated, runtime = out / "generated.o", out.parent / "runtime.o"
            run([clang, "-O2", "-Wno-override-module", "-c", ir, "-o", generated], env)
            if not runtime.exists():
                run([clang, "-O2", "-std=c11", "-DPRUV_RUST_ALLOCATOR", "-c",
                     REPO / "pruvc/runtime.c", "-o", runtime], env)
            flags = ["--cfg", "llvm", "-C", f"link-arg={generated}", "-C", f"link-arg={runtime}"]
    rustc = env.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    link_flags = ["-C", f"linker={env['RUST_LINKER']}"] if "RUST_LINKER" in env else []
    run([rustc, "--edition=2021", "-O", out / "harness.rs", "-o", exe, *flags, *link_flags], env)
    return exe, ""


def compare(exe, lane, cases, env):
    inputs = "".join(case["input"] + "\n" for case in cases)
    lines = run([exe, lane], env, inputs).stdout.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"{lane}: got {len(lines)} results for {len(cases)} cases")
    return [(c["label"], c["expected"], got) for c, got in zip(cases, lines) if c["expected"] != got]


def proof_rejected(error):
    stages = set()
    for line in error.splitlines():
        try:
            item = json.loads(line)
        except ValueError:
            continue
        if isinstance(item, dict) and "stage" in item:
            stages.add(item["stage"])
    return stages == {"verify"}


def mutants(backend, compiler, source, hand, work, cases, env):
    lane = "hand" if backend == "hand" else "pruv"
    original = hand if lane == "hand" else source
    killed = 0
    for name, (old, new) in MUTANTS.items():
        required_sites = 2 if name == "zero-is-relative" else 1
        if original.count(old) != required_sites:
            raise RuntimeError(f"Mutant site is not unique: {name}")
        changed = original.replace(old, new)
        exe, error = build(backend, compiler, changed if lane == "pruv" else source,
                           changed if lane == "hand" else hand, work / f"{backend}-{name}", env)
        if exe:
            outcome = "judge" if compare(exe, lane, cases, env) else "survived"
        elif proof_rejected(error):
            outcome = "proof"
        else:
            raise RuntimeError(f"{backend} {name}: unexpected compiler failure\n{error}")
        killed += outcome != "survived"
        print(f"{backend} {name}: {outcome}")
    print(f"{backend}: {killed}/{len(MUTANTS)} mutants killed")
    return killed != len(MUTANTS)


def perf(exe, backend, rounds, env):
    for cell, iterations in CELLS.items():
        samples = {"hand": [], "pruv": []}
        checksums = set()
        for index in range(rounds):
            lanes = ("hand", "pruv") if index % 2 == 0 else ("pruv", "hand")
            for lane in lanes:
                ns, allocations, checksum = run([exe, lane, cell, iterations], env).stdout.split()
                samples[lane].append((float(ns), float(allocations)))
                checksums.add(checksum)
        if len(checksums) != 1:
            raise RuntimeError(f"{backend} {cell}: checksum mismatch")
        h_ns, h_alloc = (median(col) for col in zip(*samples["hand"]))
        p_ns, p_alloc = (median(col) for col in zip(*samples["pruv"]))
        print(f"rs/{backend} {cell}: {h_ns:.1f}/{p_ns:.1f} ns hand/Pruv, "
              f"{h_alloc:g}/{p_alloc:g} allocs/call, checksum {next(iter(checksums))}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--only", choices=("judge", "hand", "cases", "mutants", "perf"))
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=3000)
    parser.add_argument("--rounds", type=int, default=4)
    parser.add_argument("--smoke", action="store_true", help="run the fixed cases and at most 100 random cases (one round in perf mode)")
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("--rounds >= 1 and --random >= 0 required")
    hand, source = (p.read_text(encoding="utf-8") for p in (HAND, HERE / "root.pruv"))
    structure(hand, source)
    with TemporaryDirectory(prefix="run-", dir=HERE) as temp:
        work = Path(temp)
        env = dict(os.environ, TMPDIR=temp)
        cases = []
        if args.only != "perf":
            cmd = ["node", HERE / "judge.mjs", "--seed", args.seed, "--random", min(args.random, 100) if args.smoke else args.random]
            if args.lair_copy:
                cmd.extend(("--lair-copy", args.lair_copy.resolve()))
            cases = json.loads(run(cmd, env).stdout)
            print(f"judge: {len(cases)} cases", flush=True)
        if args.only == "judge":
            return 0
        compiler = None if args.only == "hand" else compiler_path()
        backends = ("hand",) if args.only == "hand" else ("hand", "rust", "llvm")
        failed = False
        for backend in backends:
            if args.only == "perf" and backend == "hand":
                continue
            lane = "hand" if backend == "hand" else "pruv"
            label = "hand" if lane == "hand" else f"rs/{backend}"
            exe, error = build(backend, compiler, source, hand, work / backend, env)
            if not exe:
                print(f"{label}: build failed\n{error}")
                failed = True
                continue
            if cases:
                diffs = compare(exe, lane, cases, env)
                print(f"{label}: {len(cases)} cases, {len(diffs)} differences")
                for name, expected, got in diffs[:5]:
                    print(f"  {name}: expected {expected[:100]}, got {got[:100]}")
                failed |= bool(diffs)
                if not diffs and args.only in (None, "hand", "mutants"):
                    failed |= mutants(backend, compiler, source, hand, work, cases, env)
            if backend != "hand" and args.only == "perf":
                perf(exe, backend, 1 if args.smoke else args.rounds, env)
        return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
