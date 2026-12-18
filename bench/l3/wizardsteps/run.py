#!/usr/bin/env python3
"""LMAP-SP differential cases, mutants and performance smoke."""
import argparse
from collections import Counter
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
LAIR_COMMIT = "6e0d8b40"
BACKENDS = ("rust", "llvm")
CELLS = {"wizard_link": 1000, "steps_of": 3000, "blocked_networks": 100_000, "auto_pair_needed": 15_000}
LLVM_OFF_GATE = {"wizard_link", "steps_of"}

MUTANTS = (
    ("pair_state", "f.state != PairState::On || f.blocked", "f.state == PairState::On || f.blocked"),
    ("pair_blocked", " || f.blocked || f.control_locked || usable", " || f.control_locked || usable"),
    ("pair_lock", " || f.control_locked || usable < 1", " || usable < 1"),
    ("pair_count", "usable < 1 { return false; }", "usable < 0 { return false; }"),
    ("pair_live", "return !f.pairing || f.ended;", "return !f.pairing;"),
    ("ssh_on", "return s.state == SshState::On ||", "return s.state == SshState::Off ||"),
    ("ssh_listen", "s.state == SshState::Unknown && s.listening", "s.state == SshState::Unknown && !s.listening"),
    ("ssh_firewall", "return s.firewall != Some(Firewall::Blocked);", "return s.firewall != Some(Firewall::Unknown);"),
    ("ssh_ready", "return ssh_on(status) && ssh_firewall_passed(status);", "return ssh_on(status);"),
    ("net_private", 'if string_eq(profile, "private")', 'if string_eq(profile, "Private")'),
    ("net_domain", 'if string_eq(profile, "domain")', 'if string_eq(profile, "public")'),
    ("net_default", "move rows, NetRow { kind: NetKind::Public }", "move rows, NetRow { kind: NetKind::Domain }"),
    ("saved_via", "return enabled && via == Path::Ssh;", "return enabled && via == Path::Cloudflare;"),
    ("ready_ended", "return pairing && !ended;", "return pairing;"),
    ("tailscale_ready", "return TsReason::NotOpened;", "return TsReason::Error;"),
    ("tailscale_default", "_ => { return TsReason::Error; }", "_ => { return TsReason::Missing; }"),
    ("hex_lower", "return Some(Hex { value: b - 97 + 10 });", "return Some(Hex { value: b - 97 });"),
    ("hex_plus", "if encoding == Encoding::Form && byte == 43", "if encoding != Encoding::Raw && byte == 43"),
    ("utf8_surrogate", "(b == 237 && c > 159)", "(b == 237 && c > 191)"),
    ("utf8_ceiling", "(b == 244 && c > 143)", "(b == 244 && c > 159)"),
    ("utf8_overlong", "(b == 224 && c < 160)", "(b == 224 && c < 144)"),
    ("utf8_replacement", "return Some(Scalar { value: 65533, end: end });", "return Some(Scalar { value: 65532, end: end });"),
    ("query_delimiter", "text[i] != byte", "text[i] == byte"),
    ("query_raw_key", "return hi - lo >= 2 && text[lo] == 117", "return hi - lo >= 2 && text[lo] == 85"),
    ("ssh_key_s", 'string_eq(key, "s") || ', ""),
    ("ssh_key_k", 'string_eq(key, "k") || ', ""),
    ("ssh_key_sp", 'string_eq(key, "sp") || ', ""),
    ("ssh_key_tp", ' || string_eq(key, "tp")', ""),
    ("rewrite_route", "if route == Path::Ssh || at == len(link)", "if route == Path::Ssh || route == Path::Cloudflare || at == len(link)"),
    ("rewrite_lead", "decoded_equals(link, lo + 2, hi, Encoding::Strict, known)", "decoded_equals(link, lo + 2, hi, Encoding::Form, known)"),
    ("rewrite_duplicate", "!repeats_lead(link, lo, hi, lead)", "true"),
    ("rewrite_order", "keep = same == (bucket == Bucket::SameRoute);", "keep = same == (bucket == Bucket::OtherRoute);"),
    ("rewrite_separator", "if separate { builder", "if !separate { builder"),
    ("usable_query", "link[lo] == 63 { lo = lo + 1; }", "link[lo] == 38 { lo = lo + 1; }"),
    ("usable_key", 'eq, Encoding::Form, "u")', 'eq, Encoding::Raw, "u")'),
    ("usable_value", "value, hi, Encoding::Form, address", "value, hi, Encoding::Strict, address"),
    ("step_done", "if row.done { return StepState::Done; }", "if row.done { return StepState::Todo; }"),
    ("step_running", "now = running;", "now = !running;"),
    ("step_blocked", "if blocked == Some(row.id) { return StepState::Blocked; }",
     "if blocked != Some(row.id) { return StepState::Blocked; }"),
    ("step_current", "if !row.done {\n          current", "if row.done {\n          current"),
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
    repo = os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair"))
    copy = scratch / "lair"
    for file in json.loads(PIN.read_text(encoding="utf-8")):
        result = run(["git", "-C", repo, "show", f"{LAIR_COMMIT}:{file}"], check=False)
        if result.returncode:
            raise RuntimeError(f"{file}: git show failed. Use --lair-copy DIR.\n{result.stderr}")
        target = copy / file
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
        compiler = os.environ.get("PRUVC_RS") or next(
            (p for p in (HERE / ".scratch/target/release/pruvc", REPO / "pruvc-rs/target/release/pruvc") if p.is_file()),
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
    main.write_text(harness.replace("@HAND@", str(HERE / "hand/wizardsteps.rs"))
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
        raise RuntimeError(f"Output lines: {len(lines)}, expected {len(cases)}")
    return [(number, case["op"], case["expected"], actual, case["input"])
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
            code = diagnostic.get("code")
            if code not in ("verify_unknown", "verify_resource_limit", "verify_timeout"):
                return code
    return None


def mutants(cases, scratch):
    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    killed = 0
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise RuntimeError(f"{name}: mutation must target one occurrence")
        folder = scratch / name
        folder.mkdir()
        root = folder / "root.pruv"
        root.write_text(source.replace(old, new), encoding="utf-8")
        shutil.copyfile(HERE / "pruv.json", folder / "pruv.json")
        exe, error = build("rust", folder / "rust", scratch, root=root)
        if exe is None:
            code = verification_failure(error)
            if not code:
                print(f"{name}: build failed (not counted)\n{error}", flush=True)
                continue
            print(f"{name}: verifier {code}", flush=True)
            killed += 1
        else:
            diffs = compare(exe, cases)
            print(f"{name}: {len(diffs)} case differences" if diffs else f"{name}: SURVIVED", flush=True)
            killed += bool(diffs)
    print(f"Mutants: {killed}/{len(MUTANTS)} killed")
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
        raise RuntimeError("RSS is missing\n" + result.stderr)
    return float(result.stdout), int(rss.group(1))


def perf(exes, cases, rounds):
    print("| Cell | Lane | ns/call | Max RSS (KiB) | Time ratio | RSS ratio | Gate |", flush=True)
    print("|---|---|---:|---:|---:|---:|---|", flush=True)
    for cell, iterations in CELLS.items():
        data = packets(case for case in cases if case["op"] == cell and case["perf"])
        samples = {lane: [] for lane in exes}
        for turn in range(rounds):
            lanes = exes if turn % 2 == 0 else reversed(exes)
            for lane in lanes:
                samples[lane].append(measure(exes[lane], iterations, data))
        stats = {lane: (statistics.median(t for t, _ in values), statistics.median(r for _, r in values))
                 for lane, values in samples.items()}
        hand_time, hand_rss = stats["hand"]
        for lane, (elapsed, rss) in stats.items():
            gate = ("off-gate (GAPFIX-5c, GAPFIX-3C, LMAPRV-P1, GAPFIX3C-N1)"
                    if lane == "rs/llvm" and cell in LLVM_OFF_GATE else "")
            print(f"| {cell} | {lane} | {elapsed:.3f} | {rss:.1f} | "
                  f"{elapsed / hand_time:.3f}x | {rss / hand_rss:.3f}x | {gate} |", flush=True)


def report(error):
    print(error, file=sys.stderr)
    if isinstance(error, subprocess.CalledProcessError):
        print(error.stderr, file=sys.stderr)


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
        tempfile.tempdir = temp
        copy = pinned_copy(args.lair_copy, scratch)
        cases = json.loads(run(["node", HERE / "judge.mjs", PIN, copy, args.seed,
                                args.random if args.mode != "perf" else 0]).stdout)
        known = Counter(case["kd"] for case in cases if "kd" in case)
        print(f"Known differences judged by spec: {sum(known.values())} {dict(known)}", flush=True)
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
