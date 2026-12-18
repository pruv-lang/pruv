#!/usr/bin/env python3
"""LMAP-SQ cases, mutants and performance smoke."""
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

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto

COMMIT = "6e0d8b40"
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
SOURCES = tuple(Path("src/renderer") / f"remote-{stem}.ts"
                for stem in ("tailscale-steps", "ssh-connect"))
BACKENDS = ("rust", "llvm")
CELLS = {"ssh_err": 100_000, "ssh_link_ok": 12_000, "wait_key": 18_000, "settled_by": 50_000}
MUTANTS = (
    ("human_missing", "return phase == Some(TsPhase::Missing) || phase == Some", "return phase == Some(TsPhase::Ready) || phase == Some"),
    ("net_suffix", "n - 7, \".ts.net\"", "n - 7, \".ts.neT\""),
    ("net_min", "return n >= 7 &&", "return n > 7 &&"),
    ("ascii_case", "return byte + 32;", "return byte + 31;"),
    ("owner_connect", "return \":connect:\";", "return \":wizard:\";"),
    ("kind_machine", "return \"machine-auth:\";", "return \"machine-Auth:\";"),
    ("phase_login", "return Some(Kind::Login);", "return Some(Kind::App);"),
    ("phase_default", "_ => { return None; }", "_ => { return Some(Kind::App); }"),
    ("approval_flag", "state.https_allowed == Some(true) || state.phase == TsPhase::On;", "state.https_allowed == Some(false) || state.phase == TsPhase::On;"),
    ("running_denied", "state.phase == TsPhase::Denied;", "state.phase == TsPhase::Error;"),
    ("reopen_login", "if opened { return Reopen::LoginReopen; }", "if !opened { return Reopen::LoginReopen; }"),
    ("reopen_machine", "return Reopen::OpenAdmin;", "return Reopen::Download;"),
    ("register_prefix", "eq_range(value, 0, \"register:\", 0, 9) { return", "eq_range(value, 0, \"REGISTER:\", 0, 9) { return"),
    ("error_auth", "if string_eq(value, \"auth\") { return SshErr::Auth; }", "if string_eq(value, \"auth\") { return SshErr::Other; }"),
    ("error_hostkey", "if string_eq(value, \"hostkey\") { return SshErr::Hostkey; }", "if string_eq(value, \"hostkey\") { return SshErr::Other; }"),
    ("error_refused", "if string_eq(value, \"refused\") { return SshErr::Refused; }", "if string_eq(value, \"refused\") { return SshErr::Other; }"),
    ("error_timeout", "if string_eq(value, \"timeout\") { return SshErr::Timeout; }", "if string_eq(value, \"timeout\") { return SshErr::Other; }"),
    ("error_forward", "if string_eq(value, \"forward\") { return SshErr::Forward; }", "if string_eq(value, \"forward\") { return SshErr::Other; }"),
    ("error_negotiate", "if string_eq(value, \"negotiate\") { return SshErr::Negotiate; }", "if string_eq(value, \"negotiate\") { return SshErr::Other; }"),
    ("error_noport", "if string_eq(value, \"no-port\") { return SshErr::NoPort; }", "if string_eq(value, \"no-port\") { return SshErr::Other; }"),
    ("error_forbiddenport", "if string_eq(value, \"forbidden-remote-port\") { return SshErr::ForbiddenPort; }", "if string_eq(value, \"forbidden-remote-port\") { return SshErr::Other; }"),
    ("error_invalid", "if string_eq(value, \"invalid\") { return SshErr::Invalid; }", "if string_eq(value, \"invalid\") { return SshErr::Other; }"),
    ("error_unavailable", "if string_eq(value, \"unavailable\") { return SshErr::Unavailable; }", "if string_eq(value, \"unavailable\") { return SshErr::Other; }"),
    ("error_cancelled", "if string_eq(value, \"cancelled\") { return SshErr::Cancelled; }", "if string_eq(value, \"cancelled\") { return SshErr::Other; }"),
    ("error_keyinstall", "if string_eq(value, \"key-install-failed\") { return SshErr::KeyInstall; }", "if string_eq(value, \"key-install-failed\") { return SshErr::Other; }"),
    ("error_missingssh", "if string_eq(value, \"missing-ssh\") { return SshErr::MissingSsh; }", "if string_eq(value, \"missing-ssh\") { return SshErr::Other; }"),
    ("error_busy", "if string_eq(value, \"busy\") { return SshErr::Busy; }", "if string_eq(value, \"busy\") { return SshErr::Other; }"),
    ("unreachable_scan", "string_eq(value, \"hostkey-scan\");", "string_eq(value, \"hostkey\");"),
    ("trim_bom", "a == 239 && b == 187 && c == 191", "a == 239 && b == 187 && c == 190"),
    ("trim_end", "let hi: usize = trim_end(value, lo);", "let hi: usize = len(value);"),
    ("link_prefix", "ascii_at(value, lo, \"lair://pair?\")", "ascii_at(value, lo, \"lair://PAIR?\")"),
    ("link_plain", "i - start == 1 && text[start] == 115", "i - start == 1 && text[start] == 83"),
    ("link_percent", "text[start + 2] == 51", "text[start + 2] == 54"),
    ("link_query_marker", "value[query] == 63", "value[query] == 38"),
    ("wanted_capability", "(manual_open && supported &&\n        (skip_spaces", "(manual_open &&\n        (skip_spaces"),
    ("dirty_raw", "len(user) > 0 || len(code) > 0 || phase != Phase::Idle;", "len(user) > 0 || phase != Phase::Idle;"),
    ("line_failed", "return Some(SshLine::Failed(ssh_err(code)));", "return Some(SshLine::Failed(SshErr::Other));"),
    ("line_other", "LinkState::Other => { return None; }", "LinkState::Other => { return Some(SshLine::Closed); }"),
    ("wait_expired", "if w.expired { out = string_push_str(move out, \"x:\"); }", "if !w.expired { out = string_push_str(move out, \"x:\"); }"),
    ("wait_opened", "if w.opened { out = string_push_str(move out, \"o\"); }", "if !w.opened { out = string_push_str(move out, \"o\"); }"),
    ("wait_job", "out = string_push_int(move out, w.job);", "out = string_push_int(move out, 0);"),
)


