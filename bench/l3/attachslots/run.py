"""Run the pinned TypeScript oracle, Rust/Pruv comparisons, and mutation checks for the attach/ and slots/ pieces."""
import argparse
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
MAC_COMPILER = Path("/Users/spica4345/Projects/pruv/pruvc-rs/target/release/pruvc")
PIECES = ("attach", "slots")
MUTANTS = {
    "attach": (
        ("cap-off-by-one", "if u > cap { return true; }", "if u >= cap { return true; }"),
        ("astral-one-unit", "u = u + 2;", "u = u + 1;"),
        ("cont-counted", "if c < 128 || (c >= 192 && c < 240) {", "if c < 240 {"),
        ("path-cap", "return 8192;", "return 8191;"),
        ("path-abs-skip", "if !is_abs || units_over(path, path_cap()) { return 1; }", "if units_over(path, path_cap()) { return 1; }"),
        ("empty-paths-ok", "paths_n == 0 || paths_n > per_request()", "paths_n > per_request()"),
        ("n-cap", "return 16;", "return 17;"),
        ("upload-any-n", " || paths_n != 1) { return 2; }", ") { return 2; }"),
        ("upload-text-skip", "(!upload_is_text || !upload_ok ||", "(!upload_ok ||"),
        ("existing-first", "    if !session_found { return 1; }\n    if existing_found { return 2; }\n    return 0;",
         "    if existing_found { return 2; }\n    if !session_found { return 1; }\n    return 0;"),
        ("limit-ge", "if pending_n + new_n > per_request() { return 1; }", "if pending_n + new_n >= per_request() { return 1; }"),
        ("scene-ignore-count", "while i < n && i < files\n", "while i < n\n"),
        ("scene-flag-inverted", "if flags[i] != 0 {", "if flags[i] == 0 {"),
    ),
    "slots": (
        ("enter-gt", "if used >= limit { return 1; }", "if used > limit { return 1; }"),
        ("enter-abort-ignored", "if closed || aborted { return 2; }", "if closed { return 2; }"),
        ("enter-closed-ignored", "if closed || aborted { return 2; }", "if aborted { return 2; }"),
        ("finish-uncounted-hands", "    if !counted { return 0; }\n", ""),
        ("finish-waiters-two", "if waiters > 0 { return 1; }", "if waiters > 1 { return 1; }"),
        ("finish-never-pass", "if waiters > 0 { return 1; }", "if waiters > 100000 { return 1; }"),
        ("promote-first-only", "if keys[i] == key { hits = hits + 1; }", "if keys[i] == key && hits == 0 { hits = hits + 1; }"),
        ("promote-zero-key-skip", "if keys[i] == key { hits = hits + 1; }", "if keys[i] == key && key != 0 { hits = hits + 1; }"),
        ("clear-short", "    return waiters;\n}", "    return waiters - 1;\n}"),
    ),
}


