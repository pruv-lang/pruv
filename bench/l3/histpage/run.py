#!/usr/bin/env python3
"""Check history paging against pinned Lair cases on hand Rust and Pruv."""

import argparse
from collections import Counter
import json
import os
from pathlib import Path
from statistics import median
import re
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
HAND = HERE / "hand/histpage.rs"
ROOT = HERE / "root.pruv"
MANIFEST = HERE / "pruv.json"
CELLS = {"activity_window L": 1_000, "entry_text M": 15_000, "clip_len M": 50_000}
MUTANTS = {
    "wrong_pair_units": ("if byte >= 240 { return 2; }", "if byte >= 240 { return 1; }"),
    "skip_alignment": ("if units > left { return start - 1; }", "if units > left { return start; }"),
    "wrong_part_default": ("if !has_part { return 1; }", "if !has_part { return 0; }"),
    "hide_zero_exit": ("if has_exit {", "if has_exit && exit_code != 0 {"),
    "wrong_prep_order": ("if prep { return 1; }", "if prep && !children { return 1; }"),
    "wrong_window_origin": ("want_from = offset - 1;", "want_from = offset;"),
    "widen_right_edge": ("count >= from && next <= to", "count >= from && count < to"),
}


def check_structure():
    rust = HAND.read_text().replace("    pub ", "    ")
    rust = re.sub(r"fn push_int[\s\S]*?\n}\n\n", "", rust)
    rust = rust.replace("&[String]", "Vec<String>").replace("&str", "str")
    rust = re.sub(r"(\w+)\.as_bytes\(\)", r"str_bytes(\1)", rust)
    rust = re.sub(r"(\w+)\.len\(\)", r"len(\1)", rust)
    rust = rust.replace("(len(text) as i64)", "len(text)").replace("len(text) as i64", "len(text)")
    rust = re.sub(r'part == ("[^"]+")', r'string_eq(part, \1)', rust)
    rust = rust.replace("String::from(state)", "string_from(state)").replace("String::new()", 'string_from("")')
    rust = rust.replace("push_int(out, exit_code)", "string_push_int(out, exit_code)")
    rust = rust.replace("entries[i].as_str()", "vec_get::<String>(entries, i)")
    rust = re.sub(r"entry\.is_char_boundary\(([\w.]+)\)", r"is_char_boundary(entry, \1)", rust)
    rust = re.sub(r"&(\w+)\[([\w.]+)\.\.([\w.]+)\]", r"subview(\1, \2, \3)", rust)
    rust = re.sub(r"(\w+)\.push_str\((.+?)\);", r"\1 = string_push_str(\1, \2);", rust)
    pruv = ROOT.read_text()
    pruv = re.sub(r"^\s*(?:requires|ensures|invariant|decreases) [^\n]*\n", "\n", pruv, flags=re.M)
    pruv = re.sub(r"(\blet (?:mut )?\w+): (?:ref \[u8\]|ref str|u8|i64|usize|bool|String|Span) =", r"\1 =", pruv)
    pruv = re.sub(r"usize\((len\(\w+\))\)", r"\1", pruv)
    pruv = re.sub(r"i64\(([\w.]+)\)", r"\1", pruv)
    pruv = re.sub(r"u8\((bytes\[[^]]+\])\)", r"\1", pruv)
    pruv = pruv.replace(" ! alloc", "").replace("move ", "")
    tokens = r'\w+|"(?:[^"\\]|\\.)*"|[^\w\s]'
    a, b = re.findall(tokens, rust), re.findall(tokens, pruv)
    if a != b:
        at = next((i for i, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b)))
        raise RuntimeError(f"structure differs at token {at}: {a[at:at + 10]} / {b[at:at + 10]}")
    print("Structure diff: 0 (normalized implementation tokens)", flush=True)


