#!/usr/bin/env python3
"""Build both Pruv backends and run the pinned Lair cases, mutants, or smoke."""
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
import llvm_lto

CELLS = ("port_address", "describe", "menu_groups", "copy_target")
BACKENDS = ("rust", "llvm")
MUTANTS = (
    ("is_on", "return state.has && state.phase == TsPhase::On;",
     "return state.phase == TsPhase::On;"),
    ("address_empty", "if len(address) != 0", "if len(address) == 0"),
    ("suggested_conflict", "if state.has && state.phase == TsPhase::Conflict",
     "if state.has && state.phase == TsPhase::On"),
    ("port_max", "port > 65535", "port >= 65535"),
    ("port_default", "is_default = value == port;", "is_default = value != port;"),
    ("open_ignores_busy", "gate.flowing || gate.busy || gate.locked {",
     "gate.flowing || gate.locked {"),
    ("force_owned", "if owned == Some(false)", "if owned == Some(true)"),
    ("resume_generation", "if has && same_generation &&", "if has && !same_generation &&"),
    ("copy_off", "let text: String = move state.off_command;",
     "let text: String = move state.command;"),
    ("row_reading", "if reading { return RowKind::Reading; }",
     "if !reading { return RowKind::Reading; }"),
    ("describe_wait", "(ui.waiting && !ui.has_box)", "(ui.waiting && ui.has_box)"),
    ("wait_expired", "if !wait.expired && wait.can_reopen",
     "if wait.expired && wait.can_reopen"),
    ("menu_on_lock", "item(ItemKind::TurnOff, lock)", "item(ItemKind::TurnOff, other)"),
    ("menu_copy", "if copy_has_text {", "if !copy_has_text {"),
)

RSS = """
import resource, subprocess, sys
result = subprocess.run(sys.argv[1:])
rss = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
print(rss if sys.platform == "darwin" else rss * 1024, file=sys.stderr)
sys.exit(result.returncode)
"""


def run(cmd, env, *, check=True):
    return subprocess.run(list(map(str, cmd)), cwd=REPO, env=env, text=True,
                          capture_output=True, timeout=300, check=check)


def build(root, out, backend, scratch, env):
    out.mkdir(parents=True)
    llvm = backend == "llvm"
    binding = out / "solution.rs"
    ir = out / "solution.ll"
    compiler = env.get("PRUVC_RS", str(REPO / "pruvc-rs/target/release/pruvc"))
    rustc = env.get("RUSTC") or shutil.which("rustc") or str(Path.home() / ".cargo/bin/rustc")
    cmd = [compiler, root, "--manifest", root.with_name("pruv.json"), "--backend", backend,
           "--proof-cache", scratch / "proof", "--module-cache", scratch / "modules",
           "--emit", "ll" if llvm else "rs", "-o", ir if llvm else binding]
    if llvm:
        cmd += ["--rust-bindings", binding]
    verified = run(cmd, env, check=False)
    if verified.returncode:
        return None, (verified.stdout + verified.stderr).strip()
    link = []
    if llvm:
        link = ["--cfg", "llvm", *llvm_lto.bench_link_args(
            env.get("CLANG", "clang"), ir, REPO / "pruvc/runtime.c", rustc=rustc)]
    main = out / "main.rs"
    main.write_text((HERE / "harness.rs").read_text().replace("@SOL@", str(binding))
                    .replace("@HAND@", str(HERE / "hand/tsservrow.rs")))
    exe = out / "runner"
    run([rustc, "--edition=2021", "-O", main, "-o", exe, *link], env)
    return exe, None


def compare(exe, rows, packets, env):
    actual = run([exe, "cases", packets], env).stdout.splitlines()
    if len(actual) != len(rows):
        raise RuntimeError(f"expected {len(rows)} results, received {len(actual)}")
    differences = []
    for index, (row, output) in enumerate(zip(rows, actual), 1):
        hand, pruv = output.split("|")
        for lane, value in (("hand", hand), ("pruv", pruv)):
            if value != row["expected"]:
                differences.append((index, row["label"], lane, row["expected"], value))
    return differences


