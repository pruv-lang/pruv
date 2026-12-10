"""Run the LMAP-HL cases, mutants and performance cells."""
import argparse
import importlib.util
from itertools import product
import json
import os
from pathlib import Path
import random
import re
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE / "root.pruv"
HAND = HERE / "hand/matfilter.rs"
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
COMMIT = "6e7cbdaa"
SOURCES = ("src/renderer/work-materials.ts", "src/shared/file-types.ts")
FLAGS = (False, True)
EXTS = """
png jpg jpeg gif webp svg bmp ico heic avif tiff tif jfif mp4 mov webm mkv avi m4v ogv
mp3 wav m4a ogg flac aac opus oga weba md txt pdf docx doc csv xlsx xls rtf odt ppt pptx
js ts jsx tsx py go rs rb java c cpp h hpp sh zsh bash json yaml yml toml html css scss sql xml php swift kt dart lua
""".split()
MUTANTS = (
    ("base-hides-broken", "source: 0, kind: 0, hide_broken: false", "source: 0, kind: 0, hide_broken: true"),
    ("image-search-source", "if kind == 3 { file_kind = 3; }", "if kind == 3 { source = 3; }"),
    ("image-kind-inverted", 'return string_eq(file_kind(name), "image");', 'return !string_eq(file_kind(name), "image");'),
    ("ignore-kind-in-filtering", "return trim_start(query) < len(query) || kind != 0;", "return trim_start(query) < len(query);"),
    ("skip-trailing-trim", "let hi: i64 = trim_end(query, lo);", "let hi: i64 = len(query);"),
    ("skip-local-name-match", "found_current || matches_file_name(vec_get::<String>(names, i), query)", "true"),
    ("recheck-server-name", "found_current || matches_file_name", "matches_file_name"),
    ("pending-as-queue", "if via_code == 1 { return 0; }", "if via_code == 1 { return 1; }"),
    ("inactive-placeholder", "!filtering && !has_group && last_active;", "!filtering && !has_group;"),
    ("omit-last-fields", "!filtering && (has_group || last_active);", "!filtering && has_group;"),
    ("hide-first-empty", "return position == 0 || item_count > 0;", "return item_count > 0;"),
    ("ignore-explicit-missing", "if !available || problem_in == 2 {", "if !available {"),
    ("reject-svg", '!string_eq(file_ext(name), "svg")', 'true'),
    ("reject-at-size-limit", "size > 20 * 1024 * 1024", "size >= 20 * 1024 * 1024"),
    ("preserve-backslash", 'out = string_push_str(move out, "/");', 'out = string_push_str(move out, "\\\\");'),
    ("accept-prefix-without-boundary", "|| !separator(path[base]) || !has_prefix", "|| !has_prefix"),
    ("generated-version", "return item_kind == 1 && !via_generated &&", "return item_kind == 1 &&"),
    ("version-key-delimiter", 'out = string_push_str(move out, rel);\n  out = string_push_str(move out, "\\n");',
     'out = string_push_str(move out, rel);\n  out = string_push_str(move out, "/");'),
)


