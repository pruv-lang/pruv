"""Run the pinned TypeScript oracle, Rust/Pruv comparisons, and mutation checks."""
import argparse
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
HAND = HERE / "hand/rcpttrim.rs"
ROOT = HERE / "root.pruv"
MANIFEST = HERE / "pruv.json"
MAC_COMPILER = Path("/Users/spica4345/Projects/pruv/pruvc-rs/target/release/pruvc")
MUTANTS = (
    ("state-processing", 'if string_eq(state, "processing") { return 1; }', 'if string_eq(state, "processing") { return 0; }'),
    ("state-else-done", "    return 0;\n}\n\n// get (l69-74)", "    return 2;\n}\n\n// get (l69-74)"),
    ("keep-parse", "if code == 2 && !result_null && parse_ok { return", "if code == 2 && !result_null { return"),
    ("keep-null", "if code == 2 && !result_null && parse_ok { return", "if code == 2 && parse_ok { return"),
    ("astral-one", "units = units + 2;", "units = units + 1;"),
    ("units-bytes", "} else if b >= 192 || b < 128 {", "} else if b >= 128 || b < 128 {"),
    ("size-hash-bytes", "i64(utf16_units(hash))", "i64(byte_len(hash))"),
    ("limit-and", "(count > max_rows() || bytes > max_bytes())", "(count > max_rows() && bytes > max_bytes())"),
    ("count-ge", "count > max_rows()", "count >= max_rows()"),
    ("bytes-ge", "bytes > max_bytes()", "bytes >= max_bytes()"),
    ("day-lt", "<= day_ms() && at[i] > dropped", "< day_ms() && at[i] > dropped"),
    ("dropped-first", "&& at[i] > dropped {", "&& dropped == 0 {"),
    ("update-ge", "if dropped > 0 && dropped > current { return dropped; }", "if dropped > 0 && dropped >= current { return dropped; }"),
    ("value-empty", "if n == 0 { return -1; }", "if n == 0 { return 0; }"),
    ("value-cap", "        if value > 9007199254740991 { return -1; }", "        if value > 9007199254740992 { return -1; }"),
)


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


def build(work, env, args, source=None, backend="rust", verify=True):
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
    outimpl = ("impl Bytes for sol::pruv_owned::PruvOwned<u8> { fn u8s(&self) -> &[u8] { self.as_slice() } }"
               if backend == "llvm" and source is not None else "")
    harness.write_text((HERE / "harness.rs").read_text().replace("@OUTIMPL@", outimpl)
                       .replace("@HAND@", str(HAND)).replace("@SOL@", str(bindings)))
    exe = work / "runner"
    extra = ["--cfg", "hand_only"] if source is None else []
    command(args.rustc, "--edition", "2021", "-O", harness, "-o", exe, *extra, *link, env=env)
    return exe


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
    args = parser.parse_args()
    if args.random < 0:
        parser.error("--random must be nonnegative")

    original = ROOT.read_text()
    hand_fns = [m for m in re.findall(r"^(pub )?fn (\w+)", HAND.read_text(), re.M) if m[1] != "push_char"]
    if hand_fns != re.findall(
            r"^(pub )?fn (\w+)", original, re.M):
        raise RuntimeError("Hand and Pruv function order or visibility differs")
    with tempfile.TemporaryDirectory(prefix=".gate-", dir=HERE) as temp:
        work = Path(temp)
        env = {**os.environ, "TMPDIR": temp}
        wire = work / "cases.txt"
        oracle = command(os.getenv("NODE", "node"), HERE / "judge.mjs", args.lair_copy.resolve(),
                         wire, args.seed, args.random, env=env)
        print(oracle.stdout.strip(), flush=True)
        exe = build(work / "hand", env, args)
        hand_clean = compare(exe, "rust", "hand", wire, env)
        if args.hand_only:
            return int(not hand_clean)

        clean = {}
        for backend in ("rust", "llvm"):
            label = f"rs/{backend}" + (" (unverified)" if args.no_verify else "")
            try:
                exe = build(work / backend, env, args, ROOT, backend, not args.no_verify)
                clean[backend] = compare(exe, label, "pruv", wire, env)
                if args.perf and clean[backend]:
                    print(label + "\n" + command(exe, "perf", args.rounds, env=env).stdout,
                          end="", flush=True)
            except (RuntimeError, OSError, subprocess.SubprocessError) as error:
                print(f"{label}: {error}", file=sys.stderr, flush=True)
                clean[backend] = False

        killed = 0
        if clean["rust"]:
            for name, old, new in MUTANTS:
                if original.count(old) != 1:
                    raise RuntimeError(f"nonunique mutation anchor: {old}")
                directory = work / name
                directory.mkdir()
                mutant = directory / "root.pruv"
                mutant.write_text(original.replace(old, new, 1))
                shutil.copyfile(MANIFEST, directory / "pruv.json")
                exe = build(directory / "build", env, args, mutant, verify=False)
                killed += not compare(exe, name, "pruv", wire, env)
        print(f"Mutants: {killed}/{len(MUTANTS)} killed", flush=True)
        return int(not hand_clean or not all(clean.values()) or killed != len(MUTANTS))


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
