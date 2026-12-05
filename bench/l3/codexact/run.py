"""Run the pinned Lair oracle, Pruv mutants and local timing samples."""
import argparse
from collections import Counter
import difflib
import importlib.util
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE / "root.pruv"
HAND = HERE / "hand/codexact.rs"
LAIR = Path("/Users/spica4345/Projects/lair")
PIN = "50cca85c"
SOURCE = "src/backend/codex-activity.ts"
CELLS = ("agent_next", "title_cut_range", "web_kind")
MUTANTS = (
    ("closed-sets-completion", "flags = 16;\n            }", "flags = 0;\n            }"),
    ("last-query-source", "if len(first) > 0 { return 3; }", "if len(first) > 0 { return 0; }"),
    ("bold-line-terminator", "if s[i] == 13 { return false; }", "if s[i] == 10 { return false; }"),
)


def checked(args):
    result = subprocess.run(list(map(str, args)), capture_output=True, text=True, timeout=180)
    if result.returncode != 0:
        raise RuntimeError((result.stdout + result.stderr)[-7000:])
    return result.stdout


def normalize_hand(text):
    text = re.sub(r"    pub (\w+:)", r"    \1", text)
    text = text.replace("&Vec<String>", "Vec<String>").replace("&str", "str")
    text = re.sub(r"&\[(i64|bool)\]", r"[\1]", text)
    text = re.sub(r"&(\w+)\[([\w.]+) as usize\.\.([\w.]+) as usize\]", r"subview(\1, \2, \3)", text)
    text = text.replace(".as_bytes()", "")
    text = re.sub(r"\[\(([^)]+)\) as usize\](?: as i64)?", r"[\1]", text)
    text = re.sub(r"\[([\w.]+) as usize\](?: as i64)?", r"[\1]", text)
    text = re.sub(r"(\w+)\.len\(\) as i64", r"len(\1)", text)
    text = re.sub(r"(\w+)\.is_char_boundary\(([\w.]+) as usize\)", r"is_char_boundary(\1, \2)", text)
    text = re.sub(r"let (\w+): str = &(\w+)\[i\];", r"let \1: ref str = vec_get::<String>(\2, i);", text)
    text = re.sub(r'(\w+) == ("[^"]*")', r"string_eq(\1, \2)", text)
    text = text.replace("Span { start, end, cut }", "Span { start: start, end: end, cut: cut }")
    text = text.replace("String::new()", "string_new()").replace("return out;", "return move out;")
    text = re.sub(r"out.push_str\(([^;]+)\);", r"out = string_push_str(move out, \1);", text)
    return text.replace("trimmed(&out)", "trimmed(out)")


def check_structure():
    actual = re.sub(r"^\s*(?:requires|ensures|invariant|decreases) [^\n]*\n", "", ROOT.read_text(), flags=re.M)
    actual = actual.replace(" ! alloc", "")
    expected = normalize_hand(HAND.read_text())
    if actual.split() != expected.split():
        diff = difflib.unified_diff(expected.split(), actual.split(), fromfile="hand", tofile="Pruv")
        raise RuntimeError("Structure mismatch\n" + "\n".join(diff))
    print("structure: 0 differences", flush=True)


def load_tools(work):
    spec = importlib.util.spec_from_file_location("l3_common", HERE.parent / "supervisor/common.py")
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    bundled = HERE.parents[2] / "pruvc-rs/target/release/pruvc"
    installed = Path("/Users/spica4345/Projects/pruv/pruvc-rs/target/release/pruvc")
    if not bundled.exists() and installed.exists():
        os.environ.setdefault("PRUVC_RS", str(installed))
    mac_clang = Path("/opt/homebrew/opt/llvm/bin/clang")
    if mac_clang.exists():
        os.environ.setdefault("PRUV_CLANG", str(mac_clang))
    return common.configure(work)[0]


def lane(toolchain, work, root, backend):
    work.mkdir(parents=True, exist_ok=True)
    compile_result = toolchain.compile_pruv(
        "rs", str(root), str(work), backend,
        ("--manifest", str(root.with_name("pruv.json"))), wall=180)
    if compile_result["rc"]:
        errors = compile_result["errors"] or compile_result["stderr"]
        return None, errors
    harness = (HERE / "harness.rs").read_text().replace("@HAND@", str(HAND))
    main = work / "main.rs"
    main.write_text(harness.replace("@SOL@", compile_result["rs"]))
    runner = work / "runner"
    flags = []
    if backend == "llvm":
        flags, error = toolchain.build_llvm_objects(compile_result["ll"], "codexact", str(work))
        if error:
            raise RuntimeError(error)
        flags += ["--cfg", "llvm"]
    checked([toolchain.RUSTC, "-O", "--edition", "2021", main, "-o", runner, *flags])
    return runner, None


