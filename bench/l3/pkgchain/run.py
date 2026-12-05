#!/usr/bin/env python3
"""Compare the package-chain ports with the pinned Lair functions."""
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
SOURCE = "src/renderer/files-panel.ts"
MUTANTS = {
    "prefix_separator": ("if key[i] != base[i]", "if key[i] == base[i]"),
    "child_precedence": ("if child >= 0 { return child; }", "if child > 0 { return child; }"),
    "chain_cutoff": ("while len(chain) < chain_max()\n    invariant 1",
                     "while len(chain) < chain_max() - 1\n    invariant 1"),
    "label_separator": ('move out, "."', 'move out, ":"'),
    "prune_cutoff": ("changed[j] < seq - 100", "changed[j] <= seq - 100"),
}
CELLS = {"chain_of": "L", "is_source_root": "L", "note_changed": "L", "chain_label": "M"}


def tool(name):
    return shutil.which(name) or Path.home() / ".cargo/bin" / name


def run(cmd, env, payload=None, check=True):
    p = subprocess.run(list(map(str, cmd)), env=env, cwd=HERE, input=payload,
                       text=True, capture_output=True, timeout=600)
    if check and p.returncode:
        raise RuntimeError(f"{cmd[0]} exited {p.returncode}\n{p.stdout}{p.stderr}")
    return p


def build(compiler, backend, source, out, env):
    out.mkdir()
    root = out / "root.pruv"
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
                    .replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/pkgchain.rs")))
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
        if backend == "llvm" and case["input"].startswith("note "):
            off += 1
            if pruv != "off":
                raise RuntimeError("LLVM note_changed must be reported off (LMAPHM-G1)")
        elif pruv != case["expected"]:
            diffs.append((i, "pruv", case, pruv))
    return diffs, off


def smoke(exe, backend, env, rounds):
    for cell, size in CELLS.items():
        if backend == "llvm" and cell == "note_changed":
            print("rs/llvm note_changed L: off (LMAPHM-G1)", flush=True)
            continue
        samples = {"hand": [], "pruv": []}
        for i in range(rounds):
            for lane in ("hand", "pruv") if i % 2 == 0 else ("pruv", "hand"):
                samples[lane].append(float(run([exe, "bench", lane, cell], env).stdout))
        ratios = [p / h for h, p in zip(samples["hand"], samples["pruv"])]
        print(f"rs/{backend} {cell} {size}: hand {statistics.median(samples['hand']):.1f} ns, "
              f"Pruv {statistics.median(samples['pruv']):.1f} ns, ratio {statistics.median(ratios):.3f} "
              f"({min(ratios):.3f}-{max(ratios):.3f})", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=600)
    parser.add_argument("--backend", choices=("rust", "llvm"), action="append")
    parser.add_argument("--bench", type=int, default=0, metavar="ROUNDS",
                        help="also run this many alternating performance rounds per cell")
    args = parser.parse_args()
    if min(args.random, args.bench) < 0:
        parser.error("--random and --bench must be non-negative")
    with tempfile.TemporaryDirectory(prefix=".pkgchain-", dir=HERE) as tmp:
        work = Path(tmp)
        env = dict(os.environ, TMPDIR=str(work))
        copy = args.lair_copy.resolve() if args.lair_copy else work / "lair"
        if not args.lair_copy:
            path = copy / SOURCE
            path.parent.mkdir(parents=True)
            path.write_text(run(["git", "-C", env.get("LAIR_REPO", str(Path.home() / "Projects/lair")),
                                 "show", f"{COMMIT}:{SOURCE}"], env).stdout)
        cases = json.loads(run(["node", HERE / "judge.mjs", copy, args.seed, args.random], env).stdout)
        compiler = env.get("PRUVC_RS")
        if not compiler:
            target = work / "target"
            run([tool("cargo"), "build", "--release", "--offline", "--manifest-path",
                 REPO / "pruvc-rs/Cargo.toml", "--target-dir", target, "--bin", "pruvc"], env)
            compiler = target / "release/pruvc"
        failed = False
        source = (HERE / "root.pruv").read_text()
        for backend in args.backend or ("rust", "llvm"):
            original = source
            if backend == "llvm":
                # LMAPHM-G1: read Vec<String> plus inout arrays cannot be exported.
                original = original.replace("pub fn note_changed(", "fn note_changed(", 1)
            exe, error = build(compiler, backend, original, work / backend, env)
            if error:
                raise RuntimeError(error)
            diffs, off = compare(exe, backend, cases, env)
            killed = 0
            mutants = {name: edit for name, edit in MUTANTS.items()
                       if backend != "llvm" or name != "prune_cutoff"}
            for name, (old, new) in mutants.items():
                if original.count(old) != 1:
                    raise RuntimeError(f"expected a unique mutation site: {name}")
                mutant, error = build(compiler, backend, original.replace(old, new),
                                      work / f"{backend}-{name}", env)
                rejected = '"stage": "verify"' in error
                if not mutant and not rejected:
                    raise RuntimeError(error)
                changed = mutant and any(diff[1] == "pruv" for diff in compare(mutant, backend, cases, env)[0])
                killed += bool(rejected or changed)
                print(f"rs/{backend} {name}: {'proof' if rejected else 'oracle' if changed else 'survived'}",
                      flush=True)
            print(f"rs/{backend}: {len(cases)} hand cases, {len(cases)-off} Pruv cases, "
                  f"{len(diffs)} unexplained diffs, {killed}/{len(mutants)} mutants killed, "
                  f"{sum(c['kd'] for c in cases)} KD-1 cases, {off} Pruv cases off"
                  f"{' (LMAPHM-G1)' if off else ''}", flush=True)
            for diff in diffs[:10]:
                print(diff)
            failed |= bool(diffs) or killed != len(mutants)
            if args.bench and not diffs:
                smoke(exe, backend, env, args.bench)
        return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
