#!/usr/bin/env python3
"""Compare the two Pruv backends and hand Rust against the pinned Lair oracle."""
import argparse
import json
import os
from pathlib import Path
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
LAIR_FILES = ('src/logic/theme-package.ts', 'src/shared/theme-catalog.ts', 'src/shared/icon-names.ts')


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
    ("range_sort_missing", "    vec_sort_by_key::<ZipRange>(inout ranges, start_key);\n", ""),
    ("range_sort_descending", "return i64(range.start);", "return -i64(range.start);"),
    ("image_extension", 'text_is(ext, "jpg")', 'text_is(ext, "jpeg")'),
    ("font_extension", 'text_is(ext, "woff2")', 'text_is(ext, "woff")'),
    ("signature_dot", 'b != 46 {', 'b != 43 {'),
    ("crc_table_word", '0, 1996959894, 3993919788', '0, 1996959895, 3993919788'),
    ("extra_zip64", 'load_le(data, i, 2) == 1', 'load_le(data, i, 2) == 2'),
    ("end_disk", 'load_le(data, end + 4, 2) != 0', 'load_le(data, end + 4, 2) == 0'),
    ("central_symlink", '== 40960', '== 45056'),
    ("local_crc", 'load_le(data, from + 14, 4) != crc', 'load_le(data, from + 14, 4) == crc'),
    ("unpacked_limit", 'unpacked > UNPACKED', 'unpacked >= UNPACKED'),
    ("build_total", 'if total > INPUT', 'if total >= INPUT'),
    ("row_negative", 'row.bytes < 0', 'row.bytes <= 0'),
    ("notice_suffix", 'move out, ".license.txt"', 'move out, ".licenses.txt"'),
)


def run(cmd, env, *, check=True):
    return subprocess.run([str(arg) for arg in cmd], cwd=HERE, env=env, text=True,
                          capture_output=True, check=check, timeout=240)


def tool(env, name, default):
    return env.get(name, str(default))


def build(root, backend, out, cache, env):
    out.mkdir()
    binding = out / "solution.rs"
    llvm = backend == "llvm"
    release = REPO / "pruvc-rs/target/release/pruvc"
    if not release.is_file():
        release = Path.home() / "Projects/pruv/pruvc-rs/target/release/pruvc"
    compiler = tool(env, "PRUVC_RS", shutil.which("pruvc") or release)
    rustc = tool(env, "RUSTC", shutil.which("rustc") or Path.home() / ".cargo/bin/rustc")
    link = []
    cfg = []
    if backend == "hand":
        cfg = ["--cfg", "hand_only"]
    else:
        ir = out / "solution.ll"
        args = [compiler, root, "--manifest", root.with_name("pruv.json"), "--backend", backend,
                "--proof-cache", cache / "proof", "--module-cache", cache / "modules",
                "--emit", "ll" if llvm else "rs", "-o", ir if llvm else binding]
        if llvm:
            args += ["--rust-bindings", binding]
        result = run(args, env, check=False)
        logs = (result.stdout + result.stderr).strip()
        print(f"rs/{backend} {out.name} pruvc: {logs}", flush=True)
        if result.returncode:
            return None, logs
        if llvm:
            link = llvm_lto.bench_link_args(tool(env, "CLANG", "clang"), ir, REPO / "pruvc/runtime.c")
            cfg = ["--cfg", "llvm"]

    main = out / "main.rs"
    main.write_text((HERE / "harness.rs").read_text()
                    .replace("@HAND@", str(HERE / "hand/themepkg.rs"))
                    .replace("@SOL@", str(binding)))
    exe = out / "runner"
    run([rustc, "--edition=2021", "-O", *cfg, main, "-o", exe, *link], env)
    return exe, ""


def compare(exe, cases, packet, env, hand_only=False):
    output = run([exe, "cases", packet], env).stdout.splitlines()
    if len(output) != len(cases):
        raise RuntimeError(f"Expected {len(cases)} outputs, got {len(output)}")
    differences = []
    for i, (case, result) in enumerate(zip(cases, output), 1):
        hand, pruv = result.split("|")
        lanes = [("hand", hand)] if hand_only else [("hand", hand), ("pruv", pruv)]
        for lane, actual in lanes:
            if actual != case["expected"]:
                differences.append((i, case["label"], lane, case["expected"], actual))
    return differences


