#!/usr/bin/env python3
"""LMAP-SA differential checks, mutation checks and performance smoke."""
import argparse
import json
import os
from pathlib import Path
import platform
import re
import shutil
import statistics
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
COMMIT = "13c1c163"
PIN = HERE / "lair-lines.json"
BACKENDS = ("rust", "llvm")
CELLS = {
    "order_m": 60,
    "order_l": 5,
    "upsert_rows": 60,
    "signature": 50_000,
    "judge": 100_000,
    "scan_delay": 1_000_000,
    "fill_confirmed": 20_000,
}
OFF_GATE = {(cell, "llvm"): "GAPFIX-3C" for cell in CELLS if cell != "scan_delay"}

sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto  # noqa: E402

MUTANTS = (
    ("tie", "return x > y", "return x >= y"),
    ("time_direction", "return x > y", "return x < y"),
    ("missing_new", "None => { return false; }\n    Some(x)", "None => { return true; }\n    Some(x)"),
    ("present_old", "match b { None => { return true; }", "match b { None => { return false; }"),
    ("sort_move", "put_position(inout order, slot - 1, index);", "put_position(inout order, slot - 1, prev);"),
    ("other", "if !row.other && !row.broad &&", "if !row.broad &&"),
    ("broad", "if !row.other && !row.broad &&", "if !row.other &&"),
    ("unconfirmed", "&& any_confirmed(row.engines, confirmed)", ""),
    ("picked", "if string_eq(row.id, id) { keep = true; }", "keep = true;"),
    ("probed", "state.probed && state.installed", "state.installed"),
    ("installed", "state.probed && state.installed", "state.probed"),
    ("dedup", " && !contains(next, state.engine)", ""),
    ("set_members", "if !contains(old_set, vec_get::<EngineValue>(next, j).engine)", "if contains(old_set, vec_get::<EngineValue>(next, j).engine)"),
    ("keep_order", "engines: move old_set, changed: false", "engines: move next, changed: false"),
    ("upsert_stamp", "dst.stamp = row.stamp;", "dst.stamp = None;"),
    ("upsert_name", "swap(inout dst.name, inout row.name);", ""),
    ("upsert_key", "&& !string_eq(vec_get::<ScanRow>(out, i).id, row.id)", "&& string_eq(vec_get::<ScanRow>(out, i).id, row.id)"),
    ("delay_page", "if more { return Delay::FullPage; }", "if !more { return Delay::FullPage; }"),
    ("delay_paused", "return Delay::Paused;", "return Delay::Idle;"),
    ("signature_limit", "&& i < i64(shown)", "&& i <= i64(shown)"),
    ("signature_approx", "move out, \"~\"", "move out, \"!\""),
    ("signature_engine", "return \"qwen\";", "return \"grok\";"),
    ("signature_branch", "append_text(move out, row.branch)", "append_text(move out, row.name)"),
    ("success_session", "item.kind == ItemKind::Thread && item.has_session &&", "item.kind == ItemKind::Thread &&"),
    ("success_already", " || item.outcome == Outcome::Already", ""),
    ("reason_empty", "if item.has_reason {", "if true {"),
    ("reason_priority", "if !no_reason(thread) { return thread; }", "if no_reason(project) { return thread; }"),
    ("reason_first", " && no_reason(thread) { thread = reason; }", " { thread = reason; }"),
)


def run(cmd, *, payload=None, check=True):
    return subprocess.run(list(map(str, cmd)), cwd=HERE, input=payload, text=True,
                          encoding="utf-8", capture_output=True, check=check, timeout=300)


def pinned_source(copy, scratch):
    if copy is not None:
        return copy
    if (HERE / "_lair").is_dir():
        return HERE / "_lair"
    copy = scratch / "lair"
    for path in json.loads(PIN.read_text(encoding="utf-8")):
        target = copy / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(run(["git", "-C", LAIR, "show", f"{COMMIT}:{path}"]).stdout, encoding="utf-8")
    return copy


