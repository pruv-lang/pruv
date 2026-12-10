#!/usr/bin/env python3
"""Compare the hand Rust and both Pruv backends with the Lair input readers at dc75b4738.

Judged Lair names: SHARES_INPUTS (src/backend/inputs/shares.ts), PANE_SETS_INPUTS, paneSetCopySchema
(src/backend/inputs/pane-sets.ts), TRANSFER_INPUTS (src/backend/inputs/transfer.ts); FILE_PATH_MAX, fits,
idSchema, plainObjectSchema (src/backend/inputs/common.ts); identifier (src/backend/requests/common.ts);
the text limits (src/backend/input-limits.ts, src/shared/input-limits.ts); ShareExpiryDays,
SHARE_DEFAULT_EXPIRY, SHARE_ID_PATTERN (src/shared/share-format.ts); PANE_SETS_MAX, PANE_SETS_IMPORT_MAX
(src/shared/pane-sets-policy.ts); idSchema, FOLDER_ENTRIES_MAX (src/backend/transfer/schema.ts).
"""

import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

# The shared build helper lives outside this bundle.
sys.dont_write_bytecode = True

HERE = Path(__file__).resolve().parent
LAIR = Path(os.environ.get("LAIR_REPO", Path.home() / "Projects/lair"))
LAIR_COMMIT = "dc75b4738"
# The judged lines: (piece name, path, first line, last line, sha256 of the lines joined by '\n').
RANGES = [
    ("shares", "src/backend/inputs/shares.ts", 9, 53,
     "272d368c1c15b22555d6f2e93a5a851f93db34f652b2623a65a445907e6aff5f"),
    ("panes", "src/backend/inputs/pane-sets.ts", 8, 49,
     "0b8f100952a6174f62eee0421b129e8631257799e6010bcb5420c856148d5b7b"),
    ("transfer", "src/backend/inputs/transfer.ts", 8, 33,
     "58a128b5eec0a9a531030a97d285a70b68cb7429c86a13b71a23f859250eeafb"),
    ("auditText", "src/backend/inputs/common.ts", 28, 28,
     "f188a4b3bbc1b0531dfe61afeb44aa469c8de74de41594957c57c5d0a7297db3"),
    ("fileCap", "src/backend/inputs/common.ts", 42, 42,
     "ef2908a64cecd41e14e120af095e4ada0d6551a448c8a3bd14944a6ba6356430"),
    ("fits", "src/backend/inputs/common.ts", 89, 92,
     "e983d3744e4774ce790f84b7372af080485bc699c2d4b9ed9c3152f3e57d2e28"),
    ("idSchema", "src/backend/inputs/common.ts", 94, 94,
     "747c1421c69404edb154fe82145e8701b4dd90a66d1f16093124b66ab940cb71"),
    ("plain", "src/backend/inputs/common.ts", 113, 113,
     "97137e3e640ba28bc29533a39cb83e554845e7f14db46e72ee693a6f06cdbaf3"),
    ("filePath", "src/backend/inputs/common.ts", 117, 117,
     "24e40821e32962c8742d384bf7ae9c301b5a1279103302e84ce9d5729603a145"),
    ("identifier", "src/backend/requests/common.ts", 71, 71,
     "183ae81f8d47c853975466302679e53398a8a480e5c5627408e88e64cdec1cc3"),
    ("auditLimit", "src/backend/input-limits.ts", 6, 6,
     "4b478f14096283759649e96a502a1dd5ac71aa3dc14e1d0342b8c39b176fa878"),
    ("pathLimit", "src/shared/input-limits.ts", 3, 3,
     "4a4279c547718ac4cd6fe7375454b117d9052046f69e963d313198c6b4a93085"),
    ("shareFormat", "src/shared/share-format.ts", 6, 21,
     "35044abb4ca78d2131d56716b9e465e23e637faffc1d46343107d1276d30ae50"),
    ("shareId", "src/shared/share-format.ts", 41, 41,
     "140c422a30a7de8e5858d0a5549fa7e0e7d6966a844d8f72f083cebb4ce8d553"),
    ("paneMax", "src/shared/pane-sets-policy.ts", 6, 6,
     "4a4a64bb16ab08924338c3c4a15acad491099beb26240a9027a15d793b4ae199"),
    ("paneImportMax", "src/shared/pane-sets-policy.ts", 8, 8,
     "675572ee9c22dea3e28b93ce23ccd046b79b0256c02dd21fd834f8892e92462b"),
    ("transferId", "src/backend/transfer/schema.ts", 13, 14,
     "b1c4de518a550109496974ca83f7c3db365dd2bfc802fca200577404ce0829d1"),
    ("folderEntries", "src/backend/transfer/schema.ts", 84, 84,
     "ab8653155ce9e186032e7afb070cb815dd101e3ba4060a3e3ae18ec5f888e733"),
]
SOURCES = tuple(dict.fromkeys(path for _, path, _, _, _ in RANGES))
# name -> (anchor, replacement); each anchor is unique in root.pruv
MUTANTS = {
    "share-turn-cap": ("return 100;", "return 101;"),
    "share-file-cap": ("files_len > files_max()", "files_len >= files_max()"),
    "share-expiry": ("if value == 30 {", "if value == 31 {"),
    "pane-import-cap": ("usize(len(records)) > pane_max()", "usize(len(records)) >= pane_max()"),
    "choice-append": ('if string_eq(s, "append") { return Some(Pick::Append); }', ""),
    "path-max": ("return 8192;", "return 8191;"),
    "selection_drop_last": ('if string_eq(s, "pane-sets") { return Some(Selection::PaneSets); }', ""),
    "side_swap": ('if string_eq(s, "in") { return Some(Side::In); }', 'if string_eq(s, "in") { return Some(Side::Out); }'),
    "copy_base_text_rejected": ("Base::Other => { return Err(CopyFail::Base); }\n                _ => {}",
                                "Base::Number => {}\n                _ => { return Err(CopyFail::Base); }"),
    "list_absent_as_array": ("ListShape::Array => {}\n        _ => { return Err(ListFail::Shape); }",
                             "ListShape::Array => {}\n        ListShape::Absent => {}\n        _ => { return Err(ListFail::Shape); }"),
    "audit_keep_inverted": ("return ascii_ok(s, 1, 120, true);", "return !ascii_ok(s, 1, 120, true);"),
}
CELLS = ("choices_m", "choices_l", "share_key", "share_turns", "panes_m", "tiny")


