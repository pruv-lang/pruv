"""Run the Lair oracle at LAIR_COMMIT, the Pruv mutants and local timing samples."""
import argparse
from collections import Counter
import difflib
import hashlib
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
LAIR = Path(os.environ.get("LAIR_REPO", Path.home() / "Projects/lair"))
LAIR_COMMIT = "a7f495457"
SOURCE = "src/backend/codex-activity.ts"
SHARED = "src/shared/session-run.ts"
# (path, first line, last line, sha256 of those lines joined by "\n"): the whole judged module, its host-return line
# (the judge adds an inspection call before it) and ACTIVITY_READ_PATHS_MAX.
RANGES = [
    (SOURCE, 1, 646, "e12b45d3e4583a9b3fd5abd81f5a59059851877fe625072c20e592d5220f2251"),
    (SOURCE, 645, 645, "e2b4dd2261f598e90be34ed57cdafd5870f80f44d2f885c57edd8dd4c502a197"),
    (SHARED, 139, 139, "2867f6c689a8c82d02e4bb660ba85cd3f3d5b43ff9a2e4717c1df285189d406a"),
]
CELLS = ("agent_next", "title_cut_range", "web_kind", "read_paths", "command_action")
MUTANTS = (
    ("closed-sets-completion", "state = ActivityState::Closed;\n                    completed_at = true;",
     "state = ActivityState::Closed;\n                    completed_at = false;"),
    ("last-query-source", "if len(first) > 0 { return Some(QuerySource::FirstQuery); }", "if len(first) > 0 { return None; }"),
    ("bold-line-terminator", "if s[i] == 13 { return false; }", "if s[i] == 10 { return false; }"),
    ("read-paths-max-21", "{ return 20; }", "{ return 21; }"),
    ("search-keeps-read-paths", "if action != CommandAction::Read { return move out; }",
     "if action == CommandAction::List { return move out; }"),
    ("duplicate-paths-kept", "if string_eq(other, path) { return true; }", "if string_eq(other, path) { return false; }"),
    ("empty-path-kept", "if len(path) > 0 && !path_seen", "if !path_seen"),
    ("other-kinds-equal", "return string_eq(x, y);", "return true;"),
    ("completed-resets", "drop_error = next == ActivityState::Completed;",
     "drop_error = next == ActivityState::Completed;\n                reset = next == ActivityState::Completed;"),
    ("declined-dropped", 'if string_eq(status, "declined") { return Some(ActivityState::Declined); }',
     'if string_eq(status, "declined") { return None; }'),
)


def checked(args):
    result = subprocess.run(list(map(str, args)), capture_output=True, text=True, timeout=180)
    if result.returncode != 0:
        raise RuntimeError((result.stdout + result.stderr)[-7000:])
    return result.stdout


def normalize_hand(text):
    """Hand Rust spelled as Pruv spells it; anything left over is a structure difference."""
    text = re.sub(r"(?m)^\s*(?://|#!?\[)[^\n]*\n", "", text)
    text = re.sub(r"(?m)^(    )pub (\w+:)", r"\1\2", text)
    text = re.sub(r"let (\w+): &str = &(\w+)\[(\w+)\];", r"let \1: ref str = vec_get::<String>(\2, i64(\3));", text)
    text = re.sub(r"let (\w+): &(\w+Part) = &(\w+)\[0\];", r"let \1: ref \2 = vec_get::<\2>(\3, 0);", text)
    text = re.sub(r"let (\w+): &(\w+Part) = &(\w+)\[(\w+)\];", r"let \1: ref \2 = vec_get::<\2>(\3, i64(\4));", text)
    text = re.sub(r"let (\w+): &str = &(\w+)\.(\w+);", r"let \1: ref str = \2.\3;", text)
    text = text.replace("let j: usize = kept[k];", "let j: usize = vec_get::<usize>(kept, i64(k));")
    text = re.sub(r"(\w+): &(CommandPart)\b", r"\1: ref \2", text)
    text = re.sub(r"&Vec<(\w+)>", r"Vec<\1>", text)
    text = text.replace("&str", "str").replace("match &", "match ")
    text = text.replace("return x == y;", "return string_eq(x, y);").replace("other == path", "string_eq(other, path)")
    text = text.replace("path_seen(parts, &out, path)", "path_seen(parts, out, path)")
    text = re.sub(r"&(\w+)\[([\w.]+)\.\.([\w.]+)\]", r"subview(\1, i64(\2), i64(\3))", text)
    text = text.replace(".as_bytes()", "")
    text = re.sub(r"(\w+)\.len\(\)", r"len(\1)", text)
    text = re.sub(r"(\w+)\.is_char_boundary\(([\w.]+)\)", r"is_char_boundary(\1, i64(\2))", text)
    text = re.sub(r'(\w+) == ("[^"]*")', r"string_eq(\1, \2)", text)
    text = re.sub(r"(Span|AgentStep) \{ (\w+(?:, \w+)+) \}",
                  lambda m: m[1] + " { " + ", ".join(f"{n}: {n}" for n in m[2].split(", ")) + " }", text)
    text = text.replace("String::new()", "string_new()").replace("Vec::new()", "vec_new::<usize>()")
    text = text.replace("return out;", "return move out;")
    text = re.sub(r"out\.push_str\(([^;]+)\);", r"out = string_push_str(move out, \1);", text)
    text = re.sub(r"out\.push\(([^;]+?)\);", r"out = vec_push::<usize>(move out, \1);", text)
    return text.replace("trimmed(&out)", "trimmed(out)")


