#!/usr/bin/env python3
"""Compare the Git -z parsers with the pinned Lair oracle."""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
PIN = "8bd72631:src/backend/checkpoints.ts"
LOCAL_COMPILER = Path.home() / "Projects/pruv/pruvc-rs/target/release/pruvc"
CELLS = ("names-L", "status_pairs-M", "status_pairs-L", "numstat-M", "tree-M", "tree-L")
MUTANTS = {
    "double_dot": ("if dot && b == 46", "if dot && b == 95"),
    "short_name": ("out, i64(start)", "out, i64(i - 1)"),
    "wrong_status_start": ("spans, i64(status_start)", "spans, 0"),
    "repeat_keeps_wrong_count": ("removed[row], entry.removed)", "removed[row], entry.added)"),
    "link_as_exec": ("kind = 2;", "kind = 1;"),
}


def run(command, env, payload=None, check=True):
    result = subprocess.run(list(map(str, command)), cwd=env["TMPDIR"], env=env,
                            input=payload, capture_output=True, text=True, timeout=600)
    if check and result.returncode:
        raise RuntimeError(result.stdout + result.stderr)
    return result


def build(compiler, backend, source, out, runtime, env):
    out.mkdir()
    root = out / "root.pruv"
    root.write_text(source)
    manifest = out / "pruv.json"
    shutil.copyfile(HERE / "pruv.json", manifest)
    binding = out / "solution.rs"
    llvm = backend == "llvm"
    artifact = out / "solution.ll" if llvm else binding
    cmd = [compiler, root, "--manifest", manifest, "--backend", backend, "--emit",
           "ll" if llvm else "rs", "-o", artifact, "--proof-cache", out.parent / "proof",
           "--module-cache", out.parent / "modules"]
    if llvm:
        cmd += ["--rust-bindings", binding]
    result = run(cmd, env, check=False)
    if result.returncode:
        diagnostic = result.stdout + result.stderr
        errors = []
        for line in diagnostic.splitlines():
            try:
                errors.append(json.loads(line))
            except json.JSONDecodeError:
                pass
        proof = bool(errors) and all(isinstance(e, dict) and e.get("stage") == "verify"
                                    and e.get("code") != "verify_unknown" for e in errors)
        return None, diagnostic, proof
    link = []
    if llvm:
        obj = out / "generated.o"
        run([env["CLANG"], "-O2", "-Wno-override-module", "-c", artifact, "-o", obj], env)
        link = ["-C", f"link-arg={obj}", "-C", f"link-arg={runtime}"]
    main = out / "main.rs"
    main.write_text((HERE / "harness.rs").read_text().replace("@SOL@", str(binding))
                    .replace("@HAND@", str(HERE / "hand/gitzparse.rs")))
    exe = out / "runner"
    run([env["RUSTC"], "--edition=2021", "-O", main, "-o", exe, *link], env)
    return exe, "", False


def compare(exe, cases, env):
    payload = "".join(case["input"] + "\n" for case in cases)
    output = run([exe], env, payload).stdout.splitlines()
    if len(output) != len(cases):
        raise RuntimeError(f"expected {len(cases)} results, got {len(output)}")
    diffs = []
    known = Counter()
    for case, row in zip(cases, output):
        hand, pruv = row.split("|")
        if hand != case["expected"]:
            diffs.append(("hand", case, hand))
        if pruv != case["expected"]:
            diffs.append(("pruv", case, pruv))
        if "known" in case:
            known[case["known"]] += 1
    return diffs, known


