#!/usr/bin/env python3
"""Judge the pane ports against the pinned Lair source, or time smoke cells."""
import argparse
from collections import Counter
import json
import math
import os
from pathlib import Path
import re
import shutil
import statistics
import subprocess
import tempfile
import os as _os, sys as _sys
_sys.path.insert(0, _os.path.join(_os.path.dirname(_os.path.abspath(__file__)), '..', '..', '..', 'tests'))
import llvm_lto  # noqa: E402

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
COMMIT = "fc7754176"
SOURCES = ("src/renderer/pane-keys.ts", "src/renderer/pane-drag.ts", "src/logic/pane-layout-tree.ts")

# Keys are protocol operations, values map guarded calls to their documented gap.
OFF = {
    "rust": {},
    "llvm": {"nearest": ("nearest_pane", "LG-26"), "tree": ("tree_boxes", "LG-26 / P18a"),
             "path": ("path_to_leaf", "LMAPHM-G1")},
}
MUTANTS = {
    "tree_repeat_horizontal_a": ("Frame { node: b[i], l: mid",
                                         "Frame { node: a[i], l: mid"),
    "reverse_swap": ("return action(if shift { 3 } else { 2 }, dir);",
                     "return action(if shift { 2 } else { 3 }, dir);"),
    "drop_help": ('if string_eq(code, "Slash") { return action(11, 0); }',
                  'if string_eq(code, "Slash") { return action(0, 0); }'),
    "flip_segment_axis": ("kind: if hvv { 1 } else { 2 }", "kind: if hvv { 2 } else { 1 }"),
    "prefer_far_overlap": ("if overlap != best_overlap { return overlap; }",
                           "if overlap != best_overlap { return !overlap; }"),
    "hidden_grid_unavailable": ("if input.grid == Grid::Missing { return",
                                  "if input.grid != Grid::Visible { return"),
    "reject_equal_minimum": ("if total < min_a + min_b + input.gap",
                              "if total <= min_a + min_b + input.gap"),
    "do_not_invert_side_b": ("let requested: f64 = if second { 1.0 - percent / 100.0 }",
                              "let requested: f64 = if second { percent / 100.0 }"),
    "write_on_unchanged_ratio": ("if ratio != input.previous {", "if true {"),
    "reverse_saved_effects": ("first = Effect::ApplyTreeSizes;\n      last = Effect::SizeCommitted;",
                               "first = Effect::SizeCommitted;\n      last = Effect::ApplyTreeSizes;"),
}


def tool(name):
    return shutil.which(name) or Path.home() / ".cargo/bin" / name


