"""Run the LMAP-HI cases, mutants and performance cells."""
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
HAND = HERE / "hand/filetarget.rs"
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
COMMIT = "6e7cbdaa"
SOURCES = ("src/renderer/file-library.ts", "src/shared/file-types.ts")
FLAGS = (False, True)
EXTS = """
png jpg jpeg gif webp svg bmp ico heic avif tiff tif jfif mp4 mov webm mkv avi m4v ogv
mp3 wav m4a ogg flac aac opus oga weba md txt pdf docx doc csv xlsx xls rtf odt ppt pptx
js ts jsx tsx py go rs rb java c cpp h hpp sh zsh bash json yaml yml toml html css scss sql xml php swift kt dart lua
""".split()
MUTANTS = (
    ("zero-is-positive", "if attach_counts[i] > 0 ||", "if attach_counts[i] >= 0 ||"),
    ("drop-separator", 's = string_push_str(move s, "\\n");\n  s = string_push_str(move s, turn_id);',
     's = string_push_str(move s, turn_id);'),
    ("attachment-before-generated", """  if via == 4 { return 0; }
  if via == 1 { return 1; }
  if via == 2 { return 2; }
  if via == 3 { return 3; }
  if is_attachment {
    if is_reference { return 4; }
    return 5;
  }""", """  if is_attachment {
    if is_reference { return 4; }
    return 5;
  }
  if via == 4 { return 0; }
  if via == 1 { return 1; }
  if via == 2 { return 2; }
  if via == 3 { return 3; }"""),
    ("result-before-generated", "  if via == 4 && has_turn_id { return 0; }\n  if is_result && has_turn_id { return 1; }",
     "  if is_result && has_turn_id { return 1; }\n  if via == 4 && has_turn_id { return 0; }"),
    ("drop-pdf", 'return string_eq(ext, "pdf");', "return false;"),
)


def fixtures(seed, trials):
    yield "files", None
    yield "files", []
    for counts in product((None, 0, 1, 3), repeat=2):
        yield "files", [counts]
        yield "files", [(0, None)] * 32 + [counts]
        yield "files", [counts] + [(0, None)] * 32

    for key, turn, attachment in product((None, "", "stable"), repeat=3):
        yield "key", key, "세션", turn, "attachment", attachment, "/회의\n😀"
    yield "key", None, "", None, "", None, ""
    yield "key", None, "x" * 4096, "", "result", None, "한" * 4096

    for note, denied, translated in product((None, "", "missing"), FLAGS, FLAGS):
        yield "broken", note, denied, translated
    for via, change, result, reference, changed, unused, loose, steer, turn in product(
            range(5), range(3), FLAGS, FLAGS, FLAGS, FLAGS, FLAGS, (None, "", "m-1"), (None, "", "t-1")):
        attachment = "a-1" if steer else None
        prompt = "Open this file" if turn else None
        yield "item", via, change, result, reference, changed, unused, loose, steer, turn, attachment, prompt

    names = ["", ".", "README", "report.", "회의", "회의.KT", "x.MKV", "x.__proto__",
             "x.constructor", "x.toString", "x.한", "x..zip", "x.PDF "]
    for ext in EXTS:
        names.extend((ext, "." + ext, "회의.v2." + ext.upper(), "x." + ext.capitalize()))
    for name in names:
        yield "types", name
        for available, loose in product(FLAGS, repeat=2):
            yield "thumb", name, available, loose

    rng = random.Random(seed)
    words = ("", "한", "K", "😀", "é", "x", "\\", "/", "\n", "\0")

    def word():
        return "".join(rng.choices(words, k=rng.randrange(12)))

    for _ in range(trials):
        n = rng.randrange(40)
        counts = [(rng.choice((None, 0)), rng.choice((None, 0))) for _ in range(n)]
        if n and rng.choice(FLAGS):
            i = rng.randrange(n)
            counts[i] = rng.choice(((rng.randrange(1, 20), 0), (0, rng.randrange(1, 20))))
        yield "files", counts
        yield "key", rng.choice((None, word())), word(), rng.choice((None, word())), rng.choice(
            ("attachment", "result")), rng.choice((None, word())), word()
        yield "thumb", rng.choice((rng.choice(names), word() + "." + rng.choice(EXTS))), rng.choice(FLAGS), rng.choice(FLAGS)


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
                   else run(["git", "-C", LAIR, "show", f"{COMMIT}:{source}"]))
        if source == SOURCES[0]:
            content = "\n" * 269 + "\n".join(content.splitlines()[269:355]) + "\n"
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
    print(f"structure: {len(pruv)} functions in the same order", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, help=f"source tree at {COMMIT}")
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("--hand-only", action="store_true")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=2500, help="random cases per operation")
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
                                harness.replace("@OUTIMPL@", glue), "filetarget",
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
