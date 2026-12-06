#!/usr/bin/env python3
"""Verify the browser run ports against Lair 8bd72631 on both Pruv back ends."""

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
import sys

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
LAIR = Path("/Users/spica4345/Projects/lair")
SOURCE = Path("src/backend/browser-run.ts")
COMMIT = "8bd72631"
MUTANTS = {
    "limit_13": ("count > 12", "count > 13"),
    "omit_evaluate": ('|| string_eq(tool, "browser_evaluate") { return 4; }', "{ return 4; }"),
    "unknown_before_blocked": (
        '    if string_eq(tool, "browser_run")',
        '    if !known_run_free { return 5; }\n    if string_eq(tool, "browser_run")',
    ),
    "probe_first_step": ("if index > 0 { return 2; }", "if index >= 0 { return 2; }"),
    "batch_before_previous": (
        "if previous_defined { return 1; }\n    if batch_defined { return 2; }",
        "if batch_defined { return 2; }\n    if previous_defined { return 1; }",
    ),
    "continue_blocked": (
        "return has_state && (outcome == 1 || outcome == 2);",
        "return has_state && (outcome == 1 || outcome == 2 || outcome == 3);",
    ),
    "halted_before_cancelled": (
        "if cancelled { return 2; }\n    if halted { return 1; }",
        "if halted { return 1; }\n    if cancelled { return 2; }",
    ),
    "last_step_events": ("if i + 1 < ran {", "if i < ran {"),
    "line_max_201": ("if units > 200 && is_char_boundary", "if units > 201 && is_char_boundary"),
    "skip_first_not_run": ("i = ran;\n    while i", "i = ran + 1;\n    while i"),
}