def run(argv, env, payload=None, check=True):
    result = subprocess.run(list(map(str, argv)), cwd=HERE, env=env, input=payload,
                            text=True, encoding="utf-8", capture_output=True, timeout=180)
    if check and result.returncode:
        raise RuntimeError(f"{argv[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def load_cases(args, env):
    cmd = [env.get("NODE", "node"), HERE / "judge.mjs", "--seed", args.seed, "--random", args.random]
    if args.lair_copy:
        cmd.extend(("--lair-copy", args.lair_copy.resolve()))
    result = run(cmd, env)
    if result.stderr:
        print(result.stderr.rstrip(), flush=True)
    cases = json.loads(result.stdout)
    print("Case counts:", dict(sorted(Counter(c["input"].split()[0] for c in cases).items())), flush=True)
    print("Known differences:", dict(Counter(c["kd"] for c in cases if "kd" in c)), flush=True)
    print("Final page comparisons per lane:", sum(c.get("pages", 0) for c in cases), flush=True)
    return cases


def compiler_path(env):
    if env.get("PRUVC_RS"):
        return Path(env["PRUVC_RS"]).resolve()
    checkouts = [REPO]
    git = REPO / ".git"
    if git.is_file() and git.read_text().startswith("gitdir: "):
        checkouts.append(Path(git.read_text().strip()[8:]).resolve().parents[2])
    for checkout in checkouts:
        for profile in ("release", "debug"):
            binary = checkout / "pruvc-rs/target" / profile / "pruvc"
            if binary.is_file():
                return binary
    binary = shutil.which("pruvc")
    if binary:
        return Path(binary)
    raise RuntimeError("pruvc missing. Set PRUVC_RS to a prebuilt compiler.")


def link(folder, env, hand=HAND, sol=None, flags=()):
    harness = folder / "main.rs"
    harness.write_text((HERE / "harness.rs").read_text()
                       .replace("@HAND@", str(hand)).replace("@SOL@", str(sol or hand)))
    exe = folder / "runner"
    rustc = env.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    cfg = [] if sol else ["--cfg", "hand_only"]
    run([rustc, "--edition=2021", "-O", *cfg, harness, "-o", exe, *flags], env)
    return exe


def build(compiler, backend, folder, env, root=ROOT, manifest=MANIFEST):
    folder.mkdir(exist_ok=True)
    binding, ir = folder / "solution.rs", folder / "solution.ll"
    llvm = backend == "llvm"
    cache = Path(env["TMPDIR"])
    command = [compiler, root, "--manifest", manifest, "--backend", backend,
               "--proof-cache", cache / "proof", "--module-cache", cache / "modules",
               "--emit", "ll" if llvm else "rs", "-o", ir if llvm else binding]
    if llvm:
        command.extend(("--rust-bindings", binding))
    result = run(command, env, check=False)
    if result.returncode:
        return None, result
    flags = []
    if llvm:
        clang = env.get("CLANG", "clang")
        generated, runtime = folder / "generated.o", cache / "runtime.o"
        run([clang, "-O2", "-Wno-override-module", "-c", ir, "-o", generated], env)
        if not runtime.exists():
            run([clang, "-O2", "-std=c11", "-DPRUV_RUST_ALLOCATOR", "-c",
                 REPO / "pruvc/runtime.c", "-o", runtime], env)
        flags = ["--cfg", "pruv_llvm", "-C", f"link-arg={generated}", "-C", f"link-arg={runtime}"]
    return link(folder, env, sol=binding, flags=flags), None


def compare(exe, cases, env, lanes):
    payload = "".join(c["input"] + "\n" for c in cases)
    actual = run([exe], env, payload).stdout.splitlines()
    if len(actual) != len(cases):
        raise RuntimeError(f"expected {len(cases)} rows, got {len(actual)}")
    diffs = []
    for i, (case, row) in enumerate(zip(cases, actual)):
        outputs = row.split("\t")
        if len(outputs) != len(lanes):
            raise RuntimeError(f"wrong lane count in row {i}")
        for lane, value in zip(lanes, outputs):
            if value != case["expected"]:
                diffs.append((i, lane, case["input"][:80], case["expected"][:100], value[:100]))
    return diffs


def report(label, diffs, cases):
    print(f"{label}: {len(cases)} cases per lane, {len(diffs)} differences", flush=True)
    for row in diffs[:8]:
        print("  DIFF", row, flush=True)
    return bool(diffs)


def mutate(path, before, after):
    code = path.read_text()
    if code.count(before) != 1:
        raise RuntimeError(f"{path}: expected one occurrence of {before!r}")
    return code.replace(before, after)


def proof_rejection(result):
    rows = (result.stderr + result.stdout).splitlines()
    try:
        return bool(rows) and all(json.loads(row).get("stage") == "verify" for row in rows)
    except (ValueError, AttributeError):
        return False


def mutants(work, cases, env, compiler):
    hand_killed = 0
    backends = ("rust", "llvm") if compiler else ()
    pruv_killed = dict.fromkeys(backends, 0)
    for name, (before, after) in MUTANTS.items():
        folder = work / name
        folder.mkdir()
        hand = folder / HAND.name
        hand.write_text(mutate(HAND, before, after))
        killed = bool(compare(link(folder, env, hand=hand), cases, env, ("hand",)))
        hand_killed += killed
        print(f"hand {name}: {'oracle' if killed else 'survived'}", flush=True)
        for backend in backends:
            lane = folder / backend
            lane.mkdir()
            root, manifest = lane / ROOT.name, lane / MANIFEST.name
            root.write_text(mutate(ROOT, before, after))
            shutil.copyfile(MANIFEST, manifest)
            exe, rejection = build(compiler, backend, lane, env, root, manifest)
            if rejection:
                if not proof_rejection(rejection):
                    raise RuntimeError(f"rs/{backend} {name}: compiler exited {rejection.returncode}\n"
                                       f"{rejection.stdout}{rejection.stderr}")
                outcome = "proof"
            else:
                diffs = compare(exe, cases, env, ("hand", "Pruv"))
                outcome = "oracle" if any(row[1] == "Pruv" for row in diffs) else "survived"
            pruv_killed[backend] += outcome != "survived"
            print(f"rs/{backend} {name}: {outcome}", flush=True)
    print(f"Hand mutants: {hand_killed}/{len(MUTANTS)} killed", flush=True)
    for backend, count in pruv_killed.items():
        print(f"rs/{backend} mutants: {count}/{len(MUTANTS)} killed", flush=True)
    return hand_killed != len(MUTANTS) or any(count != len(MUTANTS) for count in pruv_killed.values())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--only", choices=("judge", "hand", "cases", "mutants", "perf", "rust", "llvm"))
    parser.add_argument("--smoke", action="store_true", help="time the three smoke cells on each backend")
    parser.add_argument("--rounds", type=int, default=5, help="timing rounds per smoke cell")
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=300)
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1:
        parser.error("--random must be nonnegative and --rounds must be positive")
    check_structure()
    target = HERE / "target"
    target.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=target) as folder:
        work = Path(folder)
        env = dict(os.environ, TMPDIR=str(work))
        cases = load_cases(args, env)
        if args.only == "judge":
            return 0
        if args.only == "hand":
            return int(run_hand(work, cases, env, args))
        failed = False
        if args.only in (None, "cases"):
            failed |= run_hand(work, cases, env, args)
        compiler = compiler_path(env)
        if args.only != "mutants":
            backends = [args.only] if args.only in ("rust", "llvm") else ["rust", "llvm"]
            for backend in backends:
                try:
                    exe, rejection = build(compiler, backend, work / backend, env)
                    if rejection:
                        raise RuntimeError(f"compiler exited {rejection.returncode}\n"
                                           f"{rejection.stdout}{rejection.stderr}")
                    lanes = ("hand", "Pruv")
                    if args.only != "perf":
                        failed |= report(f"rs/{backend}", compare(exe, cases, env, lanes), cases)
                    if args.smoke or args.only == "perf":
                        failed |= smoke(exe, cases, env, f"rs/{backend}", args.rounds)
                except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
                    failed = True
                    print(f"rs/{backend}: {error}", file=sys.stderr, flush=True)
        if args.only in (None, "mutants"):
            failed |= mutants(work, cases, env, compiler)
        return int(failed)