def run(cmd, env, payload=None, check=True):
    result = subprocess.run(list(map(str, cmd)), cwd=HERE, env=env, input=payload,
                            text=True, capture_output=True, timeout=600)
    if check and result.returncode:
        raise RuntimeError(f"{cmd[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def build(compiler, backend, source, out, env):
    out.mkdir()
    root = out / "root.pruv"
    for fn, _ in OFF[backend].values():
        source = source.replace(f"pub fn {fn}(", f"fn {fn}(", 1)
    root.write_text(source)
    shutil.copyfile(HERE / "pruv.json", out / "pruv.json")
    binding = out / "solution.rs"
    llvm = backend == "llvm"
    artifact = out / "solution.ll" if llvm else binding
    cmd = [compiler, root, "--manifest", out / "pruv.json", "--backend", backend,
           "--proof-cache", out.parent / "proof", "--module-cache", out.parent / "modules",
           "--emit", "ll" if llvm else "rs", "-o", artifact]
    if llvm:
        cmd += ["--rust-bindings", binding]
    result = run(cmd, env, check=False)
    if result.returncode:
        return None, result.stdout + result.stderr
    hand = HERE / "hand/panenear.rs"
    # The guarded harness arms still type-check. Their stubs fail if reached.
    with binding.open("a") as f:
        for fn, _ in OFF[backend].values():
            declaration = re.search(rf"^pub fn {fn}\([^{{]+", hand.read_text(), re.M)[0]
            f.write(f'\n#[allow(unused_variables)]\n{declaration}{{ unreachable!("off entry") }}\n')
    link = []
    if llvm:
        clang = env.get("CLANG") or shutil.which("clang")
        generated, runtime = out / "generated.o", out.parent / "runtime.o"
        link = llvm_lto.bench_link_args(clang, artifact, REPO / "pruvc/runtime.c")
    main = out / "main.rs"
    main.write_text((HERE / "harness.rs").read_text()
                    .replace("@SOL@", str(binding)).replace("@HAND@", str(hand)))
    exe = out / "runner"
    cfg = [arg for op in OFF[backend] for arg in ("--cfg", f"off_{op}")]
    run([tool("rustc"), "--edition=2021", "-O", main, "-o", exe, *cfg, *link], env)
    return exe, ""


def matches(actual, expected, op):
    tokens = actual.split()
    if len(tokens) != len(expected):
        return False
    for i, (got, want) in enumerate(zip(tokens, expected)):
        if op == "tree" and i % 6 == 2:
            if got != want:
                return False
        elif want == "NaN":
            if got != "NaN":
                return False
        elif want == "either zero":
            if float(got) != 0:
                return False
        elif want == "-0":
            if got != "-0":
                return False
        elif float(got) != want or (want == 0 and math.copysign(1, float(got)) < 0):
            return False
    return True


def compare(exe, backend, cases, env):
    payload = "".join(c["input"] + "\n" for c in cases)
    lines = run([exe], env, payload).stdout.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"expected {len(cases)} lines, got {len(lines)}")
    diffs, off, kd = [], Counter(), Counter()
    for case, line in zip(cases, lines):
        expected = case["spec"] if case["kd"] else case["expected"]
        op = case["op"]
        if case["kd"]:
            kd[case["kd"]] += 1
        hand, pruv = line.split("|", 1)
        for lane, value in (("hand", hand), ("pruv", pruv)):
            if lane == "pruv" and op in OFF[backend]:
                off[op] += 1
                if value != "off":
                    raise RuntimeError(f"{op} should be off")
            elif not matches(value, expected, op):
                diffs.append((lane, case, value))
    return diffs, off, kd


def perf_inputs():
    for n, size in [(16, "M"), (1000, "L")]:
        boxes = (f"{str(i).encode().hex()} {20*i} 0 {20*i+10} 10" for i in range(n))
        yield "nearest", size, f"nearest 2 4 30 {n} " + " ".join(boxes), 2000
    depth = 250
    rows = []
    for i in range(depth):
        rows.append(f"1 {1+i%2} 0.5 {2*i+1} {2*i+2} -")
        rows.append(f"0 0 0 -1 -1 {str(i).encode().hex()}")
    rows.append("0 0 0 -1 -1 656e64")
    yield "tree", "L", f"tree {len(rows)} " + " ".join(rows), 1000
    yield "leader", "M", "leader 4e756d70616439 0 0 0 0 1 1 0", 20000
    yield "share", "M", "share 1 0 1 1 1 1 55 0.4 0.55 103 202 7 -5 3 20 80 3 1 2 2 0 1 1", 20000


