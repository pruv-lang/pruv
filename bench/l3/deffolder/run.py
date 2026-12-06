"""Check deffolder against Lair and optionally run the performance smoke cells."""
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
ROOT = HERE / "root.pruv"
HAND = HERE / "hand/deffolder.rs"
MANIFEST = HERE / "pruv.json"
LAIR = Path("/Users/spica4345/Projects/lair")
COMMIT = "ec8f9b03"
SOURCES = ("src/backend/project-default-folder.ts",)
Q_MUTANTS = (
    ("cap-astral-one-unit", "if c >= 240 {\n        w = 2;", "if c >= 248 {\n        w = 2;"),
    ("cap-continuation-counted", "if c < 128 || c >= 192 {", "if c < 128 {"),
    ("cap-off-by-one", "if u + w > name_units() {", "if u + w >= name_units() {"),
    ("no-second-trim", "let end: usize = trim_hi(name, lo, cut);", "let end: usize = cut;"),
    ("no-lead-trim", "let lo: usize = trim_lo(name, 0, n);", "let lo: usize = 0;"),
    ("ctl-c1-short", "s[i + 1] >= 128 && s[i + 1] <= 159 {", "s[i + 1] >= 128 && s[i + 1] <= 158 {"),
    ("ctl-no-line-separator-2029", "(s[i + 2] == 168 || s[i + 2] == 169)", "(s[i + 2] == 168)"),
    ("ctl-ascii-short", "if c <= 31 || c == 127 {", "if c <= 30 || c == 127 {"),
    ("blank-no-nbsp", "if c == 194 && i + 1 < len(s) && s[i + 1] == 160 {", "if c == 194 && i + 1 < len(s) && s[i + 1] == 161 {"),
    ("blank-back-no-wide", "if i - lo >= 3 && blank_len(s, i - 3) == 3 {", "if false && i - lo >= 3 && blank_len(s, i - 3) == 3 {"),
    ("replacement-char", "out = string_push_char(move out, 32);", "out = string_push_char(move out, 95);"),
    ("pick-default-index-zero", "if 0 <= default_index && default_index < len(has_path) {", "if 0 < default_index && default_index < len(has_path) {"),
    ("pick-exact-index-zero", "if e >= 0 {", "if e > 0 {"),
    ("scan-later-created-tie", "if r < 0 {", "if r <= 0 {"),
    ("scan-id-reversed", "better = str_cmp(subview(ids, d.lo, d.hi), subview(ids, bd.lo, bd.hi)) < 0;", "better = str_cmp(subview(ids, d.lo, d.hi), subview(ids, bd.lo, bd.hi)) > 0;"),
    ("scan-created-reversed", "let r: i64 = str_cmp(subview(created, c.lo, c.hi), subview(created, bc.lo, bc.hi));", "let r: i64 = str_cmp(subview(created, bc.lo, bc.hi), subview(created, c.lo, c.hi));"),
    ("scan-taken-ignored", "if has_path[k] != 0 && taken[k] == 0 && flags[k] != 0 {", "if has_path[k] != 0 && flags[k] != 0 {"),
    ("pick-real-kind", "return r * 4 + 2;", "return r * 4 + 1;"),
)

OUTIMPL = "impl Text for sol::pruv_owned::PruvOwned<u8> { fn bytes(&self) -> &[u8] { self.as_slice() } }"


def command(args, check=True):
    result = subprocess.run(list(map(str, args)), capture_output=True, timeout=600)
    if check and result.returncode:
        raise RuntimeError(f"{args[0]} exited {result.returncode}\n"
                           + (result.stdout + result.stderr).decode(errors="replace"))
    return result