def run(args, env, payload=None, check=True):
    result = subprocess.run(list(map(str, args)), cwd=HERE, env=env, input=payload,
                            encoding="utf-8", capture_output=True, timeout=180)
    if check and result.returncode:
        raise RuntimeError(f"{args[0]} exited with {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def compiler_path(env):
    if env.get("PRUVC_RS"):
        return Path(env["PRUVC_RS"]).resolve()
    relative = Path("pruvc-rs/target/release/pruvc")
    for root in (REPO, LAIR.parent / "pruv"):
        if (root / relative).is_file():
            return root / relative
    raise RuntimeError("Set PRUVC_RS to a prebuilt compiler.")


def build(compiler, backend, source, out, env):
    out.mkdir()
    root, binding, ir = (out / name for name in ("root.pruv", "solution.rs", "solution.ll"))
    root.write_text(source, encoding="utf-8")
    llvm = backend == "llvm"
    command = [compiler, root, "--backend", backend,
               "--proof-cache", out.parent / "proof", "--module-cache", out.parent / "modules",
               "--emit", "ll" if llvm else "rs", "-o", ir if llvm else binding]
    if llvm:
        command += ["--rust-bindings", binding]
    result = run(command, env, check=False)
    if result.returncode:
        return None, result.stdout + result.stderr
    flags = []
    if llvm:
        clang = env.get("CLANG") or shutil.which("clang-22") or shutil.which("clang")
        if not clang:
            raise RuntimeError("clang not found.")
        generated, runtime = out / "generated.o", out.parent / "runtime.o"
        run([clang, "-O2", "-Wno-override-module", "-c", ir, "-o", generated], env)
        if not runtime.exists():
            run([clang, "-O2", "-std=c11", "-DPRUV_RUST_ALLOCATOR", "-c",
                 REPO / "pruvc/runtime.c", "-o", runtime], env)
        flags = ["--cfg", "pruv_llvm", "-C", f"link-arg={generated}", "-C", f"link-arg={runtime}"]
    shutil.copyfile(HERE / "harness.rs", out / "harness.rs")
    shutil.copytree(HERE / "hand", out / "hand")
    exe = out / "runner"
    rustc = env.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    run([rustc, "--edition=2021", "-O", out / "harness.rs", "-o", exe, *flags], env)
    return exe, ""


def source_copy(directory, lair_copy, env):
    default = HERE / "lair-copy"
    if lair_copy or default.is_dir():
        return (lair_copy.resolve() if lair_copy else default) / SOURCE
    target = directory / "lair-copy" / SOURCE
    target.parent.mkdir(parents=True)
    target.write_text(run(["git", "-C", LAIR, "show", f"{COMMIT}:{SOURCE}"], env).stdout,
                      encoding="utf-8")
    return target


def compare(exe, lane, payload, expected, env):
    rows = run([exe, lane], env, payload).stdout.splitlines()
    if len(rows) != len(expected):
        raise RuntimeError(f"{lane}: got {len(rows)} rows, expected {len(expected)}")
    return [(i, want, got) for i, (want, got) in enumerate(zip(expected, rows)) if want != got]


def smoke(exe, backend, rounds, cells, env):
    for label, payload in cells:
        samples = {"hand": [], "pruv": []}
        for i in range(rounds):
            order = ("hand", "pruv") if i % 2 == 0 else ("pruv", "hand")
            outputs = {}
            for lane in order:
                result = run([exe, lane, 20000 if label == "step_code tiny" else 500], env, payload + "\n")
                samples[lane].append(tuple(map(float, result.stderr.split())))
                outputs[lane] = result.stdout
            if outputs["hand"] != outputs["pruv"]:
                raise RuntimeError(f"{backend} {label}: outputs differ")
        values, times = [], []
        for lane in ("hand", "pruv"):
            ns, allocs = map(statistics.median, zip(*samples[lane]))
            times.append(ns)
            values.append(f"{lane} {ns:.0f} ns, {allocs:.2f} allocations/reallocations")
        platform = "PC Linux" if sys.platform.startswith("linux") else "Mac fallback"
        print(f"{backend} {label} (smoke, {platform}) — {' / '.join(values)} / pruv/hand {times[1] / times[0]:.2f}x",
              flush=True)


def proof_rejected(error):
    try:
        diagnostics = [json.loads(line) for line in error.splitlines() if line.strip()]
    except ValueError:
        return False
    return bool(diagnostics) and all(d.get("stage") == "verify" and d.get("code") in {
        "assert", "requires", "ensures", "invariant_entry", "invariant_preserved",
        "decreases", "call_requires", "string_slice_range", "utf8_boundary",
        "arith_overflow", "index_oob", "cast_range",
    } for d in diagnostics)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=3000)
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("--rounds must be >= 1 and --random >= 0")

    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    hand = (HERE / "hand/browserrun.rs").read_text(encoding="utf-8")
    pattern = r"^(?:pub )?fn (\w+)"
    if re.findall(pattern, source, re.M) != re.findall(pattern, hand, re.M):
        raise RuntimeError("Rust and Pruv function order differs.")

    failed = False
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as tmp:
        directory = Path(tmp)
        env = dict(os.environ, TMPDIR=tmp)
        compiler = compiler_path(env)
        lair_source = source_copy(directory, args.lair_copy, env)
        rows = run(["node", HERE / "judge.mjs", lair_source, args.seed,
                    0 if args.only == "perf" else args.random], env).stdout.splitlines()
        cases, cells = [], []
        for row in rows:
            kind, value, wire = row.split("\t")
            if kind == "smoke":
                cells.append((value, wire))
            else:
                cases.append((kind, value, wire))
        payload = "".join(wire + "\n" for _, _, wire in cases)
        expected = [value for _, value, _ in cases]
        counts = Counter(kind for kind, _, _ in cases)
        if args.only != "perf":
            print(f"{len(cases)} cases: boundary {counts['boundary']}, random {counts['random']}, "
                  f"first-surrogate {counts['first-surrogate']}", flush=True)

        for backend in ("rust", "llvm"):
            label = f"rs/{backend}"
            exe, diagnostic = build(compiler, backend, source, directory / backend, env)
            if not exe:
                print(f"{label} build failed\n{diagnostic}", flush=True)
                failed = True
                continue
            if args.only == "perf":
                smoke(exe, label, args.rounds, cells, env)
                continue

            differences = {lane: compare(exe, lane, payload, expected, env) for lane in ("hand", "pruv")}
            total = sum(map(len, differences.values()))
            print(f"{label}: Rust {len(cases) - len(differences['hand'])}/{len(cases)}, "
                  f"Pruv {len(cases) - len(differences['pruv'])}/{len(cases)}, unexplained differences {total}",
                  flush=True)
            for lane, diffs in differences.items():
                for i, want, got in diffs[:5]:
                    print(f"  {lane} #{i} {cases[i][2][:100]} expected {want[:160]}, got {got[:160]}",
                          flush=True)
            failed |= total != 0
            if args.only in (None, "mutants") and total == 0:
                outcomes = Counter()
                for name, (old, new) in MUTANTS.items():
                    if source.count(old) != 1:
                        raise RuntimeError(f"mutation site must be unique: {name}")
                    mutated = source.replace(old, new, 1)
                    mutant, diagnostic = build(compiler, backend, mutated, directory / f"{backend}-{name}", env)
                    if mutant:
                        outcome = "output" if compare(mutant, "pruv", payload, expected, env) else "survived"
                    else:
                        outcome = "proof" if proof_rejected(diagnostic) else f"build failed\n{diagnostic}"
                    outcomes[outcome] += 1
                    print(f"{label} {name} — {outcome}", flush=True)
                killed = outcomes["output"] + outcomes["proof"]
                print(f"{label}: mutants killed {killed}/{len(MUTANTS)} "
                      f"(output {outcomes['output']}, proof {outcomes['proof']})", flush=True)
                failed |= killed != len(MUTANTS)
    return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
