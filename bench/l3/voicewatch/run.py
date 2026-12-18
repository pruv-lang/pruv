#!/usr/bin/env python3
"""LMAP-SB differential checks, mutation checks and performance smoke."""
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
    "repeated_m": 4_000,
    "repeated_l": 600,
    "watch_step": 5_000,
    "auto_block": 60_000,
    "tap_step": 100_000,
    "mic_state": 100_000,
}

OFF_GATE = {
    ("watch_step", "llvm"): "GAPFIX-3C",
}

sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto  # noqa: E402

MUTANTS = (
    ("terminal_dot", "c == 46 || ", ""),
    ("terminal_question", "c == 63 || ", ""),
    ("terminal_bang", "c == 33 || ", ""),
    ("terminal_ideographic", " || c == 12290", ""),
    ("terminal_full_question", " || c == 65311", ""),
    ("terminal_full_bang", " || c == 65281", ""),
    ("space_nbsp", " || c == 160", ""),
    ("space_bom", " || c == 65279", ""),
    ("comma", "cp != 44 && !space(cp)", "!space(cp)"),
    ("threshold", "if units >= 4", "if units >= 3"),
    ("repeat_count", "if count >= 3", "if count >= 2"),
    ("astral", "if cp > 65535", "if cp > 1114111"),
    ("final_key", "units >= 4 && count_key(counts, key) >= 3", "false"),
    ("incomplete", "if !complete { return Some(Block::Incomplete); }", "if false { return Some(Block::Incomplete); }"),
    ("card_priority", "if card_waiting { return Some(Block::CardHeld); }", "if card_waiting && !attach_waiting { return Some(Block::CardHeld); }"),
    ("repeat_priority", "if repeated(text) {", "if !card_waiting && repeated(text) {"),
    ("mic_mute", "if muted { return MicState::Muted; }", "if muted && phase != Phase::Reading { return MicState::Muted; }"),
    ("tap_reading", "if phase == Phase::Reading { return TapAction::StopReading; }", "if phase == Phase::Reading && !muted { return TapAction::StopReading; }"),
    ("tap_hold", "if phase == Phase::Holding { return TapAction::HoldAndMute; }", "if false { return TapAction::HoldAndMute; }"),
    ("queued", "if f.queued { return WatchStep::Wait; }", "if false { return WatchStep::Wait; }"),
    ("deadline", "if f.elapsed_ms < 10000", "if f.elapsed_ms <= 10000"),
    ("unknown_steer", "if turn.unknown_steer { return WatchStep::Fail; }", "if false { return WatchStep::Fail; }"),
    ("reading", "if f.reading { return WatchStep::NoChange; }", "if false { return WatchStep::NoChange; }"),
    ("interrupt", " || turn.status == TurnStatus::Interrupted", ""),
    ("pending", "if approval.pending {", "if true {"),
    ("noticed", "if !was_noticed(lists.noticed, approval.id)", "if true"),
    ("index", "WatchStep::Notice(i64(i))", "WatchStep::Notice(0)"),
    ("fallback_pending", " && !pending && !turn.fallback_noticed", " && !turn.fallback_noticed"),
    ("fallback_noticed", " && !turn.fallback_noticed {", " {"),
    ("empty_id", "if len(approval.id) == 0 { return WatchStep::NoChange; }", "if false { return WatchStep::NoChange; }"),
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


def build(lane, out, scratch, root=HERE / "root.pruv", *, count_alloc=False):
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
                    .replace("@HAND@", str(HERE / "hand/voicewatch.rs"))
                    .replace("@SOL@", str(binding)), encoding="utf-8")
    exe = out / "runner"
    run([rustc, "--edition=2021", "-O", *cfg, main, "-o", exe, *link])
    if count_alloc:
        run([rustc, "--edition=2021", "-O", *cfg, "--cfg", "count_alloc", main,
             "-o", out / "alloc-runner", *link])
    return exe, ""


def require_build(lane, out, scratch, *, count_alloc=False):
    exe, error = build(lane, out, scratch, count_alloc=count_alloc)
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
        shutil.copyfile(HERE / "pruv.json", case_dir / "pruv.json")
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
        allocations = {
            lane: int(run([exe.with_name("alloc-runner"), "perf", iterations], payload=inputs).stdout)
            for lane, exe in exes.items()
        }
        hand_alloc = allocations["hand"]
        for lane, values in samples.items():
            elapsed = statistics.median(t for t, _ in values)
            rss = max(rss for _, rss in values)
            gap = OFF_GATE.get((cell, lane))
            status = f" off-gate {gap}" if gap else ""
            label = lane if lane == "hand" else f"rs/{lane}"
            alloc_ratio = f"{allocations[lane] / hand_alloc:.3f}x" if hand_alloc else "n/a"
            print(f"{cell:18} {label:7} {elapsed:10.3f} ns/call {rss:8.1f} KiB "
                  f"time {elapsed/hand_t:.3f}x RSS {rss/hand_rss:.3f}x "
                  f"Rust alloc+realloc {allocations[lane]} ({alloc_ratio}){status}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", nargs="?", default="cases", choices=("cases", "mutants", "perf"))
    parser.add_argument("--lair-copy", type=lambda value: Path(value).resolve())
    parser.add_argument("--backend", choices=("all", *BACKENDS), default="all")
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=500)
    parser.add_argument("--rounds", type=int, default=5)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("--rounds must be positive and --random nonnegative")
    lanes = BACKENDS if args.backend == "all" else (args.backend,)

    work = HERE / ".scratch"
    work.mkdir(exist_ok=True)
    tempfile.tempdir = str(work)
    with tempfile.TemporaryDirectory(prefix="run-", dir=work) as temp:
        scratch = Path(temp)
        os.environ["TMPDIR"] = temp
        copy = pinned_source(args.lair_copy, scratch)
        cases = json.loads(run(["node", HERE / "judge.mjs", PIN, copy, args.seed,
                                args.random if args.mode != "perf" else 0]).stdout)
        hand = require_build("hand", scratch / "hand", scratch, count_alloc=args.mode == "perf")
        if args.mode == "perf":
            exes = {"hand": hand}
            for lane in lanes:
                exes[lane] = require_build(lane, scratch / lane, scratch, count_alloc=True)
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
