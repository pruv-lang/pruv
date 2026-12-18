#!/usr/bin/env python3
"""LMAP-SH 차등 검사, 변이 검사 및 성능 스모크."""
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
COMMIT = "ba0065e5"
BACKENDS = ("rust", "llvm")
CELLS = {
    "host_key_command": 300,
    "login_command": 300,
    "web_url": 300,
    "ssh_page_url": 300,
    "service_of": 20_000,
    "helper_of": 20_000,
    "terminal_openable": 20_000,
}
MUTANTS = (
    ("service_github", 'if string_eq(text, "github") { return Service::Github; }',
     'if string_eq(text, "github") { return Service::Other; }'),
    ("helper_none", 'if string_eq(text, "none") { return Helper::Nothing; }',
     'if string_eq(text, "none") { return Helper::Other; }'),
    ("accept_empty", 'if len(text) == 0 || (user && len(text) > 64)',
     'if user && len(text) > 64'),
    ("user_length", 'if len(text) == 0 || (user && len(text) > 64)',
     'if len(text) == 0 || (user && len(text) >= 64)'),
    ("login_prefix", 's = string_push_str(move s, "gh auth login --hostname ");',
     's = string_push_str(move s, "gh auth login --hostnamE ");'),
    ("azure_host", 'let azure: bool = string_eq(host, "ssh.dev.azure.com");',
     'let azure: bool = string_eq(host, "dev.azure.com");'),
    ("github_enterprise", 'Service::GithubEnterprise => "/settings/keys",',
     'Service::GithubEnterprise => "/-/user_settings/ssh_keys",'),
    ("gitlab_path", 'Service::Gitlab => "/-/user_settings/ssh_keys",',
     'Service::Gitlab => "/settings/keys",'),
    ("fingerprint_gitlab", 'Service::Gitlab => "https://docs.gitlab.com/user/gitlab_com/",',
     'Service::Gitlab => "https://docs.gitlab.com/",'),
    ("hostkey_gate", 'if check != CheckResult::HostKey || !text_ok(host, false)',
     'if !text_ok(host, false)'),
    ("port_low", 'if p >= 1 && p <= 65535', 'if p >= 0 && p <= 65535'),
    ("port_high", 'if p >= 1 && p <= 65535', 'if p >= 1 && p < 65535'),
    ("default_user", 'append_host_key(host, "git", port)', 'append_host_key(host, "ssh", port)'),
    ("participant", 'if f.participant { return false; }', 'if false { return false; }'),
    ("new_pane", 'if f.showing_new && !f.has_terminal { return true; }',
     'if f.showing_new && f.has_terminal { return true; }'),
    ("pane_limit", 'return f.has_tree && !f.narrow && f.pane_count < f.max_leaves;',
     'return f.has_tree && !f.narrow && f.pane_count <= f.max_leaves;'),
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
    if (HERE / "_lair").is_dir():
        return HERE / "_lair"
    repo = Path(os.environ.get("LAIR_REPO", Path.home() / "Projects/lair"))
    copy = scratch / "lair"
    for path in json.loads(PIN.read_text(encoding="utf-8")):
        target = copy / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(run(["git", "-C", repo, "show", f"{COMMIT}:{path}"]).stdout, encoding="utf-8")
    return copy


def build(lane, out, scratch, *, root=HERE / "root.pruv"):
    out.mkdir()
    binding = out / "solution.rs"
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    cfg = ["--cfg", "hand_lane"] if lane == "hand" else []
    link = []
    if lane != "hand":
        compiler = os.environ.get("PRUVC_RS", REPO / "pruvc-rs/target/release/pruvc")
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
                                           REPO / "pruvc/runtime.c")
    main = out / "main.rs"
    harness = (HERE / "harness.rs").read_text(encoding="utf-8")
    main.write_text(harness.replace("@HAND@", str(HERE / "hand/gitsethost.rs"))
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
            print(f"{cell:18} {lane:5} {elapsed:10.3f} ns/call {rss:8.1f} KiB "
                  f"time {elapsed / hand_time:.3f}x RSS {rss / hand_rss:.3f}x", flush=True)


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
