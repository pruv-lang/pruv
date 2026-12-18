#!/usr/bin/env python3
"""Build both backends and run the pinned Lair oracle, mutations, or smoke cells."""
import argparse
import json
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto  # noqa: E402
BACKENDS = ("rust", "llvm")
MUTANTS = (
    ("not_found", "return Some(SendErr::NotFound);", "return Some(SendErr::Disconnected);"),
    ("missing_code", "return Some(SendErr::RemoteDenied);", "return None;"),
    ("receivable_current", "if !host.current {\n        out", "if host.current {\n        out"),
    ("availability", "if !host.current { return true; }", "if host.current { return true; }"),
    ("nbsp", "a == 194 && s[at + 1] == 160", "a == 194 && s[at + 1] == 161"),
    ("bom", "a == 239 && b == 187 && c == 191", "a == 239 && b == 187 && c == 190"),
    ("last_order", "if nonblank(reply) { return Some(end); }", "if nonblank(reply) { return None; }"),
    ("content_cut", "let cut: bool = len(turns) > ALL_TURNS_MAX;", "let cut: bool = len(turns) >= ALL_TURNS_MAX;"),
    ("content_status", "if turn.status == TurnStatus::Completed {\n      match turn.reply {\n        Some(reply) => {\n          let r", "if turn.status == TurnStatus::Running {\n      match turn.reply {\n        Some(reply) => {\n          let r"),
    ("separator", "\"\\n\\n---\\n\\n\"", "\"\\n\\n===\\n\\n\""),
    ("target_order", "out = string_push_str(move out, session);", "out = string_push_str(move out, host);"),
    ("pill", "if count <= 1 { return PillMode::Name; }", "if count < 1 { return PillMode::Name; }"),
    ("selection", "if string_eq(row, id) { return ListOut", "if !string_eq(row, id) { return ListOut"),
    ("lock", "{ return sending || unconfirmed; }", "{ return sending && unconfirmed; }"),
    ("new_chat", "(!picked && !new_chat) || locked", "!picked || locked"),
    ("steps", "return (1, 20, ALL_TURNS_MAX);", "return (1, 21, ALL_TURNS_MAX);"),
)


def run(cmd, env, check=True):
    return subprocess.run(list(map(str, cmd)), cwd=HERE, env=env, text=True,
                          capture_output=True, timeout=240, check=check)


def build(root, backend, out, env, *, report=True):
    out.mkdir()
    llvm = backend == "llvm"
    binding = out / "solution.rs"
    ir = out / "solution.ll"
    default = REPO / "pruvc-rs/target/release/pruvc"
    compiler = env.get("PRUVC_RS") or (default if default.is_file() else shutil.which("pruvc"))
    if not compiler:
        raise RuntimeError("Build pruvc-rs in this checkout or set PRUVC_RS.")
    cmd = [compiler, root, "--manifest", root.with_name("pruv.json"), "--backend", backend,
           "--proof-cache", out.parent / "proof", "--module-cache", out.parent / "modules",
           "--emit", "ll" if llvm else "rs", "-o", ir if llvm else binding]
    if llvm:
        cmd += ["--rust-bindings", binding]
    verified = run(cmd, env, check=False)
    output = (verified.stdout + verified.stderr).strip()
    if report:
        print(f"rs/{backend} pruvc: {output}", flush=True)
    if verified.returncode:
        return None, output
    rustc = env.get("RUSTC") or shutil.which("rustc") or str(Path.home() / ".cargo/bin/rustc")
    link = []
    if llvm:
        link = ["--cfg", "llvm", *llvm_lto.bench_link_args(
            env.get("CLANG", "clang"), ir, REPO / "pruvc/runtime.c", rustc=rustc)]
    main = out / "main.rs"
    main.write_text((HERE / "harness.rs").read_text().replace("@SOL@", str(binding))
                    .replace("@HAND@", str(HERE / "hand/sendpick.rs")))
    exe = out / "runner"
    run([rustc, "--edition=2021", "-O", main, "-o", exe, *link], env)
    return exe, None


def compare(exe, rows, packets, env):
    output = run([exe, "cases", packets], env).stdout.splitlines()
    if len(output) != len(rows):
        raise RuntimeError(f"expected {len(rows)} results, received {len(output)}")
    differences = []
    for index, (row, result) in enumerate(zip(rows, output), 1):
        hand, pruv = result.split("|")
        for lane, actual in (("hand", hand), ("pruv", pruv)):
            if actual != row["expected"]:
                differences.append((index, row["label"], lane, row["expected"][:200], actual[:200]))
    return differences


