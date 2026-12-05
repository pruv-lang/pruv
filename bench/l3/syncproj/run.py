#!/usr/bin/env python3
"""Compare hand Rust and Pruv against the pinned Lair sync logic."""
import argparse
import json
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
COMMIT = "8bd72631"
SOURCES = ("src/backend/sync-engine.ts", "src/shared/sync-contract.ts")
MUTANTS = {
    "allow_unsafe_integer": ("vec_get::<i64>(n, i) > 9007199254740991",
                             "vec_get::<i64>(n, i) > 9007199254740992"),
    "lift_uuid_version": ("if i == 14 { c = 52; }", "if i == 14 { c = 53; }"),
    "merge_prefers_b_on_tie": ("vec_get::<i64>(b_n, index) > vec_get::<i64>(a_n, i)",
                               "vec_get::<i64>(b_n, index) >= vec_get::<i64>(a_n, i)"),
    "keep_false_execution": ("if kind == 3 && !truthy { return 0; }",
                             "if kind == 3 && truthy { return 0; }"),
    "cap_151": ("if units + step > 150 { break; }", "if units + step > 151 { break; }"),
    "ignore_reply": ("|| !string_eq(vec_get::<String>(winner_replies, j), vec_get::<String>(loser_replies, i))",
                     "|| false"),
}
CELLS = ("vv_leq-M", "need_copy-L", "safe_file_name-M", "turn_field-tiny")


def tool(name):
    return shutil.which(name) or Path.home() / ".cargo/bin" / name


def run(cmd, env, payload=None, check=True):
    result = subprocess.run(list(map(str, cmd)), cwd=HERE, env=env, input=payload,
                            capture_output=True, text=True, timeout=600)
    if check and result.returncode:
        raise RuntimeError(f"{cmd[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def build(compiler, backend, source, out, runtime, env):
    out.mkdir()
    root = out / "root.pruv"
    root.write_text(source, encoding="utf-8")
    manifest = out / "pruv.json"
    shutil.copyfile(HERE / "pruv.json", manifest)
    binding = out / "solution.rs"
    llvm = backend == "llvm"
    artifact = out / "solution.ll" if llvm else binding
    command = [compiler, root, "--manifest", manifest, "--backend", backend,
               "--proof-cache", out.parent / "proof", "--module-cache", out.parent / "modules",
               "--emit", "ll" if llvm else "rs", "-o", artifact]
    if llvm:
        command += ["--rust-bindings", binding]
    verified = run(command, env, check=False)
    if verified.returncode:
        diagnostic = verified.stdout + verified.stderr
        if '"stage": "verify"' in diagnostic:
            return None, diagnostic
        raise RuntimeError(diagnostic)

    link = []
    if llvm:
        generated = out / "generated.o"
        run([env.get("CLANG", "clang"), "-O2", "-Wno-override-module", "-c", artifact,
             "-o", generated], env)
        link = ["--cfg", "llvm", "-C", f"link-arg={generated}", "-C", f"link-arg={runtime}"]
    main = out / "main.rs"
    harness = (HERE / "harness.rs").read_text(encoding="utf-8")
    main.write_text(harness.replace("@SOL@", str(binding))
                    .replace("@HAND@", str(HERE / "hand/syncproj.rs")), encoding="utf-8")
    exe = out / "runner"
    run([tool("rustc"), "--edition=2021", "-O", main, "-o", exe, *link], env)
    return exe, ""


def compare(exe, cases, env, lanes=("hand", "pruv")):
    payload = "".join(case["input"] + "\n" for case in cases)
    lines = run([exe], env, payload).stdout.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"expected {len(cases)} lines, received {len(lines)}")
    differences = []
    for index, (line, case) in enumerate(zip(lines, cases)):
        if line.count("|") != len(lanes) - 1:
            raise RuntimeError(f"expected {len(lanes)} lanes: {line[:200]}")
        for lane, actual in zip(lanes, line.split("|")):
            if actual != case["expected"]:
                differences.append((index, lane, case, actual))
    return differences