def fixtures(seed, trials):
    names = ["", ".", "PNG", "x.SVG", "x.jpg", "x.pdf", "x.__proto__", "x.constructor",
             "x.KT", "x.é", "한😺.png", "FOO", "foo bar", "É.pdf", "e\u0301.pdf", "Ａ.png"]
    queries = ["", " ", "\t\r\n\v\f", "\x1c", " foo ", "foo", "é", "e\u0301", "É", "K", "\u00a0", "\ufefffoo\u2028"]
    for kind, query in product(range(4), queries):
        yield "filter", query, kind
        base = [(name, i % 2) for i, name in enumerate(names)]
        found = [("unrelated.png", 0), ("different.pdf", 1), ("foo bar", 1)]
        for mode in range(3):
            yield "visible", query, kind, mode, base, found
            yield "visible", query, kind, mode, [], []
    for name in names + ["자료." + ext.upper() for ext in EXTS]:
        yield "types", name
        for kind, item_kind in product(range(4), range(2)):
            yield "kind", kind, item_kind, name
    for via, file_mode in product(range(4), FLAGS):
        yield "bucket", via, file_mode
    for bits in product(FLAGS, repeat=4):
        yield "last", *bits
    for pos, count in product(range(3), (0, 1, 100)):
        yield "shown", pos, count
    limit = 20 * 1024 * 1024
    for code, available, note, kind, has_status, active, name, size in product(
            range(3), FLAGS, (None, "", "denied"), range(2), FLAGS, FLAGS,
            ("x.PNG", "x.SVG", "x.pdf"), (None, limit - 1, limit, limit + 1)):
        yield "problem", code, available, note, kind, has_status, active, name, size
    for kind, generated, turn, available, change in product(
            range(2), FLAGS, (None, "", "turn-1"), FLAGS, range(3)):
        yield "version", kind, generated, turn, available, change
    for root, path in [
            ("", "/a"), ("/", "/a"), ("/\\//", "/a"), ("/r", "/r"), ("/r", "/r/"),
            ("/r", "/r2/a"), ("/r", "/s/a"), ("/r", "/r/a//b"),
            ("/r\\/", "/r\\a\\b"), ("/R", "/r/a"), ("C:\\작업\\", "C:\\작업\\한\\😺"),
            ("/r", "/r/../a"), ("/r", "/r/\0\\x"), ("/r\n", "/r\n/a")]:
        yield "relative", root, path
    yield "version_key", "", "", ""
    yield "version_key", "/r", "a/b", "t"
    yield "version_key", "/r\n", "é", "😺\0"

    rng = random.Random(seed)
    alphabet = ("a", "A", "z", " ", "\t", "\u00a0", "한", "😺", "é", "e\u0301", "/", "\\", "\n", "\0")

    def word():
        return "".join(rng.choices(alphabet, k=rng.randrange(10)))

    for _ in range(trials):
        root, rel, turn_id = word(), word(), word()
        sep = rng.choice(("/", "\\"))
        yield "relative", root + sep * rng.randrange(4), rng.choice((root + sep + rel, word()))
        yield "version_key", root, rel, turn_id
        query = rng.choice(queries + [word()])
        kind = rng.randrange(4)
        yield "filter", query, kind
        base = [(rng.choice(names + [word()]), rng.randrange(2)) for _ in range(rng.randrange(12))]
        found = [(word() + ".png", rng.randrange(2)) for _ in range(rng.randrange(6))]
        yield "visible", query, kind, rng.randrange(3), base, found

