#!/usr/bin/env python3
"""Judge the window geometry ports against the pinned Lair source, or time smoke cells."""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
import re
import shutil
import statistics
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
COMMIT = "8bd72631"
SOURCES = ("src/desktop/work-window-state.ts",)

# Keys are protocol operations, values map guarded calls to their documented gap.
OFF = {"rust": {}, "llvm": {}}
MUTANTS = {
    "drop_minimum": ("|| w < min_size() || h < min_size() {", "|| w < 99 || h < min_size() {"),
    "keep_eleven": ("start > 0 && count < max_windows()", "start > 0 && count < 11"),
    "prefer_last_tie": ("if area > best_area {", "if area >= best_area {"),
    "exclude_visibility_boundary": ("common.width >= min(w, min_visible_width())",
                                    "common.width > min(w, min_visible_width())"),
    "center_on_best": ("round_half(area_w[0] - width)", "round_half(area_w[best] - width)"),
}
MUTANT_OP = dict(drop_minimum="parse", keep_eleven="plan", prefer_last_tie="fit",
                 exclude_visibility_boundary="fit", center_on_best="fit")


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
    hand = HERE / "hand/winfit.rs"
    # The guarded harness arms still type-check. Their stubs fail if reached.
    with binding.open("a") as f:
        for fn, _ in OFF[backend].values():
            declaration = re.search(rf"^pub fn {fn}\([^{{]+", hand.read_text(), re.M)[0]
            f.write(f'\n#[allow(unused_variables)]\n{declaration}{{ unreachable!("off entry") }}\n')
    link = []
    if llvm:
        clang = env.get("CLANG") or shutil.which("clang")
        generated, runtime = out / "generated.o", out.parent / "runtime.o"
        run([clang, "-O2", "-Wno-override-module", "-c", artifact, "-o", generated], env)
        if not runtime.exists():
            run([clang, "-O2", "-std=c11", "-DPRUV_RUST_ALLOCATOR", "-c",
                 REPO / "pruvc/runtime.c", "-o", runtime], env)
        link = ["-C", f"link-arg={generated}", "-C", f"link-arg={runtime}"]
    main = out / "main.rs"
    main.write_text((HERE / "harness.rs").read_text()
                    .replace("@SOL@", str(binding)).replace("@HAND@", str(hand)))
    exe = out / "runner"
    cfg = [arg for op in OFF[backend] for arg in ("--cfg", f"off_{op}")]
    run([tool("rustc"), "--edition=2021", "-O", main, "-o", exe, *cfg, *link], env)
    return exe, ""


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
            elif list(map(int, value.split())) != expected:
                diffs.append((lane, case, value))
    return diffs, off, kd


def perf_inputs():
    yield "fit", "fit 100 100 500 400 0 0 800 600 800 0 800 600 -800 0 800 600 0 -600 800 600"
    yield "plan", "plan " + " ".join(f"63 {i} {-i} 500 400 {i + 1}" for i in range(20))


def smoke(exe, backend, env):
    for op, payload in perf_inputs():
        label = {"fit": "fit_bounds", "plan": "parse_window_plan"}[op]
        size, repeats = "M", 20000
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
    parser.add_argument("--random", type=int, default=100)
    args = parser.parse_args()
    if args.random < 0:
        parser.error("--random must be nonnegative")
    with tempfile.TemporaryDirectory(prefix=".winfit-", dir=HERE) as tmp:
        work = Path(tmp)
        env = dict(os.environ, TMPDIR=str(work))
        cases = []
        if args.only != "perf":
            copy = args.lair_copy.resolve() if args.lair_copy else work / "lair"
            if not args.lair_copy:
                for source in SOURCES:
                    path = copy / source
                    path.parent.mkdir(parents=True, exist_ok=True)
                    repo = env.get("LAIR_REPO", str(Path.home() / "Projects/lair"))
                    path.write_text(run(["git", "-C", repo, "show", f"{COMMIT}:{source}"], env).stdout)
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
            print(f"rs/{backend}: {len(cases)} hand cases, {len(cases)-sum(off.values())} Pruv cases, "
                  f"{len(diffs)} unexplained differences, KD {dict(kd)}, off {dict(off)}", flush=True)
            for diff in diffs[:10]:
                print(diff, flush=True)
            failed |= bool(diffs)
            if args.only != "mutants" or diffs:
                continue
            killed = 0
            mutants = {name: edit for name, edit in MUTANTS.items()
                       if MUTANT_OP[name] not in OFF[backend]}
            for name, (old, new) in mutants.items():
                if source.count(old) != 1:
                    raise RuntimeError(f"nonunique mutation site: {name}")
                mutant, error = build(compiler, backend, source.replace(old, new), work / f"{backend}-{name}", env)
                rejected = any(json.loads(line).get("stage") == "verify"
                               for line in error.splitlines() if line.startswith("{"))
                if not mutant and not rejected:
                    raise RuntimeError(error)
                changed = mutant and any(diff[0] == "pruv" for diff in compare(mutant, backend, cases, env)[0])
                killed += bool(rejected or changed)
                print(f"rs/{backend} {name}: {'proof' if rejected else 'oracle' if changed else 'survived'}",
                      flush=True)
            print(f"rs/{backend}: {killed}/{len(mutants)} mutants killed", flush=True)
            failed |= killed != len(mutants)
        return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