def compare(runner, wire, fixtures, mutant=False):
    got = checked([runner, "cases", wire]).splitlines()
    if len(got) != len(fixtures):
        raise RuntimeError(f"received {len(got)} answers for {len(fixtures)} fixtures")
    differences = []
    for index, ((inputs, expected, kd), actual) in enumerate(zip(fixtures, got), 1):
        hand, pruv = actual.split("\t")
        if pruv != expected or not mutant and hand != expected:
            differences.append((index, inputs[:110], kd, expected[:110], hand[:110], pruv[:110]))
    return differences


def test_mutants(toolchain, work, backend, wire, fixtures):
    failed = False
    original = ROOT.read_text()
    for name, before, after in MUTANTS:
        if original.count(before) != 1:
            raise RuntimeError(f"nonunique or missing mutant anchor: {name}")
        folder = work / f"{backend}-{name}"
        folder.mkdir()
        root = folder / "root.pruv"
        root.write_text(original.replace(before, after))
        shutil.copyfile(HERE / "pruv.json", folder / "pruv.json")
        runner, errors = lane(toolchain, folder, root, backend)
        if errors:
            killed = isinstance(errors, list) and all(e.get("stage") == "verify" for e in errors)
            detail = ", ".join(e["code"] for e in errors) if killed else str(errors)
        else:
            count = len(compare(runner, wire, fixtures, mutant=True))
            killed = count > 0
            detail = f"{count} differing cases"
        print(f"rs/{backend} mutant {name}: {'killed' if killed else 'survived or failed to build'} ({detail})", flush=True)
        failed |= not killed
    return failed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("--rounds", type=int, default=3)
    parser.add_argument("--cells", default=",".join(CELLS))
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=500)
    args = parser.parse_args()
    cells = args.cells.split(",") if args.cells != "M" else CELLS
    if args.rounds < 1 or args.random < 0 or set(cells) - set(CELLS):
        parser.error("expected positive rounds, nonnegative random count and M or named cells")

    check_structure()
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as scratch:
        work = Path(scratch)
        toolchain = load_tools(work)
        fixtures = []
        wire = work / "cases.txt"
        if args.only != "perf":
            if args.lair_copy:
                source = args.lair_copy / SOURCE
            else:
                source = work / SOURCE
                source.parent.mkdir(parents=True)
                result = subprocess.run(["git", "-C", LAIR, "show", f"{PIN}:{SOURCE}"],
                                        capture_output=True, check=True, timeout=30)
                source.write_bytes(result.stdout)
            checked(["node", HERE / "judge.mjs", source, wire, args.seed, args.random])
            fixtures = [line.split("\t") for line in wire.read_text().splitlines()]
            kd = Counter(row[2] for row in fixtures if row[2] != "-")
            print(f"Node judge {PIN}: {len(fixtures)} cases, seed {args.seed}, {dict(kd)}", flush=True)

        failed = False
        for backend in ("rust", "llvm"):
            try:
                if args.only != "mutants":
                    runner, errors = lane(toolchain, work / backend, ROOT, backend)
                    if errors:
                        raise RuntimeError(str(errors))
                if args.only in (None, "cases"):
                    differences = compare(runner, wire, fixtures)
                    print(f"rs/{backend}: {len(fixtures)} cases, {len(differences)} unexplained differences", flush=True)
                    for difference in differences[:8]:
                        print(" ", difference)
                    failed |= bool(differences)
                if args.only in (None, "mutants"):
                    failed |= test_mutants(toolchain, work, backend, wire, fixtures)
                if args.only in (None, "perf"):
                    for cell in cells:
                        hand, pruv = map(int, checked([runner, "perf", args.rounds, cell]).split())
                        print(f"rs/{backend} {cell} smoke, loaded: {pruv / hand:.3f}x ({hand} ns hand, {pruv} ns Pruv)", flush=True)
            except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
                print(f"rs/{backend}: {error}", file=sys.stderr, flush=True)
                failed = True
        return int(failed)


if __name__ == "__main__":
    sys.exit(main())
