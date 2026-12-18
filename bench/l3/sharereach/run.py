#!/usr/bin/env python3
"""Build both backends and run the pinned Lair oracle, mutations, or smoke cells."""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto  # noqa: E402
COMMIT = "6e0d8b40"
LAIR = Path(os.environ.get("LAIR_REPO", Path.home() / "Projects/lair"))
LAIR_FILES = ('src/renderer/share-ui.ts', 'src/shared/share-format.ts')


def lair_dir(copy, scratch):
    """Return a directory holding the pinned Lair sources: --lair-copy, else git show from LAIR_REPO."""
    if copy:
        return copy.resolve()
    if not LAIR.is_dir():
        raise SystemExit(f"Lair checkout missing at {LAIR}. Pass --lair-copy DIR with {LAIR_FILES} from {COMMIT}.")
    out = scratch / "lair"
    for path in LAIR_FILES:
        text = subprocess.run(["git", "-C", str(LAIR), "show", f"{COMMIT}:{path}"], check=True, capture_output=True).stdout
        (out / path).parent.mkdir(parents=True, exist_ok=True)
        (out / path).write_bytes(text)
    return out


BACKENDS = ("rust", "llvm")
MUTANTS = (
    ("allow_temp", "if temporary { return false; }", "if temporary { return true; }"),
    ("allow_web", "if web { return input_open; }", "if web { return true; }"),
    ("allow_remote", "return !remote || (host_admin && input_open);", "return !remote || input_open;"),
    ("private_local", 'suffix(host, ".local")', 'suffix(host, ".invalid")'),
    ("private_10", "x == 10 ||", "x == 11 ||"),
    ("private_172_low", "y >= 16", "y >= 17"),
    ("private_172_high", "y <= 31", "y <= 30"),
    ("private_169", "y == 254", "y == 253"),
    ("private_octet_max", "if value > 255 { return None; }", "if value >= 255 { return None; }"),
    ("closed", "if !parsed { return WebReach::Closed; }", "if !parsed { return WebReach::Outside; }"),
    ("minutes", "return Left::Minutes(1 + (left_ms - 1) / 60000);", "return Left::Minutes(1);"),
    ("days", "if hours >= 48 {", "if hours >= 49 {"),
    ("line_ellipsis", 'string_push_str(move out, "…")', 'string_push_str(move out, "...")'),
    ("line_pair", "if byte >= 240 { width = 2; }", "if byte >= 240 { width = 1; }"),
    ("extension_dotfile", "path[i] == 46 && i > name", "path[i] == 46 && i >= name"),
    ("refusal_svg", '|| string_eq(ext, "svg");', '|| string_eq(ext, "txt");'),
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
    compiler = env.get("PRUVC_RS") or (default if default.is_file() else shutil.which("pruvc")
                                     or Path.home() / "Projects/pruv/pruvc-rs/target/release/pruvc")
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
                    .replace("@HAND@", str(HERE / "hand/sharereach.rs")))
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
                differences.append((index, row["label"], lane, row["expected"], actual))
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


def perf(exe, backend, rounds, env):
    # Each wrapper waits for exactly one child, so RUSAGE_CHILDREN reports
    # the peak for this cell group without accumulating previous processes.
    rss_wrapper = """import resource, subprocess, sys
result = subprocess.run(sys.argv[1:])
rss = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
if sys.platform != "darwin":
    rss *= 1024
print(f"max_rss_bytes={rss}", file=sys.stderr)
sys.exit(result.returncode)
"""
    for lane in ("hand", "pruv"):
        for n in (0, 64, 4096, 65536):
            cmd = [exe, "perf", rounds, n, lane]
            if sys.platform == "darwin" or sys.platform.startswith("linux"):
                measurement = run([sys.executable, "-c", rss_wrapper, *cmd], env)
            else:
                measurement = run(cmd, env)
            match = re.search(r"max_rss_bytes=(\d+)", measurement.stderr)
            rss = int(match[1]) if match else None
            for line in measurement.stdout.splitlines():
                print(json.dumps(dict(json.loads(line), backend=backend, max_rss_bytes=rss)))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("--seed", type=int, default=90)
    parser.add_argument("--random", type=int, default=3000)
    parser.add_argument("--rounds", type=int, default=1000)
    parser.add_argument("--lair-copy", type=Path, default=None,
                        help="directory with the pinned Lair src/ files (default: git show from $LAIR_REPO)")
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1:
        parser.error("--random must be nonnegative and --rounds must be positive")
    ok = True
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as tmp:
        scratch = Path(tmp)
        env = dict(os.environ, TMPDIR=str(scratch), PYTHONDONTWRITEBYTECODE="1")
        packets = scratch / "cases.txt"
        if args.only != "perf":
            oracle = run(["node", HERE / "judge.mjs", args.seed, args.random, lair_dir(args.lair_copy, scratch)], env)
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
                        perf(exe, backend, args.rounds, env)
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
    except subprocess.CalledProcessError as exc:
        sys.exit(exc.stderr or str(exc))
