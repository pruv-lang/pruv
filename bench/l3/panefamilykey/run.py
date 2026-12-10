#!/usr/bin/env python3
"""Compare the hand and Pruv ports with the pinned Lair TypeScript."""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import tempfile
import os as _os, sys as _sys
_sys.path.insert(0, _os.path.join(_os.path.dirname(_os.path.abspath(__file__)), '..', '..', '..', 'tests'))
import llvm_lto  # noqa: E402

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
COMMIT = "dc75b4738"
SOURCES = ("src/shared/pane-sets-policy.ts", "src/logic/pane-set-identity.ts",
           "src/shared/i18n/panes.ts")
MUTANTS = {
    "treat_nel_as_space": ("    c == 8287 || c == 12288 || c == 65279;",
                           "    c == 8287 || c == 12288 || c == 65279 || c == 133;"),
    "accept_unsafe_auto": ("(9007199254740991 - digit) / 10", "(9007199254740992 - digit) / 10"),
    "ignore_bad_right": ("if !walk(nodes, b, emit, inout out) { return false; }", ""),
    "child_equal_parent": ("if a <= i || a >= len(nodes) ||", "if a < i || a >= len(nodes) ||"),
    "leaf_not_emitted": ("if emit { return push_text(inout out, n.text); }", ""),
    "auto_zero_is_auto": ("let emit: bool = number >= 1;", "let emit: bool = number >= 0;"),
    "cut_at_41": ("let limit: usize = name_max();", "let limit: usize = 41;"),
    "no_length_guard": ("  if len(text) > 1099511627776 - len(out) { return false; }\n", ""),
}

def run(args, env, payload=None, check=True):
    result = subprocess.run(list(map(str, args)), cwd=HERE, env=env, input=payload,
                            text=True, capture_output=True, timeout=600)
    if check and result.returncode:
        raise RuntimeError(f"{args[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def rust_tool(name):
    return shutil.which(name) or Path.home() / ".cargo/bin" / name


def compiler_path(work, env):
    if env.get("PRUVC_RS"):
        return Path(env["PRUVC_RS"]).resolve()
    for target in (REPO / "pruvc-rs/target", REPO / "target"):
        candidate = target / "release/pruvc"
        if candidate.is_file():
            return candidate
    target = work / "target"
    run([rust_tool("cargo"), "build", "--release", "--offline", "--manifest-path",
         REPO / "pruvc-rs/Cargo.toml", "--target-dir", target, "--bin", "pruvc"], env)
    return target / "release/pruvc"


def link(out, env, *flags):
    shutil.copyfile(HERE / "harness.rs", out / "harness.rs")
    shutil.copytree(HERE / "hand", out / "hand")
    exe = out / "runner"
    run([rust_tool("rustc"), "--edition=2021", "-O", out / "harness.rs", "-o", exe, *flags], env)
    return exe


def build(compiler, backend, source, out, env):
    out.mkdir()
    root, binding, ir = (out / name for name in ("root.pruv", "solution.rs", "solution.ll"))
    root.write_text(source)
    shutil.copyfile(HERE / "pruv.json", out / "pruv.json")
    llvm = backend == "llvm"
    command = [compiler, root, "--manifest", out / "pruv.json", "--backend", backend,
               "--proof-cache", out.parent / "proof", "--module-cache", out.parent / "modules",
               "--emit", "ll" if llvm else "rs", "-o", ir if llvm else binding]
    if llvm:
        command += ["--rust-bindings", binding]
    result = run(command, env, check=False)
    if result.returncode:
        return None, result.stdout + result.stderr
    flags = []
    if llvm:
        clang = env.get("CLANG") or shutil.which("clang")
        if not clang:
            raise RuntimeError("clang not found")
        llvm_link = llvm_lto.bench_link_args(clang, ir, REPO / "pruvc/runtime.c")
        flags = llvm_link
    return link(out, env, *flags), ""


def compare(exe, lane, cases, env):
    lines = run([exe, lane], env, "".join(c["input"] + "\n" for c in cases)).stdout.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"{lane}: result line count {len(lines)} / {len(cases)}")
    return [(i, c["expected"][:120], value[:120]) for i, (c, value) in enumerate(zip(cases, lines))
            if c["expected"] != value]


def perf_cells():
    def encoded(s):
        return s.encode().hex()

    for label, depth in (("M", 64), ("L", 2500)):
        n = 2 * depth + 1
        kind = [1] * depth + [2] * (depth + 1)
        left = list(range(1, depth + 1)) + [0] * (depth + 1)
        right = list(range(depth + 1, n)) + [0] * (depth + 1)
        dirs = [encoded("col")] * depth + ["-"] * (depth + 1)
        sizes = [encoded("0.5")] * depth + ["-"] * (depth + 1)
        leaves = ["-"] * depth + [encoded("null")] * (depth + 1)
        columns = " ".join(f"{n} " + " ".join(map(str, c))
                           for c in (kind, left, right, dirs, sizes, leaves))
        yield f"set_identity {label}", f"identity 69 0 5365742031 1 none 0 {columns}", 500 if label == "M" else 100
    yield "clean_set_name M", "clean " + encoded("  한 😀 a\u00a0" * 20), 20000
    yield "legacy_auto tiny", "legacy " + encoded("Set 7"), 1000000


