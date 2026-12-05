#!/usr/bin/env python3
"""Check download-row decisions against Node, or run a local smoke measurement."""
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
PIN = "8bd72631"
SOURCES = (
    "src/desktop/browser/downloads.ts",
    "src/renderer/browser-library.ts",
    "src/shared/preview-tab.ts",
)
MUTANTS = {
    "forget_receiving": ("if action == 3 && web == 1 { return field(receive, 64); }",
                         "if action == 3 && web == 1 { return 0; }"),
    "allow_live_remove": ("if entry_live == 1 { return 2; }",
                          "if entry_live == 1 { return 0; }"),
    "lose_received_on_failure": ("if event == 0 || item >= previous { return item; }",
                                 "if event == 0 || item < previous { return item; }"),
    "reverse_start_time_ties": ("return started[a] <= started[b];",
                                "return started[a] < started[b];"),
    "round_decimal_mb_early": ("} else if bytes < 10 * MB {",
                               "} else if bytes < 9 * MB {"),
}


def tool(name):
    return shutil.which(name) or Path.home() / ".cargo" / "bin" / name


def run(command, env, payload=None, check=True):
    result = subprocess.run(
        [str(arg) for arg in command], cwd=HERE, env=env, input=payload,
        capture_output=True, text=True, timeout=900,
    )
    if check and result.returncode:
        raise RuntimeError(f"{command[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def pin_sources(work, env):
    copy = work / "lair"
    lair = env.get("LAIR_REPO", Path.home() / "Projects" / "lair")
    for source in SOURCES:
        path = copy / source
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(run(["git", "-C", lair, "show", f"{PIN}:{source}"], env).stdout,
                        encoding="utf-8")
    return copy


def build(compiler, backend, source, out, env):
    out.mkdir()
    hand = HERE / "hand/dlrows.rs"
    binding = out / "solution.rs"
    link = []
    if backend == "hand":
        binding = hand
    else:
        root = out / "root.pruv"
        root.write_text(source, encoding="utf-8")
        manifest = out / "pruv.json"
        shutil.copyfile(HERE / "pruv.json", manifest)
        llvm = backend == "llvm"
        artifact = out / "solution.ll" if llvm else binding
        cmd = [
            compiler, root, "--manifest", manifest, "--backend", backend,
            "--proof-cache", out.parent / "proof", "--module-cache", out.parent / "modules",
            "--emit", "ll" if llvm else "rs", "-o", artifact,
        ]
        if llvm:
            cmd += ["--rust-bindings", binding]
        result = run(cmd, env, check=False)
        if result.returncode:
            return None, result.stdout + result.stderr
        if llvm:
            clang = env.get("CLANG") or tool("clang")
            generated = out / "generated.o"
            runtime = out.parent / "runtime.o"
            run([clang, "-O2", "-Wno-override-module", "-c", artifact, "-o", generated], env)
            if not runtime.exists():
                run([clang, "-O2", "-std=c11", "-DPRUV_RUST_ALLOCATOR", "-c",
                     REPO / "pruvc/runtime.c", "-o", runtime], env)
            link = ["-C", f"link-arg={generated}", "-C", f"link-arg={runtime}"]
    main = out / "main.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                    .replace("@HAND@", str(hand)).replace("@SOL@", str(binding)),
                    encoding="utf-8")
    executable = out / "runner"
    cfg = ["--cfg", "llvm_backend"] if backend == "llvm" else []
    run([tool("rustc"), "--edition=2021", "-O", main, "-o", executable, *cfg, *link], env)
    return executable, ""


def compare(executable, cases, env, *, hand_only=False):
    command = [executable, "hand", 0] if hand_only else [executable]
    payload = "".join(case["input"] + "\n" for case in cases)
    result = run(command, env, payload, check=False)
    lines = result.stdout.splitlines()
    if result.returncode:
        next_case = cases[len(lines)]["input"][:180] if len(lines) < len(cases) else "end of input"
        raise RuntimeError(f"runner exited {result.returncode} after {len(lines)} cases "
                           f"near {next_case!r}\n{result.stderr}")
    if len(lines) != len(cases):
        raise RuntimeError(f"expected {len(cases)} lines, received {len(lines)}")
    differences = []
    for case, line in zip(cases, lines):
        expected = case["spec"] if case["kd"] else case["expected"]
        tokens = [str(int(token)) if isinstance(token, bool) else str(token)
                  for token in expected]
        lanes = ("hand",) if hand_only else ("hand", "pruv")
        results = line.split("|")
        if len(results) != len(lanes):
            raise RuntimeError(f"invalid runner output: {line!r}")
        for lane, value in zip(lanes, results):
            if value.split() != tokens:
                differences.append((lane, case["input"][:180], tokens[:20], value[:180]))
    return differences


