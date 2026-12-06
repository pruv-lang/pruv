"""Check syncowner against Lair and optionally run the performance smoke cells."""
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
HAND = HERE / "hand/syncowner.rs"
MANIFEST = HERE / "pruv.json"
LAIR = Path("/Users/spica4345/Projects/lair")
COMMIT = "ec8f9b03"
SOURCES = ("src/backend/sync-owner.ts",)
Q_MUTANTS = (
    ("home-later-wins-ties", "path_lens[i] > best_len", "path_lens[i] >= best_len"),
    ("home-shortest", "path_lens[i] > best_len", "path_lens[i] < best_len"),
    ("home-ignores-within", "if within_flags[i] != 0 && (best < 0 || path_lens[i] > best_len) {", "if (best < 0 || path_lens[i] > best_len) {"),
    ("home-index-zero-none", "if within_flags[i] != 0 && (best < 0 ||", "if within_flags[i] != 0 && (best <= 0 ||"),
    ("home-first-only", "(best < 0 || path_lens[i] > best_len)", "(best < 0)"),
    ("stamp-temporary-stamped", "if temporary || terminal {", "if terminal {"),
    ("stamp-terminal-stamped", "if temporary || terminal {", "if temporary {"),
    ("stamp-previous-skipped", "if has_sync && !owner_is_device && !owner_is_previous {", "if has_sync && !owner_is_device {"),
    ("stamp-foreign-stamped", "if has_sync && !owner_is_device && !owner_is_previous {", "if has_sync && !owner_is_device && !owner_is_previous && false {"),
    ("stamp-rename-skipped", "if has_sync && owner_is_device && name_same {", "if has_sync && owner_is_device {"),
    ("stamp-same-name-stamped", "if has_sync && owner_is_device && name_same {", "if has_sync && owner_is_device && name_same && false {"),
    ("stamp-nosync-skipped", "if has_sync && !owner_is_device && !owner_is_previous {", "if !has_sync || !owner_is_device && !owner_is_previous {"),
    ("batch-drops-last", "while k < n\n    invariant k <= n && n == len(temporary) && len(terminal)", "while k + 1 < n\n    invariant k <= n && n == len(temporary) && len(terminal)"),
    ("batch-swaps-flags", "terminal[k] != 0, has_sync[k] != 0, owner_is_device[k] != 0, owner_is_previous[k] != 0, name_same[k] != 0));\n    k = k + 1;", "terminal[k] != 0, has_sync[k] != 0, owner_is_previous[k] != 0, owner_is_device[k] != 0, name_same[k] != 0));\n    k = k + 1;"),
    ("batch-inverted", "out = vec_push::<i64>(move out, stamp_verdict(", "out = vec_push::<i64>(move out, 1 - stamp_verdict("),
)

OUTIMPL = "impl Ints for sol::pruv_owned::PruvOwned<i64> { fn ints(&self) -> &[i64] { self.as_slice() } }"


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
