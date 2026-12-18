#!/usr/bin/env python3
"""LMAP-SI 차등 검사, 변이 검사 및 성능 스모크."""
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
PIN = HERE / "lair-lines.json"
LAIR_PIN = "ba0065e5"
BACKENDS = ("rust", "llvm")
CELLS = {
    "account_view": 300,
    "ordered_engines": 1000,
    "default_account_name": 100,
    "created_id": 100,
    "board_explicit": 20_000,
    "focus_state": 20_000,
}
LLVM_OFF_GATE = {"account_view", "created_id", "default_account_name"}
MUTANTS = (
    ("ready_removed", "return available && !none && !removed && !block;", "return available && !none && !block;"),
    ("explicit_step", "return (finished && !later) || step >= 2 || saved;", "return (finished && !later) || step >= 1 || saved;"),
    ("folder_restart", "return len(workspace) > 0 && trusted && !restart && !problem;", "return len(workspace) > 0 && trusted && !problem;"),
    ("draft_trust", "return len(path) > 0 && !(trusted && string_eq(path, root));", "return len(path) > 0 && !string_eq(path, root);"),
    ("folder_edit", "problem) && !edit && !path_draft", "problem) && !path_draft"),
    ("logged_busy", "return ready && available && login == LoginPhase::Nothing && !busy;", "return ready && available && login == LoginPhase::Nothing;"),
    ("candidate_install", "if !engine.present || engine.install || engine.wide", "if !engine.present || engine.wide"),
    ("candidate_removed", "if engine.available && engine.ready_state && !engine.login_removed", "if engine.available && engine.ready_state"),
    ("candidate_chosen", "len(item.id) > 0 && option_matches(engine.chosen, item.id)", "len(item.id) > 0 && option_matches(engine.chosen, \"ignored\")"),
    ("ordered_priority", "[\"claude\", \"codex\", \"grok\"];", "[\"codex\", \"claude\", \"grok\"];"),
    ("ordered_visible", "if !app_engine(id) { result =", "if app_engine(id) { result ="),
    ("default_model_saved", "if len(saved) > 0 { return own(saved); }", "if len(saved) > 0 { return own(first); }"),
    ("view_opt_link", "if !f.opt_link && has(f.link)", "if has(f.link)"),
    ("installed_checking", "!string_eq(engine.state, \"checking\") {", "!string_eq(engine.state, \"ready\") {"),
    ("focus_failed", "if login == LoginPhase::Failed { return FocusState::Failed; }", "if login == LoginPhase::Failed { return FocusState::Login; }"),
    ("connect_keep", "return ready && explicit;", "return ready || explicit;"),
    ("name_case", "if fold_ascii(u8(a[i])) != fold_ascii(u8(b[i]))", "if u8(a[i]) != u8(b[i])"),
    ("created_prefer_name", "if string_eq(item.name, name) {", "if string_eq(item.name, \"ignored\") {"),
)

sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto  # noqa: E402


def run(args, *, data=None, check=True):
    return subprocess.run([str(arg) for arg in args], cwd=HERE, input=data,
                          encoding="utf-8", capture_output=True, timeout=300, check=check)


def pinned_copy(requested, scratch):
    if requested is not None:
        return requested
    source = REPO / ".lmap-briefs/si/start-board.ts"
    copy = scratch / "lair"
    target = copy / "src/renderer/start-board.ts"
    target.parent.mkdir(parents=True)
    if source.is_file():
        shutil.copyfile(source, target)
    else:
        # No brief copy: read the pinned file from a Lair checkout (LAIR_REPO or ~/Projects/lair) with git show.
        lair = os.environ.get("LAIR_REPO") or str(Path.home() / "Projects/lair")
        shown = subprocess.run(["git", "-C", lair, "show", f"{LAIR_PIN}:src/renderer/start-board.ts"],
                               capture_output=True, check=True)
        target.write_bytes(shown.stdout)
    return copy


def build(lane, out, scratch, *, root=HERE / "root.pruv"):
    out.mkdir()
    binding = out / "solution.rs"
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    cfg = ["--cfg", "hand_lane"] if lane == "hand" else []
    link = []
    if lane != "hand":
        compiler = os.environ.get("PRUVC_RS") or next(
            (p for p in (HERE / ".scratch/target/release/pruvc",
                         REPO / "pruvc-rs/target/release/pruvc") if p.is_file()),
            REPO / "pruvc-rs/target/release/pruvc")
        llvm = lane == "llvm"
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
                                           REPO / "pruvc/runtime.c", rustc=str(rustc))
    main = out / "main.rs"
    harness = (HERE / "harness.rs").read_text(encoding="utf-8")
    main.write_text(harness.replace("@HAND@", str(HERE / "hand/startboard.rs"))
                    .replace("@SOL@", str(binding)), encoding="utf-8")
    exe = out / "runner"
    run([rustc, "--edition=2021", "-O", *cfg, main, "-o", exe, *link])
    return exe, ""


def require_build(lane, out, scratch):
    exe, error = build(lane, out, scratch)
    if exe is None:
        raise RuntimeError(error)
    return exe


def packets(cases):
    return "".join(case["input"] + "\n" for case in cases)