def proof_rejection(error):
    for line in error.splitlines():
        try:
            diagnostic = json.loads(line)
        except json.JSONDecodeError:
            continue
        if isinstance(diagnostic, dict) and diagnostic.get("stage") == "verify":
            return True
    return False


def smoke_inputs(cases):
    cells = (
        ("enforce_limits", "L", 300, lambda fields: fields[4] == "2100"),
        ("row_buttons", "M", 20_000, lambda fields: fields[1] == "3"),
        ("bytes_text", "M", 20_000, lambda fields: fields[1] == "10433332"),
        ("read_entry", "M", 20_000, lambda fields: fields[7] == "1" and
         0 < len(fields[8]) < 256 and fields[8] != "-"),
    )
    for op, size, repetitions, pick in cells:
        for case in cases:
            if case["op"] == op and not case["kd"] and pick(case["input"].split()):
                yield op, size, repetitions, case["input"]
                break
        else:
            raise RuntimeError(f"judge did not include the {op} {size} smoke input")


def smoke(executable, backend, cases, env):
    for op, size, repetitions, payload in smoke_inputs(cases):
        samples = {"hand": [], "pruv": []}
        for round_index in range(4):
            lanes = ("hand", "pruv") if round_index % 2 == 0 else ("pruv", "hand")
            for lane in lanes:
                result = run([executable, lane, repetitions], env, payload + "\n")
                samples[lane].append(float(result.stderr))
        hand = statistics.median(samples["hand"])
        pruv = statistics.median(samples["pruv"])
        print(f"rs/{backend} {op} {size} [smoke only, owed to REMEAS-n]: hand {hand:.1f} ns, "
              f"Pruv {pruv:.1f} ns, ratio {pruv / hand:.3f}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("cases", "mutants", "perf"), default="cases")
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=100)
    parser.add_argument("--backend", choices=("rust", "llvm", "hand"))
    args = parser.parse_args()
    if args.random < 0:
        parser.error("--random must be nonnegative")
    if args.backend == "hand" and args.only != "cases":
        parser.error("--backend hand is for case checks")
    with tempfile.TemporaryDirectory(prefix=".dlrows-", dir=HERE) as temporary:
        work = Path(temporary)
        env = dict(os.environ, TMPDIR=str(work), TMP=str(work), TEMP=str(work))
        copy = args.lair_copy.resolve() if args.lair_copy else pin_sources(work, env)
        cases = json.loads(run(["node", HERE / "judge.mjs", copy, args.seed, args.random],
                               env).stdout)
        compiler = env.get("PRUVC_RS")
        if not compiler and args.backend != "hand":
            target = work / "target"
            run([tool("cargo"), "build", "--release", "--offline", "--manifest-path",
                 REPO / "pruvc-rs/Cargo.toml", "--target-dir", target, "--bin", "pruvc"], env)
            compiler = target / "release/pruvc"
        source = (HERE / "root.pruv").read_text(encoding="utf-8") if args.backend != "hand" else ""
        failed = False
        for backend in (args.backend,) if args.backend else ("rust", "llvm"):
            executable, error = build(compiler, backend, source, work / backend, env)
            if error:
                print(f"rs/{backend} build failed\n{error}", flush=True)
                failed = True
                continue
            if args.only == "perf":
                smoke(executable, backend, cases, env)
                continue
            differences = compare(executable, cases, env, hand_only=backend == "hand")
            kd = Counter(case["kd"] for case in cases if case["kd"])
            label = "hand" if backend == "hand" else f"rs/{backend}"
            print(f"{label}: {len(cases)} cases, {len(differences)} unexplained differences, "
                  f"KD {dict(kd)}", flush=True)
            for diff in differences[:10]:
                print(diff, flush=True)
            failed |= bool(differences)
            if args.only != "mutants" or differences:
                continue
            killed = 0
            for name, (old, new) in MUTANTS.items():
                if source.count(old) != 1:
                    raise RuntimeError(f"nonunique mutation site: {name}")
                mutant, error = build(compiler, backend, source.replace(old, new),
                                      work / f"{backend}-{name}", env)
                if error and not proof_rejection(error):
                    raise RuntimeError(error)
                changed = mutant and any(diff[0] == "pruv"
                                         for diff in compare(mutant, cases, env))
                killed += bool(error or changed)
                print(f"{label} {name}: "
                      f"{'proof' if error else 'oracle' if changed else 'survived'}", flush=True)
            print(f"{label}: {killed}/{len(MUTANTS)} mutants killed", flush=True)
            failed |= killed != len(MUTANTS)
        return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
