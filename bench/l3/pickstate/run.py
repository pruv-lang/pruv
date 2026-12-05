#!/usr/bin/env python3
"""Compare the two ports with the pinned Lair excerpts and run mutation checks."""
import argparse
import json
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
COMMIT = "8bd72631"
SOURCES = ("src/renderer/migrate-threads.ts", "src/renderer/question-picks.ts",
           "src/shared/requests/migrate.ts")
MUTANTS = (
    ("folder_boundary", "if n > folder_limit()", "if n >= folder_limit()"),
    ("chat_boundary", "count[r] > chat_limit()", "count[r] >= chat_limit()"),
    ("default_count", "if mode[r] == 1 { total = total + 1; }",
     "if mode[r] == 1 { total = total + 0; }"),
    ("separator", 'move out, ", "', 'move out, ";"'),
)
CELLS = ("picked_counts", "picked_over", "pick_thread", "answer_of", "find_option", "dedup")


def tool(name):
    return shutil.which(name) or Path.home() / ".cargo/bin" / name


def run(cmd, env, payload=None, check=True):
    p = subprocess.run(list(map(str, cmd)), env=env, cwd=HERE, input=payload,
                       text=True, capture_output=True, timeout=600)
    if check and p.returncode:
        raise RuntimeError(f"{cmd[0]} exited {p.returncode}\n{p.stdout}{p.stderr}")
    return p


def build(compiler, backend, root, out, env):
    out.mkdir()
    binding = out / "solution.rs"
    llvm = backend == "llvm"
    artifact = out / "solution.ll" if llvm else binding
    cmd = [compiler, root, "--manifest", root.with_name("pruv.json"),
           "--backend", backend, "--proof-cache", out.parent / "proof",
           "--module-cache", out.parent / "modules", "--emit", "ll" if llvm else "rs",
           "-o", artifact]
    if llvm:
        cmd += ["--rust-bindings", binding]
    verified = run(cmd, env, check=False)
    if verified.returncode:
        return None, verified.stdout + verified.stderr
    link = []
    if llvm:
        clang = env.get("CLANG") or shutil.which("clang")
        generated, runtime = out / "generated.o", out / "runtime.o"
        run([clang, "-O2", "-Wno-override-module", "-c", artifact, "-o", generated], env)
        run([clang, "-O2", "-std=c11", "-DPRUV_RUST_ALLOCATOR", "-c",
             REPO / "pruvc/runtime.c", "-o", runtime], env)
        link = ["--cfg", "llvm", "-C", f"link-arg={generated}", "-C", f"link-arg={runtime}"]
    main = out / "main.rs"
    main.write_text((HERE / "harness.rs").read_text()
                    .replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/pickstate.rs")))
    exe = out / "runner"
    run([tool("rustc"), "--edition=2021", "-O", main, "-o", exe, *link], env)
    return exe, ""


def compare(exe, backend, cases, env):
    payload = "".join(c["input"] + "\n" for c in cases)
    lines = run([exe], env, payload).stdout.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"expected {len(cases)} lines, received {len(lines)}")
    diffs = []
    off = 0
    for i, (line, case) in enumerate(zip(lines, cases)):
        hand, pruv = line.split("|")
        if hand != case["expected"]:
            diffs.append((i, "hand", case, hand))
        if backend == "llvm" and case["input"].startswith("choose "):
            off += 1
            if pruv != "off":
                raise RuntimeError("LLVM choose must be reported off")
        elif pruv != case["expected"]:
            diffs.append((i, "pruv", case, pruv))
    return diffs, off


def bench(exe, backend, env, rounds):
    for cell in CELLS:
        samples = {"hand": [], "pruv": []}
        for i in range(rounds):
            for lane in ("hand", "pruv") if i % 2 == 0 else ("pruv", "hand"):
                samples[lane].append(float(run([exe, "bench", lane, cell], env).stdout))
        ratios = [p / h for h, p in zip(samples["hand"], samples["pruv"])]
        print(f"rs/{backend} {cell} L: hand {statistics.median(samples['hand']):.1f} ns, "
              f"Pruv {statistics.median(samples['pruv']):.1f} ns, ratio {statistics.median(ratios):.3f} "
              f"({min(ratios):.3f}-{max(ratios):.3f})", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=600)
    parser.add_argument("--backend", choices=("rust", "llvm"), action="append")
    parser.add_argument("--bench", type=int, default=0, metavar="ROUNDS",
                        help="perf smoke only (no cases, no mutants)")
    args = parser.parse_args()
    if args.random < 0:
        parser.error("--random must be non-negative")
    with tempfile.TemporaryDirectory(prefix=".pickstate-", dir=HERE) as tmp:
        work = Path(tmp)
        env = dict(os.environ, TMPDIR=str(work))
        copy = args.lair_copy.resolve() if args.lair_copy else work / "lair"
        if not args.lair_copy:
            for file in SOURCES:
                path = copy / file
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(run(["git", "-C", env.get("LAIR_REPO", str(Path.home() / "Projects/lair")), "show",
                                     f"{COMMIT}:{file}"], env).stdout)
        cases = json.loads(run(["node", HERE / "judge.mjs", copy, args.seed, args.random], env).stdout)
        compiler = env.get("PRUVC_RS")
        if not compiler:
            target = work / "target"
            run([tool("cargo"), "build", "--release", "--offline", "--manifest-path",
                 REPO / "pruvc-rs/Cargo.toml", "--target-dir", target, "--bin", "pruvc"], env)
            compiler = target / "release/pruvc"
        failed = False
        for backend in args.backend or ("rust", "llvm"):
            root = HERE / "root.pruv"
            original = root.read_text()
            if backend == "llvm":
                # LMAPHM-G1 prevents exporting this read-vector + inout entry.
                lane = work / "llvm-source"
                lane.mkdir()
                root = lane / root.name
                shutil.copyfile(HERE / "pruv.json", root.with_name("pruv.json"))
                original = original.replace("pub fn choose(", "fn choose(", 1)
                root.write_text(original)
            exe, error = build(compiler, backend, root, work / backend, env)
            if error:
                raise RuntimeError(error)
            if args.bench:
                bench(exe, backend, env, args.bench)
                continue
            diffs, off = compare(exe, backend, cases, env)
            killed = 0
            for name, old, new in MUTANTS:
                if old not in original:
                    raise RuntimeError(f"mutation site missing: {name}")
                lane = work / f"{backend}-{name}"
                lane.mkdir()
                mutant = lane / "root.pruv"
                mutant.write_text(original.replace(old, new, 1))
                shutil.copyfile(HERE / "pruv.json", lane / "pruv.json")
                mutant_exe, error = build(compiler, backend, mutant, lane / "out", env)
                rejected = '"stage": "verify"' in error
                if not mutant_exe and not rejected:
                    raise RuntimeError(error)
                changed = mutant_exe and compare(mutant_exe, backend, cases, env)[0]
                killed += bool(rejected or changed)
                print(f"rs/{backend} {name}: {'proof' if rejected else 'oracle' if changed else 'survived'}",
                      flush=True)
            print(f"rs/{backend}: {len(cases)-off} cases, {len(diffs)} unexplained diffs, "
                  f"{killed}/{len(MUTANTS)} mutants killed, {sum(c['kd'] for c in cases)} KD cases, "
                  f"{off} Pruv cases off", flush=True)
            for diff in diffs[:10]:
                print(diff)
            failed |= bool(diffs) or killed != len(MUTANTS)
        return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