def run(command):
    proc = subprocess.run([str(arg) for arg in command], capture_output=True, text=True, timeout=600)
    if proc.returncode:
        raise RuntimeError(f"{command[0]}: exit {proc.returncode}\n{proc.stdout}\n{proc.stderr}")
    return proc.stdout


def copy_sources(tree):
    for source in SOURCES:
        target = tree / source
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(run(["git", "-C", LAIR, "show", f"{LAIR_COMMIT}:{source}"]), encoding="utf-8")


def cut_ranges(tree):
    pieces, count = {}, 0
    for name, path, first, last, digest in RANGES:
        text = "\n".join((tree / path).read_text(encoding="utf-8").split("\n")[first - 1:last])
        if hashlib.sha256(text.encode()).hexdigest() != digest:
            raise RuntimeError(f"{path} {first}-{last} is not the text of {LAIR_COMMIT}")
        pieces[name] = text
        count += last - first + 1
    print(f"source: {len(RANGES)} ranges, {count} lines match {LAIR_COMMIT} (number, sha256)", flush=True)
    return pieces


def shape(path):
    """types (name, variants with payload count / field names) and per fn the parameter names and the count of
    while / if / match / equality tests, in file order. Contract lines and comments are dropped."""
    source = re.sub(r"//.*", "", path.read_text())
    source = re.sub(r"^\s*(?:ensures|requires|invariant|decreases)\b.*\n", "", source, flags=re.M)
    source = re.sub(r"^#\[derive.*\n", "", source, flags=re.M)
    types = []
    for kind, name, body in re.findall(r"^pub (struct|enum) (\w+) \{(.*?)\}[ \t]*$", source, flags=re.M | re.S):
        if kind == "struct":
            members = re.findall(r"(\w+):", body.replace("::", ""))
        else:
            parts = re.findall(r"(\w+)(\([^()]*\))?\s*(?:,|$)", body.strip())
            members = [(v, len(p.split(",")) if p else 0) for v, p in parts]
        types.append((kind, name, members))
    chunks = re.split(r"^(?:pub )?fn (\w+)\(", source, flags=re.M)
    fns = []
    for name, chunk in zip(chunks[1::2], chunks[2::2]):
        if path.suffix == ".rs" and name in ("str_len", "byte", "string_eq"):
            continue  # Rust adapters for Pruv len, byte indexing and string_eq
        params, rest = chunk.split(") -> ", 1)
        body = rest[rest.index("{"):]
        counts = tuple(len(re.findall(pattern, body)) for pattern in (r"\bwhile\b", r"\bif\b", r"\bmatch\b", r"==|string_eq\("))
        fns.append((name, re.findall(r"(\w+):", params.replace("::", "")), counts))
    return types, fns


def check_structure():
    hand_types, hand_fns = shape(HERE / "hand/sharesin.rs")
    root_types, root_fns = shape(HERE / "root.pruv")
    differences = 0
    for label, hand, root in (("type", hand_types, root_types), ("fn", hand_fns, root_fns)):
        for index in range(max(len(hand), len(root))):
            h = hand[index] if index < len(hand) else None
            r = root[index] if index < len(root) else None
            if h != r:
                print(f"{label} differs: hand {h}\n{' ' * len(label)}         root {r}")
                differences += 1
    print(f"structure diff vs hand: {differences} (over {len(hand_types)} types, {len(hand_fns)} fns)", flush=True)
    return differences


def fixture(work, args):
    tree = args.lair_copy
    if tree is None:
        tree = work / "lair"
        copy_sources(tree)
    pieces = work / "pieces.json"
    pieces.write_text(json.dumps(cut_ranges(tree)), encoding="utf-8")
    config = work / "suite.json"
    config.write_text(json.dumps({"seed": args.seed, "random": args.random}), encoding="utf-8")
    wire = work / "wire.txt"
    judge = [os.environ.get("NODE", "node"), HERE / "judge.mjs", pieces, config]
    count, fixed = map(int, run([*judge, "--wire", wire]).split())
    print(f"fixtures {count}: fixed {fixed}", flush=True)
    return judge, wire, count