def compare(exe, cases):
    lines = run([exe, "cases"], data=packets(cases)).stdout.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"출력 줄 수 {len(lines)}, 기대값 {len(cases)}")
    return [(number, case["op"], case["expected"], actual)
            for number, (case, actual) in enumerate(zip(cases, lines), 1)
            if actual != case["expected"]]


def judge(lane, exe, cases):
    diffs = compare(exe, cases)
    print(f"{lane}: {len(cases)}건 중 불일치 {len(diffs)}건", flush=True)
    for diff in diffs[:12]:
        print(repr(diff)[:1000])
    return bool(diffs)


def verification_failure(error):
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
            raise RuntimeError(f"{name} 변이의 대상 구문이 하나여야 합니다")
        folder = scratch / name
        folder.mkdir()
        root = folder / "root.pruv"
        root.write_text(source.replace(old, new), encoding="utf-8")
        shutil.copyfile(HERE / "pruv.json", folder / "pruv.json")
        exe, error = build("rust", folder / "rust", scratch, root=root)
        if exe is None:
            if not verification_failure(error):
                raise RuntimeError(f"{name}\n{error}")
            print(f"{name}: 검증에서 검출", flush=True)
            killed += 1
        else:
            diffs = compare(exe, cases)
            print(f"{name}: 케이스 불일치 {len(diffs)}건", flush=True)
            killed += bool(diffs)
    print(f"변이 {killed}/{len(MUTANTS)}개 검출")
    return killed != len(MUTANTS)


def measure(exe, iterations, data):
    if platform.system() == "Darwin":
        child = ("import resource, subprocess, sys\n"
                 "subprocess.run(sys.argv[1:], check=True)\n"
                 "print(resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss)\n")
        result = run([sys.executable, "-c", child, exe, "perf", iterations], data=data)
        elapsed, rss = result.stdout.splitlines()
        return float(elapsed), int(rss) / 1024
    result = run(["/usr/bin/time", "-v", exe, "perf", iterations], data=data)
    rss = re.search(r"Maximum resident set size \(kbytes\):\s*(\d+)", result.stderr)
    if not rss:
        raise RuntimeError("최대 RSS가 측정되지 않았습니다\n" + result.stderr)
    return float(result.stdout), int(rss.group(1))


def perf(exes, cases, rounds):
    for cell, iterations in CELLS.items():
        data = packets(case for case in cases if case["op"] == cell and case["perf"])
        samples = {lane: [] for lane in exes}
        for turn in range(rounds):
            lanes = exes if turn % 2 == 0 else reversed(exes)
            for lane in lanes:
                samples[lane].append(measure(exes[lane], iterations, data))
        stats = {lane: (statistics.median(t for t, _ in values), max(r for _, r in values))
                 for lane, values in samples.items()}
        hand_time, hand_rss = stats["hand"]
        for lane, (elapsed, rss) in stats.items():
            status = (" off-gate (GAPFIX-3C, LMAPRV-P1, GAPFIX3C-N1)"
                      if lane == "rs/llvm" and cell in LLVM_OFF_GATE else "")
            print(f"{cell:18} {lane:7} {elapsed:10.3f} ns/call {rss:8.1f} KiB "
                  f"time {elapsed / hand_time:.3f}x RSS {rss / hand_rss:.3f}x{status}", flush=True)


def report(error):
    print(error, file=sys.stderr)
    if isinstance(error, subprocess.CalledProcessError):
        print(error.stderr, file=sys.stderr)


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
        parser.error("--rounds는 양수, --random은 음이 아닌 정수여야 합니다")
    lanes = {"all": BACKENDS, "hand": (), "rust": ("rust",), "llvm": ("llvm",)}[args.backend]

    work = HERE / ".scratch"
    work.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="run-", dir=work) as temp:
        scratch = Path(temp)
        os.environ["TMPDIR"] = temp
        os.environ["LC_ALL"] = "C"
        tempfile.tempdir = temp
        copy = pinned_copy(args.lair_copy, scratch)
        cases = json.loads(run(["node", HERE / "judge.mjs", PIN, copy, args.seed,
                                args.random if args.mode != "perf" else 0]).stdout)
        known = [case["knownDifference"] for case in cases if "knownDifference" in case]
        print(f"알려진 차이 {len(known)}건 ({', '.join(known)})", flush=True)
        hand = require_build("hand", scratch / "hand", scratch)
        if args.mode == "perf":
            exes = {"hand": hand}
            for lane in lanes:
                exes[f"rs/{lane}"] = require_build(lane, scratch / lane, scratch)
            perf(exes, cases, args.rounds)
            return False
        failed = judge("hand", hand, cases)
        if args.mode == "mutants":
            baseline = require_build("rust", scratch / "rust", scratch)
            return failed or judge("rs/rust", baseline, cases) or mutants(cases, scratch)
        for lane in lanes:
            try:
                failed |= judge(f"rs/{lane}", require_build(lane, scratch / lane, scratch), cases)
            except (OSError, RuntimeError, subprocess.SubprocessError) as error:
                report(error)
                failed = True
        return failed


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (OSError, RuntimeError, subprocess.SubprocessError) as error:
        report(error)
        raise SystemExit(1)