def rustc_path():
    return os.environ.get("RUSTC") or shutil.which("rustc") or str(Path.home() / ".cargo/bin/rustc")


def build(lane, out, scratch, root=HERE / "root.pruv"):
    out.mkdir()
    binding = out / "solution.rs"
    link = []
    cfg = []
    rustc = rustc_path()
    if lane == "hand":
        cfg = ["--cfg", "hand_lane"]
    else:
        llvm = lane == "llvm"
        compiler = os.environ.get("PRUVC_RS", REPO / "pruvc-rs/target/release/pruvc")
        output = out / "solution.ll" if llvm else binding
        cmd = [compiler, root, "--manifest", root.with_name("pruv.json"), "--backend", lane,
               "--proof-cache", scratch / "proof", "--module-cache", scratch / "modules",
               "--emit", "ll" if llvm else "rs", "-o", output]
        if llvm:
            cmd += ["--rust-bindings", binding]
        result = run(cmd, check=False)
        if result.returncode:
            return None, result.stdout + result.stderr
        if llvm:
            cfg = ["--cfg", "pruv_llvm"]
            link = llvm_lto.bench_link_args(os.environ.get("CLANG", "clang"), output,
                                           REPO / "pruvc/runtime.c", rustc=rustc)
    main = out / "main.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                    .replace("@HAND@", str(HERE / "hand/startwork.rs"))
                    .replace("@SOL@", str(binding)), encoding="utf-8")
    exe = out / "runner"
    run([rustc, "--edition=2021", "-O", *cfg, main, "-o", exe, *link])
    return exe, ""


def require_build(lane, out, scratch):
    exe, error = build(lane, out, scratch)
    if error:
        raise RuntimeError(f"rs/{lane}\n{error}")
    return exe


def payload(cases):
    return "".join(case["input"] + "\n" for case in cases)


def compare(exe, cases):
    output = run([exe, "cases"], payload=payload(cases)).stdout.splitlines()
    if len(output) != len(cases):
        raise RuntimeError(f"Expected {len(cases)} lines, got {len(output)}")
    return [(i, case["op"], case["expected"], actual)
            for i, (case, actual) in enumerate(zip(cases, output), 1)
            if actual != case["expected"]]


def judge(lane, exe, cases):
    differences = compare(exe, cases)
    known = sum(case["kd"] for case in cases)
    print(f"{lane}: {len(cases)} cases, {known} KD, {len(differences)} unexplained differences", flush=True)
    for diff in differences[:12]:
        print("DIFF", repr(diff)[:1000])
    return bool(differences)


def proof_killed(error):
    for line in error.splitlines():
        try:
            diagnostic = json.loads(line)
        except ValueError:
            continue
        if isinstance(diagnostic, dict) and diagnostic.get("stage") == "verify":
            if diagnostic.get("code") not in ("verify_unknown", "verify_resource_limit", "verify_timeout"):
                return True
    return False


def mutants(cases, scratch):
    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    killed = 0
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise RuntimeError(f"Stale mutant {name}")
        case_dir = scratch / name
        case_dir.mkdir()
        for file in ("pruv.json",):
            shutil.copyfile(HERE / file, case_dir / file)
        root = case_dir / "root.pruv"
        root.write_text(source.replace(old, new), encoding="utf-8")
        exe, error = build("rust", case_dir / "rust", scratch, root)
        if error:
            if not proof_killed(error):
                raise RuntimeError(f"{name}:\n{error}")
            killed += 1
            print(f"{name}: killed by proof", flush=True)
        else:
            differences = compare(exe, cases)
            killed += bool(differences)
            print(f"{name}: {'killed by ' + str(len(differences)) + ' cases' if differences else 'survived'}",
                  flush=True)
    print(f"{killed}/{len(MUTANTS)} mutants killed")
    return killed != len(MUTANTS)