def compare(exe, suite, work, label, lanes, compare_codes=False):
    judge, wire, count = suite
    outputs = []
    for lane in lanes:
        output = work / f"{lane}.jsonl"
        output.write_text(run([exe, lane, wire]), encoding="ascii")
        outputs.append(output)
    reports = json.loads(run([*judge, *outputs]))
    for lane, report in zip(lanes, reports):
        print(f"{label}/{lane}: {count} cases, {report['differences']} unexplained", flush=True)
        for example in report["examples"]:
            print(json.dumps(example, ensure_ascii=True))
    differences = [report["differences"] for report in reports]
    if compare_codes:
        hand, pruv = (output.read_text().splitlines() for output in outputs)
        mismatches = sum(h != p for h, p in zip(hand, pruv))
        print(f"{label}: {mismatches} hand/Pruv code or flag mismatches", flush=True)
        differences.append(mismatches)
    return differences


def mutate(common, compiler, compiler_run, work, suite, harness):
    root = (HERE / "root.pruv").read_text()
    killed = 0
    for name, (before, after) in MUTANTS.items():
        if root.count(before) != 1:
            raise RuntimeError(f"non-unique mutant anchor: {name}")
        directory = work / name
        directory.mkdir()
        source = directory / "root.pruv"
        source.write_text(root.replace(before, after, 1))
        manifest = directory / "pruv.json"
        shutil.copyfile(HERE / "pruv.json", manifest)
        try:
            exe = common.build(compiler, compiler_run, "rs", "rust", source, directory,
                               harness, "sharesin", ["--manifest", str(manifest)])
        except RuntimeError as error:
            if "'stage': 'verify'" not in str(error) or "timeout" in str(error).lower():
                raise
            print(f"mutant {name}: killed by verifier", flush=True)
            killed += 1
        else:
            hand, pruv = compare(exe, suite, directory, name, ("hand", "pruv"))
            killed += int(hand == 0 and pruv > 0)
    print(f"mutants: {killed}/{len(MUTANTS)} killed", flush=True)
    return killed == len(MUTANTS)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--prepare-lair-copy", type=Path, metavar="DIR")
    parser.add_argument("--only", choices=("cases", "mutants", "perf", "structure"))
    parser.add_argument("--hand-only", action="store_true")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=250)
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.prepare_lair_copy:
        copy_sources(args.prepare_lair_copy)
        return 0
    if args.only == "structure":
        return int(bool(check_structure()))
    if args.only is None and check_structure():
        return 1
    if args.random < 0 or args.rounds < 1:
        parser.error("--random must be nonnegative and --rounds positive")
    if args.hand_only and args.only != "cases":
        parser.error("--hand-only requires --only cases")

    harness = (HERE / "harness.rs").read_text().replace(
        '"hand/sharesin.rs"', json.dumps(str(HERE / "hand/sharesin.rs"), ensure_ascii=False))
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as temp:
        work = Path(temp)
        os.environ["TMPDIR"] = str(work)
        suite = fixture(work, args) if args.only != "perf" else None
        if args.hand_only:
            source, exe = work / "main.rs", work / "runner"
            source.write_text(harness)
            rustc = os.environ.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
            run([rustc, "--edition", "2021", "-O", "--cfg", "hand_only", source, "-o", exe])
            return int(any(compare(exe, suite, work, "hand-only", ("hand",))))

        spec = importlib.util.spec_from_file_location("l3_common", HERE.parent / "supervisor/common.py")
        common = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(common)
        compiler, compiler_run = common.configure(work)
        compiler.RUSTC = os.environ.get("RUSTC", compiler.RUSTC)
        flags = ["--manifest", str(HERE / "pruv.json")]
        failed = False
        rust_clean = False
        for backend in ("rust",) if args.only == "mutants" else ("rust", "llvm"):
            directory = work / backend
            label = f"rs/{backend}"
            try:
                exe = common.build(compiler, compiler_run, "rs", backend, HERE / "root.pruv",
                                   directory, harness, "sharesin", flags)
                if suite:
                    clean = not any(compare(exe, suite, directory, label, ("hand", "pruv"), compare_codes=True))
                    failed |= not clean
                    rust_clean = clean if backend == "rust" else rust_clean
                if args.only in (None, "perf"):
                    print(label, flush=True)
                    print(run([exe, "perf", args.rounds]), end="", flush=True)
                    for cell in CELLS:
                        for lane in ("hand", "pruv"):
                            print(run([exe, "mem", cell, lane]), end="", flush=True)
            except RuntimeError as error:
                print(f"{label}: {error}", file=sys.stderr, flush=True)
                failed = True
        if args.only in (None, "mutants"):
            if rust_clean:
                failed |= not mutate(common, compiler, compiler_run, work, suite, harness)
            else:
                print("mutants: blocked by rs/rust baseline", file=sys.stderr)
                failed = True
        return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
