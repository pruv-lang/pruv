#!/usr/bin/env python3
"""LMAP-QX cases, mutants and Linux performance smoke."""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
import re
import shutil
from statistics import median
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto

SRC = "src/desktop/browser/read-tree.ts"
COMMIT = "5f14b25b"
PINNED = HERE / "pinned"
RANGES = {
    "roles": (17, 22), "nodeKey": (79, 79), "oneLine": (135, 135),
    "walk": (177, 215), "lineHead": (225, 235), "iframeIgnored": (237, 237),
    "lineDecision": (259, 268), "value": (278, 278),
}
HAND_ONLY = {"key"}
CELLS = ("protected_nodes L", "contains_field L", "line_choice M", "role compare tiny")
MUTANTS = {
    "omit_recorded": ("out, f.recorded || f.protected", "out, f.protected"),
    "omit_otp": ("out, f.recorded || f.protected || f.one_time_code || f.inspected",
                 "out, f.recorded || f.protected || f.inspected"),
    "ignore_contents": ("|| f.from_contents && (f.hidden || f.contains_field);", ";"),
    "show_button_secret": ('|| string_eq(role, role_button) ||', '||'),
    "ignore_frame": ("if !f.matching_frame || f.ignored || len(role) == 0",
                     "if f.ignored || len(role) == 0"),
    "ignore_editor": ("if f.editor { return LineChoice::Editor; }",
                      "if false { return LineChoice::Editor; }"),
    "ignore_aux_limit": ("if f.focus && f.aux_available {", "if f.focus {"),
    "lose_drag": ("if f.drag { return LineChoice::Drag; }", "if false { return LineChoice::Drag; }"),
    "no_static_dedup": ("len(name) == 0 || includes(parent_name, name)", "len(name) == 0"),
    "early_clip": ("while end < n && units < 120", "while end < n && units < 119"),
    "mark_nothing": ("marked[index] = true;", "marked[index] = false;"),
    "stop_at_parent": ("marked[index] = true;\n                parent = vec_get::<Topology>(nodes, index).parent;",
                       "marked[index] = true;\n                parent = None::<usize>;"),
    "under_inverted": ("if vec_get::<bool>(protected, index) { return true; }",
                       "if !vec_get::<bool>(protected, index) { return true; }"),
    "under_no_walk": ("parent = vec_get::<Topology>(nodes, index).parent;\n        below = index;",
                      "parent = None::<usize>;\n        below = index;"),
    "miss_textbox": ("return string_eq(role, role_textbox)\n        || string_eq(role, role_searchbox)",
                     "return string_eq(role, role_searchbox)"),
}