def smoke(exe, backend, env):
    for op, size, payload, repeats in perf_inputs():
        label = {"nearest": "nearest_pane", "tree": "tree_boxes", "leader": "leader_action",
                 "share": "set_share"}[op]
        if op in OFF[backend]:
            print(f"rs/{backend} smoke {label} {size}: off ({OFF[backend][op][1]})", flush=True)
            continue
        samples = {"hand": [], "pruv": []}
        for i in range(4):
            for lane in ("hand", "pruv") if i % 2 == 0 else ("pruv", "hand"):
                result = run([exe, lane, repeats], env, payload + "\n")
                samples[lane].append(float(result.stderr))
        hand = statistics.median(samples["hand"])
        pruv = statistics.median(samples["pruv"])
        print(f"rs/{backend} smoke {label} {size}: hand {hand:.1f} ns, Pruv {pruv:.1f} ns, "
              f"ratio {pruv / max(hand, 1e-9):.3f}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("cases", "mutants", "perf"), default="cases")
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=20000)
    args = parser.parse_args()
    if args.random < 0:
        parser.error("--random must be nonnegative")
    if args.only == "perf" and any(OFF.values()):
        parser.error("performance requires structural parity on both backends")
    with tempfile.TemporaryDirectory(prefix="aen_panenear_", dir="/tmp") as tmp:
        work = Path(tmp)
        env = dict(os.environ, TMPDIR=str(work))
        fixed, cases = [], []
        if args.only != "perf":
            copy = args.lair_copy.resolve() if args.lair_copy else work / "lair"
            if not args.lair_copy:
                for source in SOURCES:
                    path = copy / source
                    path.parent.mkdir(parents=True, exist_ok=True)
                    repo = env.get("LAIR_REPO", str(Path.home() / "Projects/lair"))
                    path.write_text(run(["git", "-C", repo, "show", f"{COMMIT}:{source}"], env).stdout)
            fixed = json.loads(run(["node", HERE / "judge.mjs", copy, args.seed, 0], env).stdout)
            cases = json.loads(run(["node", HERE / "judge.mjs", copy, args.seed, args.random], env).stdout)
        compiler = env.get("PRUVC_RS")
        if not compiler:
            target = work / "target"
            run([tool("cargo"), "build", "--release", "--offline", "--manifest-path",
                 REPO / "pruvc-rs/Cargo.toml", "--target-dir", target, "--bin", "pruvc"], env)
            compiler = target / "release/pruvc"
        failed = False
        source = (HERE / "root.pruv").read_text()
        for backend in ("rust", "llvm"):
            exe, error = build(compiler, backend, source, work / backend, env)
            if error:
                raise RuntimeError(error)
            if args.only == "perf":
                smoke(exe, backend, env)
                continue
            diffs, off, kd = compare(exe, backend, cases, env)
            fixed_off = Counter(c["op"] for c in fixed if c["op"] in OFF[backend])
            print(f"rs/{backend}: {len(fixed)} fixed + {len(cases)-len(fixed)} seeded (seed {args.seed}); "
                  f"{len(cases)} hand cases, {len(cases)-sum(off.values())} Pruv cases, "
                  f"Pruv fixed exclusions {dict(fixed_off)}, "
                  f"{len(diffs)} unexplained differences, KD {dict(kd)}, off {dict(off)}", flush=True)
            for diff in diffs[:10]:
                print(diff, flush=True)
            failed |= bool(diffs)
            if args.only != "mutants" or diffs:
                continue
            killed = 0
            mutant_ops = {"prefer_far_overlap": "nearest", "tree_repeat_horizontal_a": "tree"}
            mutants = {name: edit for name, edit in MUTANTS.items()
                       if mutant_ops.get(name) not in OFF[backend]}
            for name, (old, new) in mutants.items():
                if source.count(old) != 1:
                    raise RuntimeError(f"nonunique mutation site: {name}")
                mutant, error = build(compiler, backend, source.replace(old, new), work / f"{backend}-{name}", env)
                rejected = any(json.loads(line).get("stage") == "verify"
                               for line in error.splitlines() if line.startswith("{"))
                if not mutant and not rejected:
                    raise RuntimeError(error)
                diffs = compare(mutant, backend, cases, env)[0] if mutant else []
                hit = next((case["label"] for lane, case, _ in diffs if lane == "pruv"), None)
                killed += bool(rejected or hit)
                result = "proof" if rejected else f"oracle ({hit})" if hit else "survived"
                print(f"rs/{backend} {name}: {result}", flush=True)
            print(f"rs/{backend}: {killed}/{len(mutants)} mutants killed", flush=True)
            failed |= killed != len(mutants)
        return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
