"""Judge hand Rust and both Pruv backends against Lair dc75b4738.

Judged Lair names: MULTI_SEND_INPUTS (src/backend/inputs/multi-send.ts), CONVERSATION_TAGS_INPUTS
(src/backend/inputs/conversation-tags.ts), REPLY_SUMMARY_INPUTS (src/backend/inputs/reply-summary.ts),
BROWSER_ORIGINS_INPUTS (src/backend/inputs/browser-origins.ts); validModel, FILE_PATH_MAX, fits, plainObjectSchema
(src/backend/inputs/common.ts); identifier (src/backend/requests/common.ts); ATTACHMENTS_PER_REQUEST, PANES_MAX
(src/shared/session-run.ts); BROWSER_ACTION_RISKS, BUDGET_SIZES (src/shared/schedule-lists.ts);
BrowserAllowBlockedScope (src/shared/browser-origins.ts, a type only: no judged line); ENGINE_IDS
(src/shared/contracts.ts); ConversationColor (src/shared/conversation-color.ts); normalizeConversationColor
(src/backend/conversation-color.ts).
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

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
LAIR = Path(os.environ.get("LAIR_REPO", Path.home() / "Projects/lair"))
LAIR_COMMIT = 'dc75b4738'
# The judged lines: (piece name, path, first line, last line, sha256 of the lines joined by '\n').
RANGES = [
    ("multi", "src/backend/inputs/multi-send.ts", 10, 46,
     "ec94f2134b71690214ad0882c06156829d902a6895773b324db9ea8c7c1987de"),
    ("tags", "src/backend/inputs/conversation-tags.ts", 11, 46,
     "96de73fd7e554a1f5ff096e7627129d652d21e5fc00001623ee269684e5dde28"),
    ("summary", "src/backend/inputs/reply-summary.ts", 8, 45,
     "0a19144230a118edef739fc2d748f1ab947cdd788d9aeab86a0a88783306e628"),
    ("browser", "src/backend/inputs/browser-origins.ts", 10, 30,
     "7a09d0b53a3dff12279c40bc9452932f1b984b2bcf3cbb6dd73e9b75b21320be"),
    ("regex", "src/backend/inputs/common.ts", 22, 30,
     "0387a2f1f683c99673886e05fc8e69e1f78137de8458bc73337978e2f54977cb"),
    ("fileCap", "src/backend/inputs/common.ts", 42, 42,
     "ef2908a64cecd41e14e120af095e4ada0d6551a448c8a3bd14944a6ba6356430"),
    ("fits", "src/backend/inputs/common.ts", 89, 91,
     "ad73dcb4400823c5b5ab69dd5c680237e3ba53e5e80fdb3519c25401c056afac"),
    ("commonSchema", "src/backend/inputs/common.ts", 94, 96,
     "af936762a9a0be94f399ad3116872b1570a202ae4632831547e49a627a75dd49"),
    ("plain", "src/backend/inputs/common.ts", 113, 113,
     "97137e3e640ba28bc29533a39cb83e554845e7f14db46e72ee693a6f06cdbaf3"),
    ("identifier", "src/backend/requests/common.ts", 71, 71,
     "183ae81f8d47c853975466302679e53398a8a480e5c5627408e88e64cdec1cc3"),
    ("attachments", "src/shared/session-run.ts", 7, 7,
     "2683eba66640e3af0faac68cef505c87477ecf4d7b8b486d00d539be7405f06e"),
    ("panes", "src/shared/session-run.ts", 11, 11,
     "a0152ddd3984656128da3595818647415b807d39428d3669239480a8607818e0"),
    ("risks", "src/shared/schedule-lists.ts", 28, 28,
     "a42ab990e503edd3a83d6db0ad68bc56a97ca45be28b0c686466364e4f123c0c"),
    ("budgets", "src/shared/schedule-lists.ts", 35, 35,
     "0f0a28af1763eed866d364616a285a34212f700fd4e0f7938d9a3ad6ad213d37"),
    ("engines", "src/shared/contracts.ts", 466, 466,
     "9c51e8a54c67ca399e6e5891cad0669ad2a768c08487cf99ededdde0fda36f42"),
    ("colors", "src/shared/conversation-color.ts", 5, 5,
     "76ab35591f040fb81c7c403affeacadb68d6dfea857be9e88f2c2d3bbf760e05"),
    ("legacy", "src/shared/conversation-color.ts", 9, 9,
     "35c51651aeb598887ffce098156004160a59667ca2d4c2ecb03828e50e1a5b76"),
    ("hex", "src/shared/conversation-color.ts", 13, 13,
     "9c868c11dc79c7e8afa259cb38f963bd8c7c3eaee312d213587d71f821c5b626"),
    ("tagCap", "src/shared/conversation-color.ts", 25, 25,
     "6ef37b69f8901fffe6db76f9659cf8215046d151ca41a0bfe74af1d04d41b802"),
    ("color", "src/backend/conversation-color.ts", 4, 17,
     "290cbc9eb15410d2e93b9a3827b1670b62ab8224f60cb896ce7ca40211fce5dd"),
]
SOURCES = tuple(dict.fromkeys(path for _, path, _, _, _ in RANGES))
# name -> replacements, each anchor unique in root.pruv
MUTANTS = {
    "origin cap +1": [("return 300;", "return 301;")],
    "permit origin query": [("a == 47 || a == 63 || a == 35", "a == 47 || a == 35")],
    "skip session duplicate check": [("if duplicate_session(targets) { return Err(TargetsFail::DuplicateSession); }", "")],
    "skip request duplicate check": [("if duplicate_request(targets) { return Err(TargetsFail::DuplicateRequest); }", "")],
    "permit other budget": [("SizeField::Other => { return Err(TargetsFail::BudgetSize); }", "SizeField::Other => {}")],
    "permit false terminal": [("FlagField::True => {}\n", "FlagField::True => {}\n            FlagField::False => {}\n")],
    "permit absent selection text": [("if !has_text { return Err(SummaryFail::SelectionText); }", "")],
    "permit empty update": [("if !named && !colored { return Err(TagFail::NothingToChange); }", "")],
    "ignore tag control chars": [("if control(s, i, a) { return TagName::Rejected; }", "")],
    "risk_drop_last": [('if string_eq(s, "upload") { return Some(Risk::Upload); }', "")],
    "engine_drop_last": [('if string_eq(s, "cursor") { return Some(Engine::Cursor); }', "")],
    # the None ensures is widened too, so only the output-change cases can see it
    "browser_set_all_back": [
        ('    if string_eq(s, "remove-grant") { return Some(BrowserAction::RemoveGrant); }\n',
         '    if string_eq(s, "remove-grant") { return Some(BrowserAction::RemoveGrant); }\n'
         '    if string_eq(s, "set-all") { return Some(BrowserAction::List); }\n'),
        ('ensures !(string_eq(s, "allow-blocked") || ', 'ensures !(string_eq(s, "set-all") || string_eq(s, "allow-blocked") || ')],
    "tag_cap_25": [("return 24;", "return 25;")],
}


def run(command):
    result = subprocess.run(list(map(str, command)), capture_output=True, text=True, timeout=600)
    if result.returncode:
        raise RuntimeError(f"{command}: exit {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result.stdout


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


def prepare(work, args):
    tree = args.lair_copy
    if tree is None:
        tree = work / "lair"
        copy_sources(tree)
    pieces = work / "pieces.json"
    pieces.write_text(json.dumps(cut_ranges(tree)), encoding="utf-8")
    wire = work / "cases.txt"
    expected = work / "expected.json"
    print(run([os.getenv("NODE", "node"), HERE / "judge.mjs", pieces, wire, expected, args.seed, args.random]), end="")
    return wire, json.loads(expected.read_text())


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
    hand_types, hand_fns = shape(HERE / "hand/msgtagsin.rs")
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


def compare(exe, lane, fixture, label):
    wire, expected = fixture
    lines = run([exe, lane, wire]).splitlines()
    if len(lines) != len(expected):
        raise RuntimeError(f"{label}/{lane}: {len(lines)} replies for {len(expected)} cases")
    differences = 0
    for index, (line, (kind, code, name)) in enumerate(zip(lines, expected)):
        actual, clean = line.split()
        verdict = int(actual)
        matches = 1 <= verdict <= 44 and verdict not in (20, 22) if code == -1 else verdict == code
        if not matches or clean != name:
            if differences < 5:
                print(f"{label}/{lane} #{index} {kind}: expected {code} {name}, got {line}")
            differences += 1
    print(f"{label}/{lane}: {len(expected)} cases, {differences} unexplained", flush=True)
    return differences


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--prepare-lair-copy", type=Path, help="only write pinned sources inside this bundle")
    parser.add_argument("--only", choices=("cases", "mutants", "perf", "structure"))
    parser.add_argument("--backend", choices=("both", "rust", "llvm"), default="both")
    parser.add_argument("--hand-only", action="store_true")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=250)
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1:
        parser.error("--random must be nonnegative and --rounds positive")
    if args.only == "mutants" and args.backend == "llvm":
        parser.error("the mutation lane uses rs/rust")
    if args.hand_only and args.only != "cases":
        parser.error("--hand-only requires --only cases")
    if args.prepare_lair_copy:
        tree = args.prepare_lair_copy.resolve()
        if HERE not in tree.parents or tree.exists():
            parser.error("--prepare-lair-copy requires a new directory inside this bundle")
        copy_sources(tree)
        return 0
    if args.only == "structure":
        return int(bool(check_structure()))
    if args.only is None and check_structure():
        return 1
    harness = (HERE / "harness.rs").read_text().replace(
        '"hand/msgtagsin.rs"', json.dumps(str(HERE / "hand/msgtagsin.rs"), ensure_ascii=False)
    )
    want_cases = args.only in (None, "cases", "mutants")
    want_mutants = args.only in (None, "mutants") and args.backend != "llvm"
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as directory:
        work = Path(directory)
        os.environ["TMPDIR"] = str(work)
        fixture = prepare(work, args) if want_cases else None
        if args.hand_only:
            source = work / "main.rs"
            source.write_text(harness)
            exe = work / "runner"
            rustc = os.getenv("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
            run([rustc, "--edition", "2021", "-O", "--cfg", "hand_only", source, "-o", exe])
            return int(bool(compare(exe, "hand", fixture, "hand-only")))

        spec = importlib.util.spec_from_file_location("l3_common", HERE.parent / "supervisor/common.py")
        common = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(common)
        compiler, compiler_run = common.configure(work)

        def build(source, backend, output):
            return common.build(compiler, compiler_run, "rs", backend, source, output, harness,
                                "msgtagsin", ["--manifest", str(source.with_name("pruv.json"))])

        failed = False
        clean_rust = False
        backends = ("rust", "llvm") if args.backend == "both" else (args.backend,)
        for backend in backends:
            if args.only == "mutants" and backend == "llvm":
                continue
            label = f"rs/{backend}"
            try:
                exe = build(HERE / "root.pruv", backend, work / backend)
                if want_cases:
                    hand = compare(exe, "hand", fixture, label)
                    pruv = compare(exe, "pruv", fixture, label)
                    clean = hand == pruv == 0
                    failed |= not clean
                    if backend == "rust":
                        clean_rust = clean
                if args.only in (None, "perf"):
                    print(f"{label} smoke", flush=True)
                    print(run([exe, "perf", args.rounds]), end="")
                    for cell in ("origin", "targets_m", "targets_l", "models", "tag", "tiny"):
                        for lane in ("hand", "pruv"):
                            print(run([exe, "mem", cell, lane]), end="")
            except RuntimeError as error:
                print(f"{label}: {error}", file=sys.stderr, flush=True)
                failed = True

        if want_mutants and clean_rust:
            killed = 0
            root = (HERE / "root.pruv").read_text()
            for index, (name, edits) in enumerate(MUTANTS.items()):
                text = root
                for before, after in edits:
                    if text.count(before) != 1:
                        raise RuntimeError(f"mutation anchor must be unique: {name}")
                    text = text.replace(before, after, 1)
                mutant = work / f"mutant-{index}"
                mutant.mkdir()
                source = mutant / "root.pruv"
                source.write_text(text)
                shutil.copyfile(HERE / "pruv.json", source.with_name("pruv.json"))
                try:
                    exe = build(source, "rust", mutant)
                except RuntimeError as error:
                    message = str(error)
                    if re.search(r"['\"]stage['\"]\s*:\s*['\"]verify['\"]", message) and "timeout" not in message.lower():
                        print(f"mutant {name}: killed by verifier")
                        killed += 1
                        continue
                    raise
                killed += int(compare(exe, "pruv", fixture, f"mutant {name}") > 0)
            print(f"mutants: {killed}/{len(MUTANTS)} killed", flush=True)
            failed |= killed != len(MUTANTS)
        elif want_mutants:
            print("mutants skipped: rs/rust baseline is not clean", file=sys.stderr)
        return int(failed)


if __name__ == "__main__":
    sys.exit(main())