def smoke(exe, cases, env, label, rounds):
    """Time each smoke cell, alternating hand and Pruv per round. Smoke only."""
    failed = False
    timed = {case["smoke"]: case for case in cases if "smoke" in case}
    if set(timed) != set(CELLS):
        raise RuntimeError(f"smoke cells {sorted(timed)}, expected {sorted(CELLS)}")
    for cell, iterations in CELLS.items():
        samples = {"hand": [], "pruv": []}
        checksums = set()
        for index in range(rounds):
            lanes = ("hand", "pruv") if index % 2 == 0 else ("pruv", "hand")
            for lane in lanes:
                ns, allocs, checksum = run([exe, lane, iterations], env,
                                           timed[cell]["input"] + "\n").stdout.split()
                samples[lane].append((float(ns), float(allocs)))
                checksums.add(checksum)
        if len(checksums) != 1:
            failed = True
            print(f"{label} {cell}: checksum mismatch {sorted(checksums)}", flush=True)
            continue
        h_ns, h_alloc = (median(col) for col in zip(*samples["hand"]))
        p_ns, p_alloc = (median(col) for col in zip(*samples["pruv"]))
        print(f"smoke, loaded {label} {cell}: {h_ns:.1f}/{p_ns:.1f} ns hand/Pruv = {p_ns / h_ns:.2f}x, "
              f"{h_alloc:g}/{p_alloc:g} allocs/call, checksum {next(iter(checksums))}", flush=True)
    return failed


def run_hand(work, cases, env, args):
    folder = work / "hand"
    folder.mkdir()
    exe = link(folder, env)
    lanes = ("hand",)
    failed = report("hand", compare(exe, cases, env, lanes), cases)
    if args.only == "hand":
        failed |= mutants(work, cases, env, None)
    return failed


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
        sys.exit(str(error))