def command(*args, env, allowed=(0,)):
    result = subprocess.run(list(map(str, args)), capture_output=True, text=True, env=env, timeout=900)
    if result.returncode not in allowed:
        raise RuntimeError(f"{args[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def compare(exe, label, lane, wire, env):
    result = command(exe, lane, wire, env=env, allowed=(0, 1))
    output = result.stdout.strip()
    match = re.fullmatch(r"([1-9][0-9]*) cases, ([0-9]+) mismatches", output)
    if not match or (int(match[2]) != 0) != (result.returncode == 1):
        raise RuntimeError(f"{label}/{lane}: invalid harness result\n{result.stderr}")
    print(f"{label}/{lane}: {output}", flush=True)
    if result.stderr:
        print(result.stderr, end="", file=sys.stderr, flush=True)
    return result.returncode == 0


def build(piece, work, env, args, source=None, backend="rust", verify=True):
    work.mkdir()
    env = {**env, "TMPDIR": str(work)}
    bindings = work / "sol.rs"
    link = []
    if source is not None:
        flags = ["--backend", backend, "--manifest", source.with_name("pruv.json"),
                 "--proof-cache", work / "proof-cache", "--module-cache", work / "module-cache"]
        if not verify:
            flags.append("--no-verify")
        if backend == "rust":
            command(args.compiler, source, "-o", bindings, "--emit", "rs", *flags, env=env)
        else:
            ir = work / "sol.ll"
            command(args.compiler, source, "-o", ir, "--emit", "ll", "--rust-bindings", bindings,
                    *flags, env=env)
            obj = work / "sol.o"
            runtime = work / "runtime.o"
            command(args.clang, "-O2", "-Wno-override-module", "-c", ir, "-o", obj, env=env)
            command(args.clang, "-O2", "-std=c11", "-DPRUV_RUST_ALLOCATOR", "-c",
                    HERE.parents[2] / "pruvc/runtime.c", "-o", runtime, env=env)
            link = ["-C", f"link-arg={obj}", "-C", f"link-arg={runtime}"]
    harness = work / "main.rs"
    outimpl = ("impl Ints for sol::pruv_owned::PruvOwned<i64> { fn i64s(&self) -> &[i64] { self.as_slice() } }"
               if backend == "llvm" and source is not None else "")
    hand = HERE / piece / f"hand/{piece}.rs"
    harness.write_text((HERE / "harness.rs").read_text().replace("@OUTIMPL@", outimpl)
                       .replace("@HAND@", str(hand)).replace("@SOL@", str(bindings)))
    exe = work / "runner"
    extra = ["--cfg", f"piece_{piece}"] + (["--cfg", "hand_only"] if source is None else [])
    command(args.rustc, "--edition", "2021", "-O", harness, "-o", exe, *extra, *link, env=env)
    return exe


def run_piece(piece, args, work, env, wire):
    root = HERE / piece / "root.pruv"
    manifest = HERE / piece / "pruv.json"
    original = root.read_text()
    hand_fns = re.findall(r"^(pub )?fn (\w+)", (HERE / piece / f"hand/{piece}.rs").read_text(), re.M)
    if hand_fns != re.findall(r"^(pub )?fn (\w+)", original, re.M):
        raise RuntimeError(f"{piece}: hand and Pruv function order or visibility differs")
    exe = build(piece, work / "hand", env, args)
    hand_clean = compare(exe, f"{piece}/rust", "hand", wire, env)
    if args.hand_only:
        return hand_clean, True, 0
    clean = {}
    for backend in ("rust", "llvm"):
        label = f"{piece}/rs/{backend}" + (" (unverified)" if args.no_verify else "")
        try:
            exe = build(piece, work / backend, env, args, root, backend, not args.no_verify)
            clean[backend] = compare(exe, label, "pruv", wire, env)
            if args.perf and clean[backend]:
                print(label + "\n" + command(exe, "perf", args.rounds, env=env).stdout, end="", flush=True)
        except (RuntimeError, OSError, subprocess.SubprocessError) as error:
            print(f"{label}: {error}", file=sys.stderr, flush=True)
            clean[backend] = False
    killed = 0
    if clean["rust"]:
        for name, old, new in MUTANTS[piece]:
            if original.count(old) != 1:
                raise RuntimeError(f"nonunique mutation anchor: {old}")
            directory = work / f"{piece}-{name}"
            directory.mkdir()
            mutant = directory / "root.pruv"
            mutant.write_text(original.replace(old, new, 1))
            shutil.copyfile(manifest, directory / "pruv.json")
            exe = build(piece, directory / "build", env, args, mutant, verify=False)
            killed += not compare(exe, f"{piece}/{name}", "pruv", wire, env)
    print(f"{piece} mutants: {killed}/{len(MUTANTS[piece])} killed", flush=True)
    return hand_clean, all(clean.values()), killed == len(MUTANTS[piece])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, required=True)
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=2000)
    parser.add_argument("--compiler", default=os.getenv("PRUVC_RS") or
                        (str(MAC_COMPILER) if MAC_COMPILER.is_file() else "pruvc"))
    parser.add_argument("--rustc", default=os.getenv("RUSTC", "rustc"))
    parser.add_argument("--clang", default=os.getenv("CLANG", "clang"))
    parser.add_argument("--perf", action="store_true", help="print smoke ratios (Pruv/hand) for clean backends")
    parser.add_argument("--rounds", type=int, default=3)
    parser.add_argument("--hand-only", action="store_true")
    parser.add_argument("--no-verify", action="store_true", help="run the differential gate without proofs")
    parser.add_argument("--piece", choices=PIECES, action="append")
    args = parser.parse_args()
    if args.random < 0:
        parser.error("--random must be nonnegative")
    with tempfile.TemporaryDirectory(prefix=".gate-", dir=HERE) as temp:
        work = Path(temp)
        env = {**os.environ, "TMPDIR": temp}
        oracle = command(os.getenv("NODE", "node"), HERE / "judge.mjs", args.lair_copy.resolve(),
                         work, args.seed, args.random, env=env)
        print(oracle.stdout.strip(), flush=True)
        ok = True
        for piece in args.piece or PIECES:
            (work / piece).mkdir()
            hand_clean, pruv_clean, mutants_clean = run_piece(piece, args, work / piece, env, work / f"{piece}.txt")
            ok = ok and hand_clean and pruv_clean and mutants_clean
        return int(not ok)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