def run(command):
    result = subprocess.run(list(map(str, command)), capture_output=True, text=True, encoding="utf-8", timeout=600)
    if result.returncode:
        raise RuntimeError(f"{command}: exit {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result.stdout


def prepare(work, args):
    lair = work / "lair"
    for source in SOURCES:
        target = lair / source
        target.parent.mkdir(parents=True, exist_ok=True)
        content = ((args.lair_copy / source).read_text(encoding="utf-8") if args.lair_copy
                   else run([os.getenv("GIT", "git"), "-C", LAIR, "show", f"{COMMIT}:{source}"]))
        target.write_text(content, encoding="utf-8")
    case_list = list(fixtures(args.seed, args.random))
    fixture = work / "cases.json"
    fixture.write_text(json.dumps(case_list), encoding="ascii")
    wire = work / "cases.txt"
    judge = [os.getenv("NODE", "node"), HERE / "judge.mjs", lair, fixture]
    run([*judge, "--wire", wire])
    return judge, wire, len(case_list)


def compare(exe, fixture, directory, label, lanes):
    judge, wire, count = fixture
    outputs = []
    for lane in lanes:
        output = directory / f"{lane}.jsonl"
        output.write_text(run([exe, lane, wire]), encoding="ascii")
        outputs.append(output)
    differences = []
    for lane, report in zip(lanes, json.loads(run([*judge, *outputs]))):
        differences.append(report["differences"])
        print(f"{label}/{lane}: {count} cases, {differences[-1]} unexplained, known {report['known']}", flush=True)
        for example in report["examples"]:
            print(json.dumps(example, ensure_ascii=False)[:650])
    return differences


def check_structure():
    pattern = re.compile(r"^(?:pub )?fn (\w+)", re.M)
    pruv, hand = (pattern.findall(file.read_text()) for file in (ROOT, HAND))
    if pruv != hand:
        raise RuntimeError(f"function order differs: {pruv} != {hand}")
    print(f"structure: {len(pruv)} functions in the same order, 0 differences", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, help=f"source tree at {COMMIT}")
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("--hand-only", action="store_true")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=700, help="seeded trials across operations")
    parser.add_argument("--rounds", type=int, default=11)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("--rounds must be positive and --random nonnegative")
    if args.hand_only and args.only != "cases":
        parser.error("--hand-only requires --only cases")

    check_structure()
    harness = (HERE / "harness.rs").read_text().replace("@HAND@", str(HAND))
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as temp:
        work = Path(temp)
        os.environ["TMPDIR"] = str(work)
        fixture = prepare(work, args) if args.only != "perf" else None
        if args.hand_only:
            main_rs = work / "main.rs"
            main_rs.write_text(harness.replace("@OUTIMPL@", ""))
            exe = work / "runner"
            rustc = os.getenv("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
            run([rustc, "--edition", "2021", "-O", "--cfg", "hand_only", main_rs, "-o", exe])
            return int(any(compare(exe, fixture, work, "hand-only", ("hand",))))

        spec = importlib.util.spec_from_file_location("l3_common", HERE.parent / "supervisor/common.py")
        common = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(common)
        compiler, compiler_run = common.configure(work)

        def build(backend, root, directory):
            glue = ("impl Text for pruv::pruv_owned::PruvText { fn bytes(&self) -> &[u8] { self.as_slice() } }"
                    if backend == "llvm" else "")
            return common.build(compiler, compiler_run, "rs", backend, root, directory,
                                harness.replace("@OUTIMPL@", glue), "matfilter",
                                ["--manifest", str(root.with_name("pruv.json"))])

        failed, clean = False, False
        for backend in ("rust",) if args.only == "mutants" else ("rust", "llvm"):
            directory = work / backend
            label = f"rs/{backend}"
            try:
                exe = build(backend, ROOT, directory)
                print(f"{label}: verified and built", flush=True)
                if fixture:
                    passed = not any(compare(exe, fixture, directory, label, ("hand", "pruv")))
                    failed |= not passed
                    if backend == "rust":
                        clean = passed
                if args.only in (None, "perf"):
                    print(run([exe, "perf", args.rounds]), end="")
            except RuntimeError as error:
                print(f"{label}: {error}", file=sys.stderr)
                failed = True

        if args.only in (None, "mutants"):
            if not clean:
                raise RuntimeError("mutants require a passing rs/rust baseline")
            root = ROOT.read_text()
            killed = 0
            for name, before, after in MUTANTS:
                if root.count(before) != 1:
                    raise RuntimeError(f"mutation anchor must be unique: {name}")
                directory = work / name
                directory.mkdir()
                mutant = directory / ROOT.name
                mutant.write_text(root.replace(before, after, 1))
                shutil.copyfile(HERE / "pruv.json", directory / "pruv.json")
                try:
                    exe = build("rust", mutant, directory)
                except RuntimeError as error:
                    if "'stage': 'verify'" in str(error) and "timeout" not in str(error).lower():
                        print(f"mutant {name}: killed by verifier")
                        killed += 1
                        continue
                    raise
                killed += int(compare(exe, fixture, directory, f"mutant {name}", ("pruv",))[0] > 0)
            print(f"mutants: {killed}/{len(MUTANTS)} killed")
            failed |= killed != len(MUTANTS)
        return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