def perf(exe, backend, rounds, sizes, env):
    for cell in CELLS:
        samples = {"hand": [], "pruv": []}
        n = sizes[cell.endswith("-L")]
        for i in range(rounds):
            for lane in ("hand", "pruv") if i % 2 == 0 else ("pruv", "hand"):
                samples[lane].append(float(run([exe, "bench", lane, cell, n], env).stdout))
        hand, pruv = samples["hand"], samples["pruv"]
        ratio = statistics.median(p / h for h, p in zip(hand, pruv))
        print(f"rs/{backend} {cell} n={n} hand {statistics.median(hand):.1f} ns "
              f"pruv {statistics.median(pruv):.1f} ns ratio {ratio:.3f}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--backend", choices=("rust", "llvm"), action="append")
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=600)
    parser.add_argument("--rounds", type=int, default=3)
    parser.add_argument("--sizes", default="128,8192", metavar="M,L")
    parser.add_argument("--only", choices=("cases", "mutants", "perf"), default="cases")
    args = parser.parse_args()
    try:
        sizes = tuple(map(int, args.sizes.split(",")))
    except ValueError:
        parser.error("--sizes must be M,L with positive integers")
    if len(sizes) != 2 or min(sizes) < 1 or args.rounds < 1 or args.random < 0:
        parser.error("--sizes and --rounds must be positive, --random must be nonnegative")

    repo_compiler = REPO / "pruvc-rs/target/release/pruvc"
    compiler = Path(os.environ.get("PRUVC_RS", repo_compiler if repo_compiler.is_file()
                                  else LOCAL_COMPILER)).expanduser().resolve()
    if not compiler.is_file():
        parser.error("set PRUVC_RS to an existing release compiler")
    backends = tuple(dict.fromkeys(args.backend or ["rust", "llvm"]))
    source = (HERE / "root.pruv").read_text()
    failed = False
    with tempfile.TemporaryDirectory(prefix=".gitzparse-", dir=HERE) as temp:
        work = Path(temp)
        env = dict(os.environ, TMPDIR=temp)
        env.setdefault("RUSTC", shutil.which("rustc") or str(Path.home() / ".cargo/bin/rustc"))
        env.setdefault("CLANG", shutil.which("clang") or "clang")
        cases = []
        if args.only != "perf":
            copy = args.lair_copy.resolve() if args.lair_copy else work / "lair"
            if not args.lair_copy:
                copy.mkdir()
                lair = Path(env.get("LAIR_REPO", "~/Projects/lair")).expanduser().resolve()
                original = run(["git", "-C", lair, "show", PIN], env).stdout
                (copy / "checkpoints.ts").write_text(original)
            cases = json.loads(run(["node", HERE / "judge.mjs", copy, args.seed, args.random], env).stdout)

        runtime = work / "runtime.o"
        if "llvm" in backends:
            run([env["CLANG"], "-O2", "-std=c11", "-DPRUV_RUST_ALLOCATOR",
                 "-c", REPO / "pruvc/runtime.c", "-o", runtime], env)

        for backend in backends:
            exe, diagnostic, _ = build(compiler, backend, source, work / backend, runtime, env)
            if not exe:
                print(f"rs/{backend}: {diagnostic}", flush=True)
                failed = True
                continue
            if args.only == "perf":
                perf(exe, backend, args.rounds, sizes, env)
                continue
            if args.only == "cases":
                differences, known = compare(exe, cases, env)
                failed |= bool(differences)
                print(f"rs/{backend}: {len(cases)} hand and Pruv cases, "
                      f"{len(differences)} unexplained diffs, {dict(known)}", flush=True)
                for diff in differences[:10]:
                    print(diff)
                continue
            killed = 0
            for name, (old, new) in MUTANTS.items():
                if source.count(old) != 1:
                    raise RuntimeError(f"expected a unique mutation site: {name}")
                mutant, error, proof = build(compiler, backend, source.replace(old, new),
                                             work / f"{backend}-{name}", runtime, env)
                oracle = bool(mutant and any(lane == "pruv" for lane, _, _ in compare(mutant, cases, env)[0]))
                killed += bool(proof or oracle)
                verdict = "proof" if proof else "oracle" if oracle else "survived" if mutant else "blocked"
                print(f"rs/{backend} {name}: {verdict}", flush=True)
                if verdict == "blocked":
                    print(error)
            print(f"rs/{backend}: {killed}/{len(MUTANTS)} mutants killed", flush=True)
            failed |= killed != len(MUTANTS)
    return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
