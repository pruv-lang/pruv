#!/usr/bin/env python3
"""Verify the browser run ports against Lair dc75b4738 on both Pruv back ends."""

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
import os as _os, sys as _sys
_sys.path.insert(0, _os.path.join(_os.path.dirname(_os.path.abspath(__file__)), '..', '..', '..', 'tests'))
import llvm_lto  # noqa: E402

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
COMMIT = "dc75b4738"
SOURCES = (
    "src/backend/browser-run.ts",
    "src/backend/browser-tools.ts",
    "src/shared/engine-text-browser-results.ts",
    "src/shared/engine-text-browser.ts",
)
MUTANTS = {
    "limit_13": ("return is_array && 1 <= count && count <= 12;", "return is_array && 1 <= count && count <= 13;"),
    "omit_evaluate": ('|| string_eq(tool, "browser_evaluate") { return Some(StepError::Blocked); }',
                      "{ return Some(StepError::Blocked); }"),
    "unknown_before_blocked": (
        '    if string_eq(tool, "browser_run")',
        '    if !known_run_free { return Some(StepError::Unknown); }\n    if string_eq(tool, "browser_run")',
    ),
    "probe_first_step": ("if index > 0 { return Some", "if index >= 0 { return Some"),
    "batch_before_previous": (
        "if previous_defined { return Some(TabSource::Previous); }\n    if batch_defined { return Some(TabSource::Batch); }",
        "if batch_defined { return Some(TabSource::Batch); }\n    if previous_defined { return Some(TabSource::Previous); }",
    ),
    "continue_blocked": (
        "if o != Outcome::Done && o != Outcome::Navigated {",
        "if o != Outcome::Done && o != Outcome::Navigated && o != Outcome::Blocked {",
    ),
    "halted_before_cancelled": (
        "if cancelled { return Head::Cancelled; }\n    if halted { return Head::Stopped; }",
        "if halted { return Head::Stopped; }\n    if cancelled { return Head::Cancelled; }",
    ),
    "last_step_events": ("if i + 1 < ran {", "if i < ran {"),
    "line_max_201": ("if units > 200 && is_char_boundary", "if units > 201 && is_char_boundary"),
    "skip_first_not_run": ("i = ran;\n    while i", "i = ran + 1;\n    while i"),
    "unknown_access_stops": ("PageAccess::Unknown => { return false; }", "PageAccess::Unknown => { return true; }"),
    "login_continues": ("PageAccess::Login => { return true; }", "PageAccess::Login => { return false; }"),
    "access_stop_on_last": ("if stops(a) && !is_last {", "if stops(a) {"),
    "access_line_on_halt": (
        "if o != Outcome::Done && o != Outcome::Navigated { return StepVerdict::Halt; }",
        "if o != Outcome::Done && o != Outcome::Navigated { match access { None => { return StepVerdict::Halt; } "
        "Some(b) => { if stops(b) && !is_last { return StepVerdict::AccessStop; } return StepVerdict::Halt; } } }",
    ),
    "stopping_step_not_ran": (
        "out = first_line_into(move out, step.text);",
        "if i + 1 < ran { out = first_line_into(move out, step.text); } else { out = append(move out, not_run); }",
    ),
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
        llvm_link = llvm_lto.bench_link_args(clang, ir, REPO / "pruvc/runtime.c")
        flags = ["--cfg", "pruv_llvm", *llvm_link]
    shutil.copyfile(HERE / "harness.rs", out / "harness.rs")
    shutil.copytree(HERE / "hand", out / "hand")
    exe = out / "runner"
    rustc = env.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    run([rustc, "--edition=2021", "-O", out / "harness.rs", "-o", exe, *flags], env)
    return exe, ""


def source_copy(directory, lair_copy, env):
    """a folder holding every path in SOURCES at the pinned commit"""
    if lair_copy:
        return lair_copy.resolve()
    root = directory / "lair-copy"
    for path in SOURCES:
        target = root / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(run(["git", "-C", LAIR, "show", f"{COMMIT}:{path}"], env).stdout, encoding="utf-8")
    return root


def compare(exe, lane, payload, expected, env):
    rows = run([exe, lane], env, payload).stdout.splitlines()
    if len(rows) != len(expected):
        raise RuntimeError(f"{lane}: got {len(rows)} rows, expected {len(expected)}")
    return [(i, want, got) for i, (want, got) in enumerate(zip(expected, rows)) if want != got]


def timed_run(exe, lane, repeats, payload, env):
    """one lane in its own process: output, (ns, allocations, peak heap bytes, max RSS MiB)"""
    with tempfile.TemporaryFile("w+") as stdin, tempfile.TemporaryFile("w+") as out, tempfile.TemporaryFile("w+") as err:
        stdin.write(payload)
        stdin.seek(0)
        process = subprocess.Popen([str(exe), lane, str(repeats)], stdin=stdin, stdout=out, stderr=err, env=env)
        _, status, usage = os.wait4(process.pid, 0)
        process.returncode = status
        out.seek(0)
        err.seek(0)
        if status:
            raise RuntimeError(err.read()[-500:])
        ns, allocs, peak = map(float, err.read().split())
        rss = usage.ru_maxrss / (1 << 20 if sys.platform == "darwin" else 1 << 10)
        return out.read(), (ns, allocs, peak, rss)


def smoke(exe, backend, rounds, cells, env):
    platform = "PC Linux" if sys.platform.startswith("linux") else "Mac"
    head = subprocess.run(["git", "-C", str(REPO), "rev-parse", "--short", "HEAD"],
                          capture_output=True, text=True).stdout.strip()
    print(f"{backend} smoke ({platform}, tree {head}, load {os.getloadavg()[0]:.1f}, "
          f"median of {rounds} alternating processes; ratio = Pruv / hand)", flush=True)
    for label, payload in cells:
        samples = {"hand": [], "pruv": []}
        repeats = 1_000_000 if label.endswith("tiny") else 2000
        for i in range(rounds):
            order = ("hand", "pruv") if i % 2 == 0 else ("pruv", "hand")
            outputs = {}
            for lane in order:
                outputs[lane], sample = timed_run(exe, lane, repeats, payload + "\n", env)
                samples[lane].append(sample)
            if outputs["hand"] != outputs["pruv"]:
                raise RuntimeError(f"{backend} {label}: outputs differ")
        hand, pruv = ([statistics.median(column) for column in zip(*samples[lane])] for lane in ("hand", "pruv"))
        parts = []
        for name, h, p in zip(("ns", "allocs", "peak_heap", "maxrss_mib"), hand, pruv):
            ratio = f" = {p / h:.3f}x" if h else ""
            parts.append(f"{name} {p:.2f}/{h:.2f}{ratio}")
        print(f"  {label}: " + "; ".join(parts), flush=True)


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
        rows = run(["node", "--no-warnings", HERE / "judge.mjs", lair_source, args.seed,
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
                  f"first-surrogate {counts['first-surrogate']}, fixed {counts['fixed']}", flush=True)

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
