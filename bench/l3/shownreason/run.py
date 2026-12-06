#!/usr/bin/env python3
"""Compare the hand port and proof-checked backends with pinned Lair."""
import argparse
from collections import Counter
import difflib
import json
import os
from pathlib import Path
import re
import shutil
from statistics import median
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
HAND = HERE / "hand/shownreason.rs"
CELLS = {
    "open_wait_ms-M": 100_000,
    "open_wait_ms-L": 2_000,
    "hidden_why-M": 100_000,
    "tab_list_line-M": 100_000,
}
MUTANTS = {
    "fresh-edge": ("elapsed <= remote_list_fresh_ms()", "elapsed < remote_list_fresh_ms()"),
    "closed-shown": ("if shown[i] { return panel_wait_ms(); }",
                     "if shown[i] && !closed[i] { return panel_wait_ms(); }"),
    "count-self": ("if i != self_at && tab_shown[i]", "if tab_shown[i]"),
    "permission-colon": ('s.push_str(": ");\n        s.push_str(perm_id);',
                         's.push_str("- ");\n        s.push_str(perm_id);'),
}


def run(cmd, env, payload=None, check=True, cwd=HERE):
    result = subprocess.run([str(arg) for arg in cmd], cwd=cwd, env=env, input=payload,
                            text=True, encoding="utf-8", capture_output=True, timeout=120)
    if check and result.returncode:
        raise RuntimeError(f"{cmd[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def rust_shape(source):
    source = re.sub(r"^\s*(?:requires|ensures|invariant|decreases)\b[^\n]*", "", source, flags=re.M)
    source = source.replace(": [bool]", ": &[bool]").replace(": str", ": &str")
    source = source.replace(" ! alloc", "").replace("move ", "")
    source = re.sub(r"usize\(len\((\w+)\)\)", r"len(\1)", source)
    source = re.sub(r"len\((\w+)\)", r"\1.len()", source)
    source = source.replace("string_eq(owner, session)", "owner == session")
    source = source.replace("string_with_capacity(i64(base + pending + blocked))",
                            "String::with_capacity(base + pending + blocked)")
    source = re.sub(r"s = string_push_str\(s, (.*?)\);", r"s.push_str(\1);", source)
    return source.replace("s = string_push_int(s, blocked_id);",
                          'write!(&mut s, "{}", blocked_id).unwrap();')


def structure(hand, source):
    # The two hand assertions implement the Pruv equal-length preconditions.
    hand = hand.removeprefix("use std::fmt::Write;\n")
    hand = re.sub(r"^\s*assert!\([^;]*\);", "", hand, flags=re.M)
    def normalize(code):
        parts = re.split(r'("(?:[^"\\]|\\.)*")', code)
        return "".join(part if index % 2 else re.sub(r"\s+", "", part)
                       for index, part in enumerate(parts)).split(";")

    expected, actual = normalize(hand), normalize(rust_shape(source))
    if expected != actual:
        diff = "\n".join(difflib.unified_diff(expected, actual, fromfile="hand", tofile="Pruv"))
        raise RuntimeError("Hand/Pruv structure differs\n" + diff)
    print("structure: 0 differences after contract and builtin normalization")


def compiler_path():
    if "PRUVC_RS" in os.environ:
        return Path(os.environ["PRUVC_RS"]).resolve()
    for folder in (REPO / "pruvc-rs/target", REPO / "target"):
        for profile in ("release", "debug"):
            candidate = folder / profile / "pruvc"
            if candidate.is_file():
                return candidate
    candidate = shutil.which("pruvc-rs") or shutil.which("pruvc")
    if candidate:
        return candidate
    raise RuntimeError("Set PRUVC_RS to an existing Rust Pruv compiler executable")


def build(backend, compiler, source, hand, out, env):
    out.mkdir()
    exe = out / "runner"
    shutil.copyfile(HERE / "harness.rs", out / "harness.rs")
    (out / "hand").mkdir()
    (out / "hand/shownreason.rs").write_text(hand, encoding="utf-8")
    flags = []
    if backend == "hand":
        flags = ["--cfg", "hand_only"]
    else:
        root, binding, ir = (out / name for name in ("root.pruv", "solution.rs", "solution.ll"))
        root.write_text(source, encoding="utf-8")
        shutil.copyfile(HERE / "pruv.json", out / "pruv.json")
        llvm = backend == "llvm"
        cmd = [compiler, root, "--manifest", out / "pruv.json", "--backend", backend,
               "--proof-cache", out.parent / "proof", "--module-cache", out.parent / "modules",
               "--emit", "ll" if llvm else "rs", "-o", ir if llvm else binding]
        if llvm:
            cmd.extend(("--rust-bindings", binding))
        result = run(cmd, env, check=False, cwd=out)
        if result.returncode:
            return None, result.stdout + result.stderr
        if llvm:
            clang = env.get("CLANG", "clang")
            generated, runtime = out / "generated.o", out.parent / "runtime.o"
            run([clang, "-O2", "-Wno-override-module", "-c", ir, "-o", generated], env)
            if not runtime.exists():
                run([clang, "-O2", "-std=c11", "-DPRUV_RUST_ALLOCATOR", "-c",
                     env.get("PRUV_RUNTIME", REPO / "pruvc/runtime.c"), "-o", runtime], env)
            flags = ["--cfg", "llvm", "-C", f"link-arg={generated}", "-C", f"link-arg={runtime}"]
    rustc = env.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    link_flags = ["-C", f"linker={env['RUST_LINKER']}"] if "RUST_LINKER" in env else []
    run([rustc, "--edition=2021", "-O", out / "harness.rs", "-o", exe, *flags, *link_flags],
        env, cwd=out)
    return exe, ""


def compare(exe, lane, cases, env):
    inputs = "".join(case["input"] + "\n" for case in cases)
    lines = run([exe, lane], env, inputs).stdout.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"{lane}: got {len(lines)} results for {len(cases)} cases")
    return [(c["label"], c["expected"], got)
            for c, got in zip(cases, lines) if c["expected"] != got]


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
        if lane == "pruv" and name == "permission-colon":
            old = 's = string_push_str(move s, ": ");\n        s = string_push_str(move s, perm_id);'
            new = old.replace('": "', '"- "')
        if original.count(old) != 1:
            raise RuntimeError(f"Mutant site is not unique: {name}")
        changed = original.replace(old, new, 1)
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
        print(f"smoke rs/{backend} {cell}: {h_ns:.1f}/{p_ns:.1f} ns hand/Pruv, "
              f"{h_alloc:g}/{p_alloc:g} allocs/call, checksum {next(iter(checksums))}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--only", choices=("judge", "cases", "mutants", "perf"))
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=100)
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("--rounds >= 1 and --random >= 0 required")
    if args.only != "perf" and not args.lair_copy:
        parser.error("--lair-copy is required for oracle cases")
    hand, source = (p.read_text(encoding="utf-8") for p in (HAND, HERE / "root.pruv"))
    structure(hand, source)
    with TemporaryDirectory(prefix="run-", dir=HERE) as temp:
        work = Path(temp)
        env = dict(os.environ, TMPDIR=temp, XDG_CACHE_HOME=str(work / "cache"))
        cases = []
        if args.only != "perf":
            cmd = ["node", HERE / "judge.mjs", "--seed", args.seed, "--random", args.random,
                   "--lair-copy", args.lair_copy.resolve()]
            cases = json.loads(run(cmd, env).stdout)
            counts = Counter(case["input"].split("\t", 1)[0] for case in cases)
            print(f"judge: {len(cases)} cases ({', '.join(f'{op} {n}' for op, n in counts.items())})")
        if args.only == "judge":
            return 0

        failed = False
        try:
            compiler = compiler_path()
        except RuntimeError as exc:
            print(exc)
            compiler = None
        for backend in ("hand", "rust", "llvm"):
            if backend == "hand" and args.only == "perf":
                continue
            if backend != "hand" and compiler is None:
                failed = True
                continue
            lane = "hand" if backend == "hand" else "pruv"
            label = "hand" if lane == "hand" else f"rs/{backend}"
            try:
                exe, error = build(backend, compiler, source, hand, work / backend, env)
                if not exe:
                    raise RuntimeError(error)
                if cases:
                    diffs = compare(exe, lane, cases, env)
                    print(f"{label}: {len(cases)} cases, {len(diffs)} unexplained differences")
                    for name, expected, got in diffs[:5]:
                        print(f"  {name}: expected {expected[:160]}, got {got[:160]}")
                    failed |= bool(diffs)
                    if not diffs and args.only in (None, "mutants"):
                        failed |= mutants(backend, compiler, source, hand, work, cases, env)
                if args.only == "perf":
                    perf(exe, backend, args.rounds, env)
            except (OSError, RuntimeError, subprocess.TimeoutExpired) as exc:
                print(f"{label}: {exc}")
                failed = True
        return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
