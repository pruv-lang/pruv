#!/usr/bin/env python3
"""Run the Lair theme oracle against hand Rust and both verified Pruv back ends."""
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
SOURCES = tuple(f"src/{name}.ts" for name in (
    "logic/theme-apply", "logic/theme-values", "logic/theme-fonts",
    "shared/theme-catalog", "shared/conversation-color"))
MUTANTS = {
    "channel_round_down": ("(number.micro + 500000)", "(number.micro + 499999)"),
    "alpha_254": ("(micro * 255 + unit / 2)", "(micro * 254 + unit / 2)"),
    "length_no_px": ('if row_kind == 1 { out = string_push_str(move out, "px"); }',
                     'if row_kind == 1 { out = string_push_str(move out, ""); }'),
    "ignore_layer": ("layer[i] == 0 || layer[i] == scheme + 1", "layer[i] == 0"),
    "tile_no_repeat": ('if fit_index == 2 { repeat = "repeat"; }',
                       'if fit_index == 2 { repeat = "no-repeat"; }'),
    "skip_terminal_keys": ('starts_with(key, "terminal.") || starts_with(key, "code.")',
                           'starts_with(key, "code.")'),
}
CELLS = {"parse_color-M": 20000, "theme_vars-L": 100, "asset_url-M": 10000}


def tool(name):
    return shutil.which(name) or Path.home() / ".cargo/bin" / name


def run(command, env, payload=None, check=True):
    result = subprocess.run(list(map(str, command)), cwd=HERE, env=env, input=payload,
                            capture_output=True, text=True, timeout=600)
    if check and result.returncode:
        raise RuntimeError(f"{command[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def build(compiler, backend, source, directory, runtime, env):
    directory.mkdir()
    root = directory / "root.pruv"
    root.write_text(source, encoding="utf-8")
    manifest = directory / "pruv.json"
    shutil.copyfile(HERE / "pruv.json", manifest)
    binding = directory / "solution.rs"
    llvm = backend == "llvm"
    artifact = directory / "solution.ll" if llvm else binding
    command = [compiler, root, "--manifest", manifest, "--backend", backend,
               "--proof-cache", directory.parent / "proof", "--module-cache", directory.parent / "modules",
               "--emit", "ll" if llvm else "rs", "-o", artifact]
    if llvm:
        command += ["--rust-bindings", binding]
    verified = run(command, env, check=False)
    if verified.returncode:
        diagnostic = verified.stdout + verified.stderr
        reports = []
        for line in diagnostic.splitlines():
            try:
                reports.append(json.loads(line))
            except json.JSONDecodeError:
                continue
        if reports and all(isinstance(item, dict) and item.get("stage") == "verify"
                           and item.get("code") != "verify_unknown" for item in reports):
            return None, diagnostic
        raise RuntimeError(f"rs/{backend}: {compiler} exited {verified.returncode}\n{diagnostic}")

    link = []
    if llvm:
        obj = directory / "solution.o"
        run([env.get("CLANG", "clang"), "-O2", "-Wno-override-module", "-c", artifact, "-o", obj], env)
        link = ["--cfg", "llvm", "-C", f"link-arg={obj}", "-C", f"link-arg={runtime}"]
    driver = directory / "main.rs"
    harness = (HERE / "harness.rs").read_text(encoding="utf-8")
    driver.write_text(harness.replace("@HAND@", str(HERE / "hand/themeapply.rs"))
                      .replace("@SOL@", str(binding)), encoding="utf-8")
    exe = directory / "runner"
    run([tool("rustc"), "--edition=2021", "-O", driver, "-o", exe, *link], env)
    return exe, ""


def payload(cases):
    return "".join(case["input"] + "\n" for case in cases)


def compare(exe, cases, env):
    lines = run([exe], env, payload(cases)).stdout.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"expected {len(cases)} lines, received {len(lines)}")
    differences = []
    for index, (line, case) in enumerate(zip(lines, cases)):
        hand, pruv = line.split("|", 1)
        for lane, actual in (("hand", hand), ("pruv", pruv)):
            if actual != case["expected"]:
                differences.append((index, lane, case, actual))
    return differences


def bench(exe, backend, cases, rounds, env):
    for cell, iters in CELLS.items():
        data = payload(case for case in cases if case.get("cell") == cell)
        samples = {"hand": [], "pruv": []}
        for i in range(rounds):
            for lane in ("hand", "pruv") if i % 2 == 0 else ("pruv", "hand"):
                result = run([exe, lane, iters], env, data)
                samples[lane].append(statistics.mean(map(float, result.stdout.splitlines())))
        hand, pruv = samples["hand"], samples["pruv"]
        ratio = statistics.median(p / h for h, p in zip(hand, pruv))
        print(f"rs/{backend} {cell}: hand {statistics.median(hand):.1f} ns, "
              f"Pruv {statistics.median(pruv):.1f} ns, ratio {ratio:.3f} (smoke)", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=600)
    parser.add_argument("--backend", action="append", choices=("rust", "llvm"))
    parser.add_argument("--bench", type=int, default=0, metavar="ROUNDS")
    args = parser.parse_args()
    if min(args.random, args.bench) < 0:
        parser.error("--random and --bench must be non-negative")

    backends = tuple(dict.fromkeys(args.backend or ("rust", "llvm")))
    with tempfile.TemporaryDirectory(prefix=".themeapply-", dir=HERE) as temporary:
        work = Path(temporary)
        env = dict(os.environ, TMPDIR=str(work))
        copy = args.lair_copy.resolve() if args.lair_copy else work / "lair"
        if args.lair_copy is None:
            lair = env.get("LAIR_REPO", str(Path.home() / "Projects/lair"))
            for source_path in SOURCES:
                path = copy / source_path
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(run(["git", "-C", lair, "show", f"{COMMIT}:{source_path}"], env).stdout,
                                encoding="utf-8")
        cases = json.loads(run(["node", HERE / "judge.mjs", copy, args.seed, args.random], env).stdout)
        compiler = Path(env.get("PRUVC_RS", REPO / "pruvc-rs/target/release/pruvc")).expanduser().resolve()
        if not compiler.is_file():
            raise RuntimeError(f"compiler not found: {compiler}. Set PRUVC_RS to an existing pruvc binary.")
        runtime = work / "runtime.o"
        if "llvm" in backends:
            run([env.get("CLANG", "clang"), "-O2", "-std=c11", "-DPRUV_RUST_ALLOCATOR", "-c",
                 REPO / "pruvc/runtime.c", "-o", runtime], env)

        source = (HERE / "root.pruv").read_text(encoding="utf-8")
        failed = False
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
            known = sum("difference" in case for case in cases)
            print(f"rs/{backend}: {len(cases)} cases per lane ({known} spec cases), "
                  f"{len(differences)} unexplained diffs, {killed}/{len(MUTANTS)} mutants killed", flush=True)
            for index, lane, case, result in differences[:10]:
                print(f"  case {index} ({lane}) {case['input'][:200]} expected {case['expected'][:200]} got {result[:200]}")
            failed |= bool(differences) or killed != len(MUTANTS)
            if args.bench and not differences:
                bench(exe, backend, cases, args.bench, env)
        return int(failed)


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (OSError, RuntimeError, subprocess.TimeoutExpired) as error:
        raise SystemExit(str(error))