def mutate(rows, packets, scratch, env):
    source = (HERE / "root.pruv").read_text()
    killed = 0
    for name, before, after in MUTANTS:
        if source.count(before) != 1:
            raise ValueError(f"mutation {name} must match exactly once")
        directory = scratch / name
        directory.mkdir()
        root = directory / "root.pruv"
        root.write_text(source.replace(before, after, 1))
        shutil.copyfile(HERE / "pruv.json", root.with_name("pruv.json"))
        exe, error = build(root, directory / "rust", "rust", scratch, env)
        if exe is None:
            codes = [entry.get("code") for line in error.splitlines() if line.startswith("{")
                     for entry in [json.loads(line)] if entry.get("stage") == "verify"]
            dead = any(code and code not in ("verify_unknown", "verify_resource_limit", "verify_timeout") for code in codes)
            result = f"killed by proof ({', '.join(codes)})" if dead else f"BUILD ERROR {error}"
        else:
            differences = compare(exe, rows, packets, env)
            dead = bool(differences) and all(d[2] == "pruv" for d in differences)
            result = f"killed by cases ({len(differences)} differences)" if dead else "SURVIVED"
        print(f"{name}: {result}", flush=True)
        killed += dead
    print(f"mutants: {killed}/{len(MUTANTS)} killed", flush=True)
    return killed == len(MUTANTS)


def perf(exe, backend, rounds, env):
    for cell in CELLS:
        samples = {"hand": [], "pruv": []}
        for order in (("hand", "pruv"), ("pruv", "hand"), ("hand", "pruv")):
            for lane in order:
                result = run([sys.executable, "-c", RSS, exe, "perf", rounds, lane, cell], env)
                samples[lane].append(dict(json.loads(result.stdout),
                                          max_rss_bytes=int(result.stderr.strip().splitlines()[-1])))
        summary = {lane: {key: statistics.median(s[key] for s in rows)
                          for key in rows[0]} for lane, rows in samples.items()}
        summary["ratio"] = {key: summary["pruv"][key] / summary["hand"][key]
                            for key in ("median_ns", "max_rss_bytes")}
        print(json.dumps(dict(summary, backend=backend, cell=cell)), flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("--seed", type=int, default=92)
    parser.add_argument("--random", type=int, default=2000, help="random UI and port rows per family")
    parser.add_argument("--rounds", type=int, default=128000, help="calls per smoke process")
    parser.add_argument("--lair-copy", type=Path, help="directory containing pinned Lair src/")
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1:
        parser.error("--random must be nonnegative and --rounds positive")
    ok = True
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as temp:
        scratch = Path(temp)
        env = dict(os.environ, TMPDIR=temp, PYTHONDONTWRITEBYTECODE="1")
        packets = scratch / "cases.txt"
        if args.only != "perf":
            cmd = ["node", HERE / "judge.mjs", args.seed, args.random]
            if args.lair_copy:
                cmd += ["--lair-copy", args.lair_copy.resolve()]
            rows = [json.loads(line) for line in run(cmd, env).stdout.splitlines()]
            packets.write_text("".join(row["input"] + "\n" for row in rows))
        backends = ("rust",) if args.only == "mutants" else BACKENDS
        for backend in backends:
            exe, error = build(HERE / "root.pruv", scratch / backend, backend, scratch, env)
            if error:
                print(f"rs/{backend} build failed: {error}", file=sys.stderr, flush=True)
                ok = False
                continue
            if args.only != "perf":
                differences = compare(exe, rows, packets, env)
                print(f"rs/{backend} cases: {len(rows)} rows, {sum(row['kd'] for row in rows)} KD, "
                      f"{len(differences)} unexplained differences", flush=True)
                for diff in differences[:12]:
                    print(diff, flush=True)
                ok &= not differences
            if args.only in (None, "perf"):
                perf(exe, backend, args.rounds, env)
        if ok and args.only in (None, "mutants"):
            ok &= mutate(rows, packets, scratch, env)
    return 0 if ok else 1


if __name__ == "__main__":
    try:
        sys.exit(main())
    except subprocess.CalledProcessError as exc:
        sys.exit(exc.stderr or str(exc))
