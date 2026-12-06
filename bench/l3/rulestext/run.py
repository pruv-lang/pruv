"""Run the pinned TypeScript oracle, Rust/Pruv comparisons, and mutation checks for the rulestext piece (LMAP-OK)."""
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
PIECES = ("rulestext",)
MUTANTS = {
    "rulestext": (
        ("offered-codex-and", "if mode_is_execute || new_thread {", "if mode_is_execute && new_thread {"),
        ("offered-temporary-only", "if temporary || participant_run {", "if temporary {"),
        ("gate-codex-or", "if engine_is_codex && !mode_is_execute {", "if engine_is_codex || !mode_is_execute {"),
        ("gate-no-offered", "if !has_main || !has_engine || policy_invalid || !has_delegate_tool || !offered {",
         "if !has_main || !has_engine || policy_invalid || !has_delegate_tool {"),
        ("refusal-research-only", "if !engine_is_codex || (request_mode_code != 1 && request_mode_code != 2) || delegate_mode_is_research {",
         "if !engine_is_codex || request_mode_code != 1 || delegate_mode_is_research {"),
        ("label-speed-bit", "mask = mask + 8;", "mask = mask + 4;"),
        ("roles-readonly-ignored", "if use_codes[i] == want_use && (!read_only || default_is_research[i] != 0) {", "if use_codes[i] == want_use {"),
        ("delegated-more-count", "out = vec_push::<i64>(move out, count - 1);", "out = vec_push::<i64>(move out, count);"),
        ("delegated-auto-engine", "target_label_parts(true, main_model_ok, false, false));\n            out = vec_push::<i64>(move out, 1);",
         "target_label_parts(true, main_model_ok, false, false));\n            out = vec_push::<i64>(move out, 0);"),
        ("merge-caps-ignored", "if label_ids[f] == label_ids[i] && cap_ids[f] == cap_ids[i] {", "if label_ids[f] == label_ids[i] {"),
        ("merge-dup-modes", "if vec_get::<i64>(out, at + 1 + k) == mode {", "if vec_get::<i64>(out, at + 1 + k) == mode + 100 {"),
        ("engine-write-kept", "bits = bits & (15 - mode_write());", "bits = bits & 15;"),
        ("engine-readonly-kept", "bits = bits & mode_research();", "bits = bits & 3;"),
        ("plan-applies-readonly", "if main_applies && !read_only {", "if main_applies {"),
        ("plan-notes-rule", "if notes_kind > 0 && !(read_only && (notes_kind == 1 || notes_kind == 2)) {", "if notes_kind > 0 {"),
        ("plan-high-read", "if read_only && frequency_high {", "if frequency_high {"),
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
    hand = HERE / f"hand/{piece}.rs"
    harness.write_text((HERE / "harness.rs").read_text().replace("@OUTIMPL@", outimpl)
                       .replace("@HAND@", str(hand)).replace("@SOL@", str(bindings)))
    exe = work / "runner"
    extra = ["--cfg", f"piece_{piece}"] + (["--cfg", "hand_only"] if source is None else [])
    command(args.rustc, "--edition", "2021", "-O", harness, "-o", exe, *extra, *link, env=env)
    return exe


def run_piece(piece, args, work, env, wire):
    root = HERE / "root.pruv"
    manifest = HERE / "pruv.json"
    original = root.read_text()
    hand_fns = re.findall(r"^(pub )?fn (\w+)", (HERE / f"hand/{piece}.rs").read_text(), re.M)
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