def run(cmd, *, data=None, check=True):
    result = subprocess.run(list(map(str, cmd)), cwd=REPO, input=data, text=True, capture_output=True)
    if check and result.returncode:
        raise RuntimeError(f"{cmd[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def cases_from_node(args, scratch):
    pinned = (PINNED / SRC).read_text(encoding="utf-8").splitlines()
    local = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
    if args.lair_copy:
        lines = (args.lair_copy / SRC).read_text(encoding="utf-8").splitlines()
    elif local.is_dir():
        lines = run(["git", "-C", local, "show", f"{COMMIT}:{SRC}"]).stdout.splitlines()
    else:
        lines = pinned
    parts = {}
    for label, (first, last) in RANGES.items():
        for i in range(first - 1, last):
            if i >= len(lines) or pinned[i] != lines[i]:
                raise ValueError(f"{COMMIT}:{SRC}:{i+1} differs ({label})")
        parts[label] = "\n".join(lines[first - 1:last])
    path = scratch / "lair-parts.json"
    path.write_text(json.dumps(parts), encoding="utf-8")
    result = run([os.environ.get("NODE", "node"), HERE / "judge.mjs", path, args.seed, args.random])
    cases = [json.loads(line) for line in result.stdout.splitlines()]
    stats = dict(sorted(Counter(case["kind"] for case in cases).items()))
    print(f"{len(cases)} cases {stats}; KD {sum(c['kd'] for c in cases)}", flush=True)
    return cases


def build(root, backend, out):
    out.mkdir()
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or str(Path.home() / ".cargo/bin/rustc")
    hand = HERE / "hand/treelines.rs"
    binding = out / "solution.rs"
    flags = []
    if backend == "hand":
        flags = ["--cfg", "hand_only"]
    else:
        compiler = os.environ.get("PRUVC_RS", str(REPO / "pruvc-rs/target/release/pruvc"))
        llvm = backend == "llvm"
        ir = out / "solution.ll"
        cmd = [compiler, root, "--manifest", root.with_name("pruv.json"), "--backend", backend,
               "--proof-cache", out.parent / "proof", "--module-cache", out.parent / "modules",
               "--emit", "ll" if llvm else "rs", "-o", ir if llvm else binding]
        if llvm:
            cmd += ["--rust-bindings", binding]
        result = run(cmd, check=False)
        if result.returncode:
            return None, result.stdout + result.stderr
        if llvm:
            clang = os.environ.get("CLANG", "clang")
            flags = ["--cfg", "llvm", *llvm_lto.bench_link_args(clang, ir, REPO / "pruvc/runtime.c", rustc=rustc)]
    main = out / "main.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                    .replace("@HAND@", str(hand)).replace("@SOL@", str(binding)), encoding="utf-8")
    exe = out / "runner"
    run([rustc, "--edition=2021", "-O", main, "-o", exe, *flags])
    return exe, None


def compare(exe, mode, cases):
    out = run([exe, "cases", mode], data="".join(c["input"] + "\n" for c in cases)).stdout.splitlines()
    if len(out) != len(cases):
        raise RuntimeError(f"{mode}: expected {len(cases)} rows, received {len(out)}")
    return [(c["label"], c["expected"], got, c["input"]) for c, got in zip(cases, out) if c["expected"] != got]


def verified_rejection(error):
    for line in error.splitlines():
        try:
            d = json.loads(line)
        except ValueError:
            continue
        if isinstance(d, dict) and d.get("stage") == "verify" and d.get("code") not in ("verify_unknown", "verify_resource_limit", "verify_timeout"):
            return True
    return False


def mutants(cases, work):
    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    killed = 0
    for name, (old, new) in MUTANTS.items():
        if source.count(old) != 1:
            raise ValueError(f"stale mutation {name}")
        d = work / name
        d.mkdir()
        shutil.copyfile(HERE / "pruv.json", d / "pruv.json")
        root = d / "root.pruv"
        root.write_text(source.replace(old, new), encoding="utf-8")
        exe, error = build(root, "rust", d / "out")
        if error:
            dead = verified_rejection(error)
            reason = error.strip().splitlines()[-1]
        else:
            differences = compare(exe, "pruv", cases)
            dead = bool(differences)
            reason = differences[0][0] if dead else "all cases matched"
        print(f"{name}: {'killed' if dead else 'survived'} ({reason})", flush=True)
        killed += dead
    print(f"mutants {killed}/{len(MUTANTS)}", flush=True)
    return killed == len(MUTANTS)


def sample(exe, mode, cell):
    result = run(["/usr/bin/time", "-v", exe, "perf", mode, cell])
    rss = re.search(r"Maximum resident set size \(kbytes\):\s*(\d+)", result.stderr)
    if not rss:
        raise RuntimeError("GNU time did not report max RSS")
    return (*map(float, result.stdout.split()), float(rss[1]))


def smoke(exes, rounds):
    over = []
    peak = 0
    for cell in CELLS:
        available = dict(exes)
        results = {mode: [] for mode in available}
        for r in range(rounds):
            order = list(available)
            if r % 2:
                order.reverse()
            for mode in order:
                results[mode].append(sample(available[mode], "hand" if mode == "hand" else "pruv", cell))
        medians = {k: list(map(median, zip(*v))) for k, v in results.items()}
        for mode, values in medians.items():
            ratios = [value / base if base else (float("inf") if value else 1) for base, value in zip(medians["hand"], values)]
            print(f"{cell} | {mode} | " + " | ".join(f"{v:.6g} ({x:.4f}x)" for v, x in zip(values, ratios)), flush=True)
            peak = max(peak, *ratios)
            for metric, ratio in zip(("time", "alloc", "heap", "RSS"), ratios):
                if ratio > 1:
                    over.append(f"{cell} {mode} {metric}: {ratio:.4f}x")
    for row in over:
        print(f"over 1.0x: {row}", flush=True)
    print(f"smoke max {peak:.4f}x")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=["cases", "mutants", "perf", "oracle"])
    parser.add_argument("--backend", choices=["both", "rust", "llvm", "hand"], default="both")
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=512)
    parser.add_argument("--rounds", type=int, default=7)
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1:
        parser.error("--random must be nonnegative and --rounds must be positive")
    if args.only == "mutants" and args.backend not in ("rust", "both"):
        parser.error("mutants use the rs/rust backend")
    run_dir = HERE / ".run"
    run_dir.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="qx-", dir=run_dir) as tmp:
        work = Path(tmp)
        os.environ["TMPDIR"] = tmp
        if args.only != "perf":
            cases = cases_from_node(args, work)
            port_cases = [case for case in cases if case["kind"] not in HAND_ONLY]
        if args.only == "oracle":
            return 0
        ok = True
        exes = {}
        backends = ["rust", "llvm"] if args.backend == "both" else [args.backend]
        for backend in dict.fromkeys(["hand", *backends]):
            try:
                exe, error = build(HERE / "root.pruv", backend, work / backend)
                if error:
                    raise RuntimeError(error)
                exes[backend] = exe
            except RuntimeError as error:
                print(f"{backend} build failed: {error}", file=sys.stderr, flush=True)
                ok = False
                continue
            if args.only in (None, "cases", "mutants"):
                mode = "hand" if backend == "hand" else "pruv"
                selected = cases if mode == "hand" else port_cases
                differences = compare(exe, mode, selected)
                print(f"{backend}: {len(selected)} cases, {len(differences)} differences", flush=True)
                for diff in differences[:10]:
                    print(repr(diff), flush=True)
                ok = ok and not differences
        if ok and args.only in (None, "mutants") and "rust" in exes:
            ok = mutants(port_cases, work)
        if ok and args.only in (None, "perf"):
            smoke(exes, args.rounds)
        return int(not ok)


if __name__ == "__main__":
    raise SystemExit(main())