def check_structure():
    """Whole text (every fn and type, in order) after the spelling rules, then per fn the loop / allocation counts."""
    root = re.sub(r"(?m)^\s*//[^\n]*\n", "", ROOT.read_text())
    hand = re.sub(r"(?m)^\s*//[^\n]*\n", "", HAND.read_text())
    actual = re.sub(r"(?m)^\s*(?:requires|ensures|invariant|decreases) [^\n]*\n", "", root).replace(" ! alloc", "")
    # a loop head and its brace are on separate lines in Pruv only because the invariants sit between them
    expected = normalize_hand(hand)
    if actual.split() != expected.split():
        diff = difflib.unified_diff(expected.split(), actual.split(), fromfile="hand", tofile="Pruv", lineterm="")
        raise RuntimeError("Structure mismatch\n" + "\n".join(list(diff)[:80]))

    names = r"(?m)^(?:pub )?fn (\w+)"
    types = r"(?m)^(?:pub )?(struct|enum) (\w+)"
    fns, kinds = re.findall(names, hand), re.findall(types, hand)
    if fns != re.findall(names, root) or kinds != re.findall(types, root):
        raise RuntimeError("Structure mismatch: fn or type list")

    def counts(source, name, allocations):
        start = re.search(rf"(?m)^(?:pub )?fn {name}\b", source).start()
        following = re.search(r"(?m)^(?:pub )?(?:fn|struct|enum) ", source[start + 4:])
        body = source[start:start + 4 + following.start() if following else len(source)]
        return len(re.findall(r"(?m)^\s*while ", body)), len(re.findall(allocations, body))

    for name in fns:
        left = counts(hand, name, r"String::new\(|Vec::new\(|\.push\(|\.push_str\(")
        right = counts(root, name, r"string_new\(|vec_new::|vec_push::|string_push_str\(")
        if left != right:
            raise RuntimeError(f"Structure mismatch in {name}: hand loops/allocs {left}, Pruv {right}")
    print(f"structure: 0 differences ({len(fns)} fns, {len(kinds)} types)", flush=True)


def lair_sources(work, lair_copy):
    """The judged files, every range checked by line number and sha256."""
    texts = {}
    for path in (SOURCE, SHARED):
        if lair_copy:
            texts[path] = (lair_copy / path).read_bytes()
        else:
            archive = subprocess.check_output(["git", "-C", LAIR, "archive", LAIR_COMMIT, path], timeout=30)
            texts[path] = subprocess.check_output(["tar", "-xOf", "-", path], input=archive)
        texts[path] = texts[path].decode().replace("\r\n", "\n")
    cuts = []
    for path, first, last, digest in RANGES:
        cut = "\n".join(texts[path].split("\n")[first - 1:last])
        if hashlib.sha256(cut.encode()).hexdigest() != digest:
            raise RuntimeError(f"pinned Lair source mismatch: {path}:{first}-{last}")
        cuts.append(cut)
    source = work / "codex-activity.ts"
    source.write_bytes(texts[SOURCE].encode())
    limit = work / "read-paths-max.ts"
    limit.write_bytes((cuts[2] + "\n").encode())
    print(f"source: {len(RANGES)} ranges match {LAIR_COMMIT} (number, sha256)", flush=True)
    return source, limit, RANGES[1][1]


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


def memory(runner, cell, lane_name):
    """allocations and peak heap of one pass, and the max RSS (KB) of that process"""
    process = subprocess.Popen([str(runner), "mem", cell, lane_name], stdout=subprocess.PIPE, text=True)
    output = process.stdout.read()
    _, status, usage = os.wait4(process.pid, 0)
    process.returncode = os.waitstatus_to_exitcode(status)
    if process.returncode:
        raise RuntimeError(f"mem {cell} {lane_name} failed")
    allocs, peak = map(int, output.split())
    return allocs, peak, usage.ru_maxrss // 1024 if sys.platform == "darwin" else usage.ru_maxrss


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
            source, limit, hook = lair_sources(work, args.lair_copy)
            output = checked(["node", HERE / "judge.mjs", source, limit, hook, wire, args.seed, args.random])
            fixtures = [line.split("\t") for line in wire.read_text().splitlines()]
            kd = Counter(row[2] for row in fixtures if row[2] != "-")
            print(f"Node judge {LAIR_COMMIT}: {len(fixtures)} cases ({output.strip()}), seed {args.seed}, {dict(kd)}", flush=True)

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
                        (ha, hp, hr), (pa, pp, pr) = memory(runner, cell, "hand"), memory(runner, cell, "pruv")
                        print(f"rs/{backend} {cell} smoke: {pruv / hand:.3f}x ({hand} ns hand, {pruv} ns Pruv); "
                              f"allocs {pa}/{ha}, peak heap {pp}/{hp}, max RSS KB {pr}/{hr} (Pruv/hand)", flush=True)
            except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
                print(f"rs/{backend}: {error}", file=sys.stderr, flush=True)
                failed = True
        return int(failed)


if __name__ == "__main__":
    if sys.argv[1:3] == ['--only', 'streams']:
        sys.exit(subprocess.call([sys.executable, HERE/'streams.py', *sys.argv[3:]]))
    sys.exit(main())