def mutants(cases, packet, scratch, cache, env):
    source = (HERE / "root.pruv").read_text()
    killed = 0
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise RuntimeError(f"Stale mutant {name}")
        directory = scratch / name
        directory.mkdir()
        root = directory / "root.pruv"
        root.write_text(source.replace(old, new, 1))
        shutil.copyfile(HERE / "pruv.json", directory / "pruv.json")
        exe, logs = build(root, "rust", directory / "rust", cache, env)
        if exe:
            differences = compare(exe, cases, packet, env)
            hit = next((diff for diff in differences if diff[2] == "pruv"), None)
            status = f"killed by {hit[1]} (row {hit[0]})" if hit else "survived"
        else:
            diagnostics = [json.loads(line) for line in logs.splitlines() if line.startswith("{")]
            proven = next((d for d in diagnostics if d.get("stage") == "verify"
                           and d.get("code") not in ("verify_unknown", "verify_resource_limit", "verify_timeout")), None)
            status = f"killed by proof ({proven['code']})" if proven else "unresolved compiler rejection"
        killed += status.startswith("killed")
        print(f"mutant {name}: {status}", flush=True)
    print(f"mutants: {killed}/{len(MUTANTS)} killed")
    return killed == len(MUTANTS)


def perf(exe, backend, rounds, env):
    lanes = ("crc32", "read_zip", "build_zip", "package_role", "check_files")
    suffixes = ("hand",) if backend == "hand" else ("hand", "pruv")
    # A fresh supervisor has one child, so its RUSAGE_CHILDREN is per lane.
    supervisor = (
        "import resource, subprocess, sys; "
        "child = subprocess.run(sys.argv[1:]); "
        "print(resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss, file=sys.stderr); "
        "sys.exit(child.returncode)"
    )
    for n in (0, 65536, 1048576):
        for lane in [f"{op}_{suffix}" for op in lanes for suffix in suffixes] + (
                [] if backend == "hand" else ["zip_failure_pruv", "zip_entries_pruv", "zip_ranges_pruv",
                                             "build_failure_pruv", "build_tail_pruv"]):
            args = [exe, "perf", rounds, n, lane]
            has_rss = sys.platform in {"darwin", "linux"}
            result = run([sys.executable, "-c", supervisor, *args] if has_rss else args, env)
            cell = json.loads(result.stdout)
            cell["backend"] = backend
            cell["max_rss_bytes"] = (
                int(result.stderr.strip().splitlines()[-1]) * (1024 if sys.platform == "linux" else 1)
                if has_rss else None
            )
            if backend == "llvm" and lane in {"build_zip_pruv", "check_files_pruv"}:
                cell["off_gate"] = "GAPFIX-5c / GAPFIX-3C"
            print(json.dumps(cell), flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("--seed", type=int, default=90)
    parser.add_argument("--random", type=int, default=3000)
    parser.add_argument("--rounds", type=int, default=51)
    parser.add_argument("--lair-copy", type=Path, default=None,
                        help="directory with the pinned Lair src/ files (default: git show from $LAIR_REPO)")
    parser.add_argument("--backend", choices=("both", *BACKENDS, "hand"), default="both")
    opts = parser.parse_args()
    if opts.rounds < 1 or opts.random < 0:
        parser.error("Rounds must be positive and random must be nonnegative.")
    if opts.backend == "hand" and opts.only not in {"cases", "perf"}:
        parser.error("Hand-only runs support cases and perf.")

    with tempfile.TemporaryDirectory(prefix=".themepkg-", dir=HERE) as tmp:
        scratch = Path(tmp)
        env = {**os.environ, "TMPDIR": str(scratch), "PYTHONDONTWRITEBYTECODE": "1"}
        tempfile.tempdir = str(scratch)  # Keep llvm_lto's compiler probes in the benchmark workspace.
        cache = Path(env.get("THEMEPKG_CACHE", scratch))
        cases = []
        packet = scratch / "cases.txt"
        if opts.only != "perf":
            output = run(["node", HERE / "judge.mjs", lair_dir(opts.lair_copy, scratch), opts.seed, opts.random], env)
            cases = [json.loads(line) for line in output.stdout.splitlines()]
            packet.write_text("".join(case["input"] + "\n" for case in cases))
        success = True
        backends = BACKENDS if opts.backend == "both" else (opts.backend,)
        if opts.only != "mutants":
            for backend in backends:
                try:
                    exe, _ = build(HERE / "root.pruv", backend, scratch / backend, cache, env)
                    if exe is None:
                        success = False
                        continue
                    if opts.only in (None, "cases"):
                        diffs = compare(exe, cases, packet, env, backend == "hand")
                        known = sum(case["expected"] != case["oracleExpected"] for case in cases)
                        print(f"{backend}: {len(cases)} cases, {known} known differences, {len(diffs)} unexplained differences")
                        for diff in diffs[:10]:
                            print(repr(diff)[:500])
                        success &= not diffs
                    if opts.only in (None, "perf"):
                        perf(exe, backend, opts.rounds, env)
                except subprocess.CalledProcessError as error:
                    print(f"{backend}: command failed: {error.stderr}", file=sys.stderr)
                    success = False
                except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
                    print(f"{backend}: {error}", file=sys.stderr)
                    success = False
        if opts.only in (None, "mutants"):
            success &= mutants(cases, packet, scratch, cache, env)
        return 0 if success else 1


if __name__ == "__main__":
    try:
        sys.exit(main())
    except subprocess.CalledProcessError as error:
        sys.exit(error.stderr or str(error))