def bench(exe, backend, rounds, env):
    for cell in CELLS:
        samples = {"hand": [], "pruv": []}
        for i in range(rounds):
            for lane in ("hand", "pruv") if i % 2 == 0 else ("pruv", "hand"):
                samples[lane].append(float(run([exe, "bench", lane, cell], env).stdout))
        hand, pruv = samples["hand"], samples["pruv"]
        ratio = statistics.median(p / h for h, p in zip(hand, pruv))
        print(f"rs/{backend} {cell}: hand {statistics.median(hand):.1f} ns, "
              f"Pruv {statistics.median(pruv):.1f} ns, ratio {ratio:.3f} (smoke)", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, help="directory containing both pinned TypeScript files")
    parser.add_argument("--hand-only", action="store_true", help="compare the hand Rust lane with Node")
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=600)
    parser.add_argument("--backend", action="append", choices=("rust", "llvm"))
    parser.add_argument("--bench", type=int, default=0, metavar="ROUNDS")
    args = parser.parse_args()
    if min(args.random, args.bench) < 0:
        parser.error("--random and --bench must be non-negative")
    backends = tuple(dict.fromkeys(args.backend or ("rust", "llvm")))
    with tempfile.TemporaryDirectory(prefix=".syncproj-", dir=HERE) as temp:
        work = Path(temp)
        env = dict(os.environ, TMPDIR=str(work))
        copy = args.lair_copy.resolve() if args.lair_copy else work / "lair"
        if args.lair_copy is None:
            lair = env.get("LAIR_REPO", str(Path.home() / "Projects/lair"))
            for source in SOURCES:
                path = copy / source
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(subprocess.run(
                    ["git", "-C", lair, "show", f"{COMMIT}:{source}"], env=env,
                    capture_output=True, check=True, timeout=60).stdout)
        judged = run(["node", HERE / "judge.mjs", copy, args.seed, args.random], env)
        sys.stderr.write(judged.stderr)
        cases = json.loads(judged.stdout)
        if args.hand_only:
            main = work / "main.rs"
            harness = (HERE / "harness.rs").read_text(encoding="utf-8")
            main.write_text(harness.replace("@HAND@", str(HERE / "hand/syncproj.rs")), encoding="utf-8")
            exe = work / "runner"
            run([tool("rustc"), "--edition=2021", "-O", "--cfg", "hand_only", main, "-o", exe], env)
            differences = compare(exe, cases, env, ("hand",))
            print(f"hand: {len(cases)} cases, {len(differences)} diffs")
            for diff in differences[:10]:
                print(diff)
            if not differences:
                for cell in CELLS if args.bench else ():
                    samples = [float(run([exe, "bench", "hand", cell], env).stdout)
                               for _ in range(args.bench)]
                    print(f"hand {cell}: {statistics.median(samples):.1f} ns (smoke)")
            return int(bool(differences))
        compiler = env.get("PRUVC_RS")
        if not compiler:
            target = work / "target"
            run([tool("cargo"), "build", "--release", "--offline", "--manifest-path",
                 REPO / "pruvc-rs/Cargo.toml", "--target-dir", target, "--bin", "pruvc"], env)
            compiler = target / "release/pruvc"
        runtime = work / "runtime.o"
        if "llvm" in backends:
            run([env.get("CLANG", "clang"), "-O2", "-std=c11", "-DPRUV_RUST_ALLOCATOR",
                 "-c", REPO / "pruvc/runtime.c", "-o", runtime], env)

        failed = False
        source = (HERE / "root.pruv").read_text(encoding="utf-8")
        for backend in backends:
            exe, error = build(compiler, backend, source, work / backend, runtime, env)
            if exe is None:
                raise RuntimeError(error)
            differences = compare(exe, cases, env)
            killed = 0
            for name, (old, new) in MUTANTS.items():
                if source.count(old) != 1:
                    raise RuntimeError(f"expected a unique mutation site: {name}")
                mutant, _ = build(compiler, backend, source.replace(old, new),
                                  work / f"{backend}-{name}", runtime, env)
                changed = mutant and any(diff[1] == "pruv" for diff in compare(mutant, cases, env))
                killed += bool(mutant is None or changed)
                print(f"rs/{backend} {name}: {'proof' if mutant is None else 'oracle' if changed else 'survived'}",
                      flush=True)
            print(f"rs/{backend}: {len(cases)} cases per lane, {len(differences)} unexplained diffs, "
                  f"{killed}/{len(MUTANTS)} mutants killed", flush=True)
            for diff in differences[:10]:
                print(diff)
            failed |= bool(differences) or killed != len(MUTANTS)
            if args.bench and not differences:
                bench(exe, backend, args.bench, env)
        return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