def smoke(exe, backend, rounds, env, paired):
    for label, payload, repeats in perf_cells():
        samples = {"hand": [], "pruv": []}
        memory = {}
        for i in range(rounds):
            lanes = ("hand", "pruv") if i % 2 == 0 else ("pruv", "hand")
            for lane in lanes if paired else ("hand",):
                result = run([exe, lane, repeats], env, payload + "\n")
                ns, allocs, peak = result.stderr.split()
                samples[lane].append(float(ns))
                memory[lane] = (allocs, peak)
        hand = statistics.median(samples["hand"])
        result = f"{backend} {label}: hand {hand:.1f} ns"
        if paired:
            pruv = statistics.median(samples["pruv"])
            result += (f", Pruv {pruv:.1f} ns, ratio {pruv / hand:.3f}, allocs {memory['pruv'][0]}/{memory['hand'][0]}, "
                       f"peak heap {memory['pruv'][1]}/{memory['hand'][1]}")
        print(result, flush=True)


def load_cases(args, work, env):
    copy = args.lair_copy.resolve() if args.lair_copy else work / "lair"
    if not args.lair_copy:
        repo = env.get("LAIR_REPO", str(Path.home() / "Projects/lair"))
        for source in SOURCES:
            path = copy / source
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(run(["git", "-C", repo, "show", f"{COMMIT}:{source}"], env).stdout)
    return json.loads(run(["node", "--disable-warning=ExperimentalWarning", HERE / "judge.mjs",
                           copy, args.seed, args.random], env).stdout)


def diagnostic_summary(error):
    counts = Counter()
    for line in error.splitlines():
        try:
            entry = json.loads(line)
            counts[(entry.get("stage"), entry.get("code"))] += 1
        except (ValueError, AttributeError):
            print(line)
    return ", ".join(f"{stage}/{code} × {n}" for (stage, code), n in counts.items())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("hand", "cases", "mutants", "perf"))
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=3000)
    parser.add_argument("--smoke", action="store_true")
    parser.add_argument("--rounds", type=int, default=4)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("--rounds >= 1, --random >= 0")
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as tmp:
        work = Path(tmp)
        env = dict(os.environ, TMPDIR=str(work))
        cases = [] if args.only == "perf" else load_cases(args, work, env)
        kd = dict(Counter(c["kd"] for c in cases if c["kd"]))
        if cases:
            print(f"cases: {len(cases)}, of them fixed {sum(c['fixed'] for c in cases)}", flush=True)
        hand_dir = work / "hand-only"
        hand_dir.mkdir()
        hand = link(hand_dir, env, "--cfg", "hand_only")
        failed = False
        if cases:
            diffs = compare(hand, "hand", cases, env)
            print(f"hand: {len(cases)} cases, unexplained differences {len(diffs)}, KD {kd}", flush=True)
            for diff in diffs[:10]:
                print(diff)
            failed = bool(diffs)
        if args.only == "hand":
            if args.smoke:
                smoke(hand, "hand", args.rounds, env, paired=False)
            return int(failed)
        compiler = compiler_path(work, env)
        source = (HERE / "root.pruv").read_text()
        for backend in ("rust", "llvm"):
            label = f"rs/{backend}"
            exe, error = build(compiler, backend, source, work / backend, env)
            if not exe:
                print(f"{label}: base build failed. {diagnostic_summary(error)}", flush=True)
                failed = True
                continue
            if cases:
                diffs = compare(exe, "pruv", cases, env)
                print(f"{label}: {len(cases)} cases, unexplained differences {len(diffs)}, KD {kd}", flush=True)
                for diff in diffs[:10]:
                    print(diff)
                failed |= bool(diffs)
                if args.only in (None, "mutants") and not diffs:
                    killed = 0
                    for name, (old, new) in MUTANTS.items():
                        if source.count(old) != 1:
                            raise RuntimeError(f"mutant site is not unique: {name}")
                        mutant, error = build(compiler, backend, source.replace(old, new, 1),
                                              work / f"{backend}-{name}", env)
                        reason = diagnostic_summary(error)
                        if mutant:
                            outcome = "oracle" if compare(mutant, "pruv", cases, env) else "survived"
                        elif reason and all(x.startswith("verify/") for x in reason.split(", ")):
                            outcome = "proof"
                        else:
                            outcome = f"build error ({reason})"
                        killed += outcome in ("oracle", "proof")
                        print(f"{label} {name}: {outcome}", flush=True)
                    print(f"{label}: mutants {killed}/{len(MUTANTS)} killed", flush=True)
                    failed |= killed != len(MUTANTS)
            if args.only == "perf" or args.smoke:
                smoke(exe, label, args.rounds, env, paired=True)
        return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