def run(args, *, data=None, check=True):
    result = subprocess.run([str(arg) for arg in args], cwd=HERE, input=data,
                            encoding="utf-8", capture_output=True, timeout=300)
    if check and result.returncode:
        raise RuntimeError(f"{args[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def pinned_copy(requested, scratch):
    if requested is not None:
        return requested
    source = Path(os.environ.get("LAIR_REPO", LAIR))
    copy = scratch / "lair"
    for path in SOURCES:
        result = run(["git", "-C", source, "show", f"{COMMIT}:{path}"], check=False)
        if result.returncode:
            raise RuntimeError(result.stderr + "\nPass --lair-copy DIR with the pinned sources.")
        target = copy / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(result.stdout, encoding="utf-8")
    return copy


def build(lane, out, scratch, *, root=HERE / "root.pruv"):
    out.mkdir()
    binding = out / "solution.rs"
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    cfg = ["--cfg", "hand_lane"] if lane == "hand" else []
    link = []
    if lane != "hand":
        candidates = (HERE / ".scratch/target/release/pruvc", REPO / "pruvc-rs/target/release/pruvc")
        compiler = os.environ.get("PRUVC_RS") or next((p for p in candidates if p.is_file()), candidates[-1])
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
    main.write_text(harness.replace("@HAND@", str(HERE / "hand/tsssh.rs"))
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
        raise RuntimeError(f"Expected {len(cases)} output lines, got {len(lines)}")
    return [(number, case["input"], case["expected"], actual)
            for number, (case, actual) in enumerate(zip(cases, lines), 1)
            if actual != case["expected"]]


def judge(lane, exe, cases):
    diffs = compare(exe, cases)
    print(f"{lane}: {len(cases)} cases, {len(diffs)} unexplained differences", flush=True)
    for diff in diffs[:12]:
        print(repr(diff)[:1400])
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
    proof = oracle = 0
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise RuntimeError(f"Stale mutant {name}: expected exactly one source match")
        folder = scratch / name
        folder.mkdir()
        root = folder / "root.pruv"
        root.write_text(source.replace(old, new), encoding="utf-8")
        shutil.copyfile(HERE / "pruv.json", folder / "pruv.json")
        exe, error = build("rust", folder / "rust", scratch, root=root)
        if exe is None:
            if not verification_failure(error):
                raise RuntimeError(f"{name}\n{error}")
            print(f"{name}: killed by proof", flush=True)
            proof += 1
        else:
            diffs = compare(exe, cases)
            msg = f"killed by {len(diffs)} cases" if diffs else "survived"
            print(f"{name}: {msg}", flush=True)
            oracle += bool(diffs)
    print(f"Mutants killed: {proof + oracle}/{len(MUTANTS)} ({proof} proof, {oracle} cases)")
    return proof + oracle != len(MUTANTS)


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
        raise RuntimeError("Maximum RSS unavailable\n" + result.stderr)
    return float(result.stdout), int(rss.group(1))


def perf(exes, cases, rounds):
    print("| Cell | Lane | ns/call | Max RSS (KiB) | Time / hand | RSS / hand |", flush=True)
    print("| --- | --- | ---: | ---: | ---: | ---: |", flush=True)
    for cell, iterations in CELLS.items():
        data = packets(case for case in cases if case["op"] == cell and case["perf"])
        if not data:
            raise RuntimeError(f"No fixtures for {cell}")
        samples = {lane: [] for lane in exes}
        for turn in range(rounds):
            lanes = exes if turn % 2 == 0 else reversed(exes)
            for lane in lanes:
                samples[lane].append(measure(exes[lane], iterations, data))
        stats = {lane: (statistics.median(t for t, _ in values), statistics.median(r for _, r in values))
                 for lane, values in samples.items()}
        hand_time, hand_rss = stats["hand"]
        for lane, (elapsed, rss) in stats.items():
            print(f"| {cell} | {lane} | {elapsed:.3f} | {rss:.1f} | "
                  f"{elapsed / hand_time:.3f}x | {rss / hand_rss:.3f}x |", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("cases", "mutants", "perf"))
    parser.add_argument("--lair-copy", type=lambda value: Path(value).resolve())
    parser.add_argument("--backend", choices=("all", "hand", *BACKENDS), default="all")
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=500)
    parser.add_argument("--rounds", type=int, default=5)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("--rounds must be positive and --random nonnegative")
    lanes = {"all": BACKENDS, "hand": (), "rust": ("rust",), "llvm": ("llvm",)}[args.backend]

    work = HERE / ".scratch"
    work.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="run-", dir=work) as temp:
        scratch = Path(temp)
        os.environ["TMPDIR"] = temp
        os.environ["LC_ALL"] = "C"
        copy = pinned_copy(args.lair_copy, scratch)
        cases = json.loads(run(["node", HERE / "judge.mjs", copy, args.seed,
                                args.random if args.mode != "perf" else 0]).stdout)
        hand = require_build("hand", scratch / "hand", scratch)
        if args.mode == "perf":
            exes = {"hand": hand}
            for lane in lanes:
                exes[f"rs/{lane}"] = require_build(lane, scratch / lane, scratch)
            perf(exes, cases, args.rounds)
            return 0
        failed = judge("hand", hand, cases)
        if args.mode == "mutants":
            baseline = require_build("rust", scratch / "rust", scratch)
            bad_baseline = judge("rs/rust", baseline, cases)
            return failed or bad_baseline or mutants(cases, scratch)
        for lane in lanes:
            try:
                failed |= judge(f"rs/{lane}", require_build(lane, scratch / lane, scratch), cases)
            except (OSError, RuntimeError, subprocess.SubprocessError) as error:
                print(f"rs/{lane}: {error}", file=sys.stderr)
                failed = True
        return failed


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (OSError, RuntimeError, subprocess.SubprocessError) as error:
        print(error, file=sys.stderr)
        raise SystemExit(1)
