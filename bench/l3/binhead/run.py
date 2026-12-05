#!/usr/bin/env python3
"""Build the binary header ports and check them against Lair."""
import argparse
import json
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
COMMIT = "8bd72631"
SOURCES = ("src/backend/migrate/zip-stream.ts", "src/desktop/browser/qr-read.ts")
MUTANTS = {
    "zip_id": ("if id == 1 {", "if id == 2 {"),
    "zip_overflow": ("if length > n - start", "if length >= n - start"),
    "zip_disk_endian": ("out.disk = le32(bytes, q);", "out.disk = be32(bytes, q);"),
    "jpeg_fill": ("at = at + 1; continue;", "at = at + 2; continue;"),
    "jpeg_sof": ("marker != 196 &&", "marker != 197 &&"),
    "png_tag": ("u8(head[15]) == 82 {", "u8(head[15]) == 83 {"),
}


def run(command, env, payload=None, allow_failure=False):
    result = subprocess.run(
        [str(arg) for arg in command], cwd=HERE, env=env, input=payload,
        text=True, encoding="utf-8", capture_output=True, timeout=180,
    )
    if result.returncode and not allow_failure:
        raise RuntimeError(f"{command[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def compiler_path(env):
    if env.get("PRUVC_RS"):
        return Path(env["PRUVC_RS"]).resolve()
    for directory in (REPO / "pruvc-rs", REPO):
        candidate = directory / "target/release/pruvc"
        if candidate.is_file():
            return candidate
    raise RuntimeError("Set PRUVC_RS to a prebuilt pruvc binary.")


def link(work, env, flags):
    shutil.copy2(HERE / "harness.rs", work)
    shutil.copytree(HERE / "hand", work / "hand")
    rustc = env.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    binary = work / "runner"
    run([rustc, "--edition=2021", "-O", work / "harness.rs", "-o", binary, *flags], env)
    return binary


def build(compiler, backend, source, work, env):
    work.mkdir()
    root = work / "root.pruv"
    root.write_text(source, encoding="utf-8")
    manifest = work / "pruv.json"
    shutil.copy2(HERE / "pruv.json", manifest)
    bindings = work / "solution.rs"
    ir = work / "solution.ll"
    command = [
        compiler, root, "--manifest", manifest, "--backend", backend,
        "--proof-cache", work.parent / "proof", "--module-cache", work.parent / "modules",
    ]
    if backend == "llvm":
        command += ["--emit", "ll", "-o", ir, "--rust-bindings", bindings]
    else:
        command += ["--emit", "rs", "-o", bindings]
    result = run(command, env, allow_failure=True)
    if result.returncode:
        return None, result.stdout + result.stderr
    flags = []
    if backend == "llvm":
        clang = env.get("CLANG", "clang")
        generated = work / "solution.o"
        runtime = work.parent / "runtime.o"
        run([clang, "-O2", "-Wno-override-module", "-c", ir, "-o", generated], env)
        if not runtime.exists():
            run([clang, "-O2", "-std=c11", "-DPRUV_RUST_ALLOCATOR", "-c",
                 REPO / "pruvc/runtime.c", "-o", runtime], env)
        flags = ["-C", f"link-arg={generated}", "-C", f"link-arg={runtime}"]
    return link(work, env, flags), ""


def oracle(args, work, env):
    copy = args.lair_copy.resolve() if args.lair_copy else work / "lair"
    if not args.lair_copy:
        repo = env.get("LAIR_REPO", Path.home() / "Projects/lair")
        for path in SOURCES:
            destination = copy / path
            destination.parent.mkdir(parents=True, exist_ok=True)
            show = run(["git", "-C", repo, "show", f"{COMMIT}:{path}"], env)
            destination.write_text(show.stdout, encoding="utf-8")
    result = run(["node", HERE / "judge.mjs", copy, args.seed % (2 ** 32), args.random], env)
    return json.loads(result.stdout)


def differences(binary, lane, cases, env):
    input_text = "".join(case["input"] + "\n" for case in cases)
    actual = run([binary, lane], env, input_text).stdout.splitlines()
    if len(actual) != len(cases):
        raise RuntimeError(f"{lane}: received {len(actual)} results for {len(cases)} cases")
    return [(i, case["input"], case["expected"], value)
            for i, (case, value) in enumerate(zip(cases, actual)) if case["expected"] != value]


def report(label, binary, lane, cases, env):
    diffs = differences(binary, lane, cases, env)
    print(f"{label}: {len(cases)} cases, {len(diffs)} differences", flush=True)
    for i, case, expected, actual in diffs[:10]:
        print(f"  {i}: {case[:120]} expected {expected}, got {actual}", flush=True)
    return not diffs


def proof_rejection(error):
    try:
        diagnostics = [json.loads(line) for line in error.splitlines() if line.strip()]
        return bool(diagnostics) and all(item.get("stage") == "verify" for item in diagnostics)
    except (ValueError, AttributeError):
        return False


def check_mutants(compiler, backend, source, work, cases, env):
    kills = 0
    for name, (site, replacement) in MUTANTS.items():
        if source.count(site) != 1:
            raise RuntimeError(f"Expected exactly one mutation site for {name}")
        binary, error = build(compiler, backend, source.replace(site, replacement),
                              work / f"{backend}-{name}", env)
        if binary:
            outcome = "oracle mismatch" if differences(binary, "pruv", cases, env) else "survived"
        else:
            outcome = "proof rejection" if proof_rejection(error) else "build error"
            if outcome == "build error":
                print(error.rstrip(), flush=True)
        kills += outcome in ("proof rejection", "oracle mismatch")
        print(f"rs/{backend} {name}: {outcome}", flush=True)
    print(f"rs/{backend}: {kills}/{len(MUTANTS)} mutants killed", flush=True)
    return kills == len(MUTANTS)


def perf_cells():
    zip64 = bytes.fromhex("01001c00") + bytes(range(1, 7)) + bytes(2)
    zip64 += bytes(16) + bytes.fromhex("ffffffff")
    skip = bytes.fromhex("02000400") + bytes(4)
    soi = bytes.fromhex("ffd8")
    sof = bytes.fromhex("ffc00002081234abcd")
    app = bytes.fromhex("ffe00006") + bytes(4)
    long_app = bytes.fromhex("ffe0ffff") + bytes(65533)
    png = bytes.fromhex("89504e470d0a1a0a0000000d49484452ffffffff01020304")
    yield "zip64 tiny", f"zip 15 {zip64.hex()}", 100000
    yield "zip64_extra M", f"zip 15 {(skip * 64 + zip64).hex()}", 50000
    yield "read_size M", f"image {(soi + app * 128 + sof).hex()}", 50000
    yield "read_size L", f"image {(soi + long_app + bytes([255]) * 4096 + sof).hex()}", 5000
    yield "read_size PNG tiny", f"image {png.hex()}", 100000


def measure(binary, label, rounds, env, paired=True):
    for name, case, repeats in perf_cells():
        samples = {"hand": [], "pruv": []}
        expected = None
        for index in range(rounds):
            lanes = ("hand", "pruv") if index % 2 == 0 else ("pruv", "hand")
            for lane in lanes if paired else ("hand",):
                result = run([binary, lane, repeats], env, case + "\n")
                checksum = int(result.stdout)
                if expected is not None and checksum != expected:
                    raise RuntimeError(f"{label} {name} {lane}: checksum {checksum} != {expected}")
                expected = checksum
                samples[lane].append(float(result.stderr))
        hand = statistics.median(samples["hand"])
        summary = f"{label} {name}: hand {hand:.1f} ns"
        if paired:
            pruv = statistics.median(samples["pruv"])
            summary += f", Pruv {pruv:.1f} ns, ratio {pruv / hand:.3f}"
        print(f"{summary}, checksum {expected}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("hand", "cases", "mutants", "perf"))
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=100, help="random trials per entry")
    parser.add_argument("--smoke", action="store_true", help="also run the performance cells")
    parser.add_argument("--rounds", type=int, default=4)
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1:
        parser.error("--random must be nonnegative and --rounds must be positive")
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as temporary:
        work = Path(temporary)
        env = dict(os.environ, TMPDIR=temporary)
        ok = True
        if args.only != "perf":
            cases = oracle(args, work, env)
            hand_dir = work / "hand"
            hand_dir.mkdir()
            binary = link(hand_dir, env, ["--cfg", "hand_only"])
            ok = report("hand", binary, "hand", cases, env)
            if args.only == "hand":
                if ok and args.smoke:
                    measure(binary, "hand", args.rounds, env, paired=False)
                return 0 if ok else 1

        compiler = compiler_path(env)
        source = (HERE / "root.pruv").read_text(encoding="utf-8")
        for backend in ("rust", "llvm"):
            label = f"rs/{backend}"
            binary, error = build(compiler, backend, source, work / backend, env)
            if not binary:
                print(f"{label}: compilation failed\n{error.rstrip()}", flush=True)
                ok = False
                continue
            if args.only != "perf":
                same = report(label, binary, "pruv", cases, env)
                ok &= same
                if same and args.only in (None, "mutants"):
                    ok &= check_mutants(compiler, backend, source, work, cases, env)
            if args.only == "perf" or args.smoke:
                measure(binary, label, args.rounds, env)
        return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