def build(compiler, backend, source, directory):
    directory.mkdir(parents=True, exist_ok=True)
    generated = directory / "generated.rs"
    llvm = directory / "generated.ll"
    if backend == "rust":
        flags = ["--emit", "rs", "-o", generated]
    else:
        flags = ["--backend", "llvm", "--emit", "ll", "--rust-bindings", generated, "-o", llvm]
    result = command([compiler, source, "--manifest", source.with_name("pruv.json"), *flags], check=False)
    if result.returncode:
        errors = []
        for line in (result.stdout + result.stderr).decode(errors="replace").splitlines():
            if line.startswith("{"):
                errors.append(json.loads(line))
        if errors and all(error.get("stage") == "verify" for error in errors):
            return None, errors
        raise RuntimeError((result.stdout + result.stderr).decode(errors="replace"))

    link = []
    if backend == "llvm":
        clang = os.getenv("CLANG", "clang")
        for path, flags in (
            (llvm, ["-Wno-override-module"]),
            (REPO / "pruvc/runtime.c", ["-std=c11", "-DPRUV_RUST_ALLOCATOR"]),
        ):
            obj = directory / (path.stem + ".o")
            command([clang, "-O2", *flags, "-c", path, "-o", obj])
            link.extend(["-C", f"link-arg={obj}"])
    harness = directory / "main.rs"
    harness.write_text((HERE / "harness.rs").read_text()
                       .replace("@SOL@", str(generated)).replace("@HAND@", str(HAND))
                       .replace("@OUTIMPL@", OUTIMPL if backend == "llvm" else ""))
    exe = directory / "runner"
    rustc = os.getenv("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    command([rustc, "-O", "--edition", "2021", *(["--cfg", "llvm"] if backend == "llvm" else []), harness, "-o", exe, *link])
    return exe, None


def compare(judge, exe, lane, mutation=False):
    result = command([*judge, exe, lane], check=False)
    output = result.stdout.decode().strip()
    verdict = re.fullmatch(rf"{lane}: \d+ fixtures, (\d+) unexplained differences", output)
    if not verdict or result.returncode != int(int(verdict[1]) != 0):
        raise RuntimeError(f"judge failed\n{output}\n{result.stderr.decode()}")
    print(output, flush=True)
    if result.returncode and not mutation:
        print(result.stderr.decode(), end="", file=sys.stderr)
    return result.returncode == 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, help="directory containing the pinned src tree")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=200)
    parser.add_argument("--perf", action="store_true")
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("rounds must be positive and random must be nonnegative")

    original = ROOT.read_text()
    functions = r"^((?:pub )?)fn (\w+)"
    if re.findall(functions, original, re.M) != re.findall(functions, HAND.read_text(), re.M):
        raise RuntimeError("hand and Pruv function order or visibility differs")
    local = REPO / "pruvc-rs/target/release/pruvc"
    installed = LAIR.parent / "pruv/pruvc-rs/target/release/pruvc"
    compiler = Path(os.getenv("PRUVC_RS") or (local if local.is_file() else installed))
    if not compiler.is_file():
        raise RuntimeError("set PRUVC_RS to an existing pruvc-rs executable")

    with tempfile.TemporaryDirectory(prefix=".gate-", dir=HERE) as tmp:
        work = Path(tmp)
        os.environ["TMPDIR"] = str(work)
        lair = args.lair_copy.resolve() if args.lair_copy else work / "lair"
        if not args.lair_copy:
            for source in SOURCES:
                dest = lair / source
                dest.parent.mkdir(parents=True, exist_ok=True)
                dest.write_bytes(command(["git", "-C", LAIR, "show", f"{COMMIT}:{source}"]).stdout)
        judge = [os.getenv("NODE", "node"), HERE / "judge.mjs", lair, args.seed, args.random]
        print(command(judge).stdout.decode().strip(), flush=True)

        mutants = {}
        for name, before, after in Q_MUTANTS:
            if original.count(before) != 1:
                raise RuntimeError(f"ambiguous mutation anchor: {name}")
            source = work / name / ROOT.name
            source.parent.mkdir()
            source.write_text(original.replace(before, after))
            shutil.copyfile(MANIFEST, source.with_name("pruv.json"))
            mutants[name] = source

        failed = False
        for backend in ("rust", "llvm"):
            try:
                exe, errors = build(compiler, backend, ROOT, work / backend)
                if errors:
                    raise RuntimeError(f"baseline verification failed: {errors}")
                print(f"rs/{backend}", flush=True)
                hand_ok = compare(judge, exe, "hand")
                pruv_ok = compare(judge, exe, "pruv")
                failed |= not (hand_ok and pruv_ok)
                if args.perf and hand_ok and pruv_ok:
                    print(command([exe, "perf", args.rounds]).stdout.decode(), end="", flush=True)
                killed = 0
                for name, source in mutants.items():
                    print(f"rs/{backend}/{name}", flush=True)
                    mutant, errors = build(compiler, backend, source, work / backend / name)
                    if errors:
                        print("killed by verification", flush=True)
                        killed += 1
                    else:
                        killed += not compare(judge, mutant, "pruv", mutation=True)
                print(f"rs/{backend}: {killed}/{len(mutants)} mutants killed", flush=True)
                failed |= killed != len(mutants)
            except (OSError, RuntimeError, subprocess.SubprocessError) as exc:
                print(f"rs/{backend}: {exc}", file=sys.stderr, flush=True)
                failed = True
        return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, RuntimeError, subprocess.SubprocessError) as exc:
        sys.exit(str(exc))
