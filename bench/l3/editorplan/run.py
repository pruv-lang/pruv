"""Check editorplan against Lair and optionally run the performance smoke cells."""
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
HAND = HERE / "hand/editorplan.rs"
MANIFEST = HERE / "pruv.json"
LAIR = Path("/Users/spica4345/Projects/lair")
COMMIT = "33d3e35c"
SOURCES = ("src/desktop/editors.ts",)
Q_MUTANTS = (
    ("kind-choose-misspelled", 'string_eq(id, "choose")', 'string_eq(id, "chose")'),
    ("kind-default-misspelled", 'string_eq(id, "default")', 'string_eq(id, "defaults")'),
    ("kind-reveal-misspelled", 'string_eq(id, "reveal")', 'string_eq(id, "reveal ")'),
    ("route-not-found-ignored", "if !found {\n    return 5;", "if !found && false {\n    return 5;"),
    ("route-line-zero-ok", "let at: bool = line_given && line_value > 0;", "let at: bool = line_given && line_value >= 0;"),
    ("route-line-given-ignored", "let at: bool = line_given && line_value > 0;", "let at: bool = line_value > 0;"),
    ("route-jetbrains-without-app", "if style == 2 && has_app {", "if style == 2 {"),
    ("route-goto-colon-swapped", "if style == 0 {\n        return 8;", "if style == 1 {\n        return 8;"),
    ("route-app-only-dropped", "if has_app {\n    return 7;\n  }\n  return 0;", "if has_app && false {\n    return 7;\n  }\n  return 0;"),
    ("argv-na-flag", 'string_from("-na")', 'string_from("-a")'),
    ("argv-line-flag", 'string_from("--line")', 'string_from("-l")'),
    ("argv-args-flag", 'string_from("--args")', 'string_from("--arg")'),
    ("argv-goto-flag-missing", 'out = vec_push::<String>(move out, string_from("-g"));', "out = move out;"),
    ("argv-target-colon", "string_push_char(move target, 58)", "string_push_char(move target, 59)"),
    ("argv-target-line-zero", "target = string_push_int(move target, line_value);", "target = string_push_int(move target, 0);"),
    ("argv-bare-uses-app", "} else if route == 10 {\n    out = vec_push::<String>(move out, string_from(abs));", "} else if route == 10 {\n    out = vec_push::<String>(move out, string_from(app));"),
    ("line-flag-cli-only", "if style == 2 || cli_exists {", "if cli_exists {"),
    ("jb-prefix", 'string_push_str(move out, "jetbrains-")', 'string_push_str(move out, "jetbrain-")'),
    ("jb-fold-offset", "string_push_char(move out, c + 32)", "string_push_char(move out, c + 33)"),
    ("jb-upper-range", "if c >= 65 && c <= 90 && a == 1 {", "if c >= 65 && c <= 91 && a == 1 {"),
    ("jb-each-space-dash", "while j < n && is_space(s[j]) && ascii_end(s, j) == 1", "while false && j < n && is_space(s[j]) && ascii_end(s, j) == 1"),
    ("jb-tail-dropped", "subview(name, run, n)", "subview(name, n, n)"),
    ("jb-dash-char", "string_push_char(move out, 45)", "string_push_char(move out, 95)"),
    ("first-takes-zero", "if flags[i] != 0 {", "if flags[i] == 0 {"),
    ("first-off-by-one", "return i64(i);", "return i64(i) + 1;"),
    ("first-none-zero", "return 0 - 1;\n}", "return 0;\n}"),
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