def measure(exe, iterations, inputs):
    mac = platform.system() == "Darwin"
    if mac:
        # A fresh process isolates the child's RSS; Darwin reports bytes.
        child = ("import resource, subprocess, sys\n"
                 "subprocess.run(sys.argv[1:], check=True)\n"
                 "print(resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss)\n")
        result = run([sys.executable, "-c", child, exe, "perf", iterations], payload=inputs)
        elapsed, rss_bytes = result.stdout.splitlines()
        return float(elapsed), int(rss_bytes) / 1024
    result = run(["/usr/bin/time", "-v", exe, "perf", iterations], payload=inputs)
    found = re.search(r"Maximum resident set size \(kbytes\):\s*(\d+)", result.stderr)
    if not found:
        raise RuntimeError("Missing max RSS from /usr/bin/time\n" + result.stderr)
    return float(result.stdout.strip()), int(found.group(1))


def perf(exes, cases, rounds):
    print(f"smoke, loaded ({platform.system()}, {rounds} alternating rounds)", flush=True)
    for cell, iterations in CELLS.items():
        inputs = payload([case for case in cases if case["op"] == cell and case["perf"]])
        samples = {lane: [] for lane in exes}
        for turn in range(rounds):
            lanes = list(exes) if turn % 2 == 0 else list(reversed(exes))
            for lane in lanes:
                samples[lane].append(measure(exes[lane], iterations, inputs))
        hand_t = statistics.median(t for t, _ in samples["hand"])
        hand_rss = max(rss for _, rss in samples["hand"])
        for lane, values in samples.items():
            elapsed = statistics.median(t for t, _ in values)
            rss = max(rss for _, rss in values)
            gap = OFF_GATE.get((cell, lane))
            status = f" off-gate {gap}" if gap else ""
            label = lane if lane == "hand" else f"rs/{lane}"
            print(f"{cell:18} {label:7} {elapsed:10.3f} ns/call {rss:8.1f} KiB "
                  f"time {elapsed/hand_t:.3f}x RSS {rss/hand_rss:.3f}x{status}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", nargs="?", default="cases", choices=("cases", "mutants", "perf"))
    parser.add_argument("--lair-copy", type=lambda value: Path(value).resolve())
    parser.add_argument("--backend", choices=("all", "hand", *BACKENDS), default="all")
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=500)
    parser.add_argument("--rounds", type=int, default=5)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("--rounds must be positive and --random nonnegative")
    lanes = BACKENDS if args.backend == "all" else (() if args.backend == "hand" else (args.backend,))

    work = HERE / ".scratch"
    work.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="run-", dir=work) as temp:
        scratch = Path(temp)
        os.environ["TMPDIR"] = temp
        tempfile.tempdir = temp
        copy = pinned_source(args.lair_copy, scratch)
        cases = json.loads(run(["node", HERE / "judge.mjs", PIN, copy, args.seed,
                                args.random if args.mode != "perf" else 0]).stdout)
        hand = require_build("hand", scratch / "hand", scratch)
        if args.mode == "perf":
            exes = {"hand": hand}
            for lane in lanes:
                exes[lane] = require_build(lane, scratch / lane, scratch)
            perf(exes, cases, args.rounds)
            return False
        failed = judge("hand", hand, cases)
        if args.mode == "mutants":
            baseline = require_build("rust", scratch / "rust", scratch)
            return failed or judge("rs/rust", baseline, cases) or mutants(cases, scratch)
        for lane in lanes:
            try:
                failed |= judge(f"rs/{lane}", require_build(lane, scratch / lane, scratch), cases)
            except (RuntimeError, subprocess.CalledProcessError) as error:
                report(error)
                failed = True
        return failed


def report(error):
    print(error, file=sys.stderr)
    if isinstance(error, subprocess.CalledProcessError):
        print(error.stderr, file=sys.stderr)


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (OSError, RuntimeError, subprocess.SubprocessError) as error:
        report(error)
        raise SystemExit(1)