def mutants(rows, packets, scratch, env):
    initial = (HERE / "root.pruv").read_text()
    killed = 0
    for name, before, after in MUTANTS:
        if initial.count(before) != 1:
            raise ValueError(f"mutation {name} must match exactly once")
        directory = scratch / name
        directory.mkdir()
        root = directory / "root.pruv"
        root.write_text(initial.replace(before, after, 1))
        shutil.copyfile(HERE / "pruv.json", root.with_name("pruv.json"))
        exe, error = build(root, "rust", directory / "rust", env, report=False)
        if exe is None:
            codes = [entry.get("code") for line in error.splitlines() if line.startswith("{")
                     for entry in [json.loads(line)] if entry.get("stage") == "verify"]
            proof_kill = any(code and code not in ("verify_unknown", "verify_resource_limit", "verify_timeout") for code in codes)
            print(f"{name}: {'killed by proof ' + ','.join(codes) if proof_kill else error}")
            killed += proof_kill
        else:
            differences = compare(exe, rows, packets, env)
            detected = any(diff[2] == "pruv" for diff in differences)
            print(f"{name}: {'killed by cases' if detected else 'SURVIVED'}")
            killed += detected
    print(f"mutants: {killed}/{len(MUTANTS)} killed")
    return killed == len(MUTANTS)


CELLS = ("content_all-S", "content_all-M", "last_replied-S", "send_error_code-tiny", "receivable-S")


def perf(exe, backend, calls, repeat, env):
    # Each wrapper waits for one child so RSS belongs to this process and cell.
    rss_wrapper = """import resource, subprocess, sys
result = subprocess.run(sys.argv[1:])
rss = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
if sys.platform != "darwin":
    rss *= 1024
print(rss, file=sys.stderr)
sys.exit(result.returncode)
"""
    for cell in CELLS:
        samples = {"hand": [], "pruv": []}
        for i in range(repeat):
            lanes = ("hand", "pruv") if i % 2 == 0 else ("pruv", "hand")
            for lane in lanes:
                result = run([sys.executable, "-c", rss_wrapper, exe, "perf", cell, calls, lane], env)
                samples[lane].append((json.loads(result.stdout)["ns_per_call"], int(result.stderr)))
        metrics = {lane: {"ns_per_call": statistics.median(t for t, _ in rows),
                          "max_rss_bytes": max(rss for _, rss in rows)}
                   for lane, rows in samples.items()}
        print(json.dumps(dict(backend=backend, cell=cell, **metrics,
              time_ratio=metrics["pruv"]["ns_per_call"] / metrics["hand"]["ns_per_call"],
              rss_ratio=metrics["pruv"]["max_rss_bytes"] / metrics["hand"]["max_rss_bytes"])), flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("--seed", type=int, default=90)
    parser.add_argument("--random", type=int, default=3000)
    parser.add_argument("--rounds", type=int, default=4000, help="calls per smoke sample (tiny uses 1000×)")
    parser.add_argument("--repeat", type=int, default=9, help="alternating smoke pairs")
    parser.add_argument("--lair-copy", type=Path, default=None,
                        help="directory with the pinned Lair src/ files (default: git show from $LAIR_REPO)")
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1 or args.repeat < 1:
        parser.error("--random must be nonnegative and --rounds and --repeat must be positive")
    ok = True
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as tmp:
        scratch = Path(tmp)
        # llvm_lto also probes rustc in this Python process.
        tempfile.tempdir = str(scratch)
        os.environ["TMPDIR"] = str(scratch)
        env = dict(os.environ, PYTHONDONTWRITEBYTECODE="1")
        packets = scratch / "cases.txt"
        if args.only != "perf":
            judge = ["node", HERE / "judge.mjs", args.seed, args.random]
            if args.lair_copy:
                judge += ["--lair-copy", args.lair_copy.resolve()]
            oracle = run(judge, env)
            rows = [json.loads(line) for line in oracle.stdout.splitlines()]
            packets.write_text("".join(row["input"] + "\n" for row in rows))
        if args.only != "mutants":
            for backend in BACKENDS:
                try:
                    exe, error = build(HERE / "root.pruv", backend, scratch / backend, env)
                    if error:
                        ok = False
                        continue
                    if args.only != "perf":
                        differences = compare(exe, rows, packets, env)
                        print(f"rs/{backend} cases: {len(rows)} rows, {sum(row['kd'] for row in rows)} KD, "
                              f"{len(differences)} unexplained differences")
                        for diff in differences[:20]:
                            print(diff)
                        ok &= not differences
                    if args.only in (None, "perf"):
                        perf(exe, backend, args.rounds, args.repeat, env)
                except (RuntimeError, OSError, subprocess.CalledProcessError) as exc:
                    print(f"rs/{backend}: {getattr(exc, 'stderr', None) or exc}", file=sys.stderr)
                    ok = False
        if args.only in (None, "mutants"):
            if args.only == "mutants":
                baseline, error = build(HERE / "root.pruv", "rust", scratch / "baseline", env)
                if error or compare(baseline, rows, packets, env):
                    raise RuntimeError("Rust baseline must pass before running mutants")
            ok &= mutants(rows, packets, scratch, env)
    return 0 if ok else 1


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, RuntimeError, subprocess.SubprocessError) as exc:
        sys.exit(getattr(exc, "stderr", None) or str(exc))
