#!/usr/bin/env python3
"""LMAP-QZ / LMAP-ADX Node oracle, two rs backends, structure check, proof/output mutants and Linux smoke."""
import argparse
from collections import Counter
import difflib
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import statistics
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto

COMMIT = "fc7754176"
LAIR = Path(os.environ.get("LAIR_REPO", Path.home() / "Projects/lair"))
# The judged lines at COMMIT: (first line, last line, sha256 of the lines joined by '\n').
RANGES = {
    "src/renderer/sources.ts": [
        (27, 98, "09fb3e34147ffe7334ca038a24da6bd48435ad0e32a31f42f7ae18b051fc2323"),
        (109, 111, "46d1fa096c4f929b3d22f482aae7040b42f9794537cefbf66734ece1c1f9ad1a"),
        (140, 140, "f1a4c41f4498a2ed696c78f04d58a2fb09cf66a2726dba9f6e8efb1915868038"),
        (219, 223, "318c911635720870fda6369e455eff686610bfccbdd927132546797c8f1f585a"),
    ],
    "src/renderer/backend-text.ts": [
        (144, 150, "a797b5fa72bfd74ae8575f012eff1fc78edc186d449463facd25a01603244db6"),
    ],
}
BACKENDS = ("rust", "llvm")
MUTANTS = [
    ("queue_as_reading", "return line(StateTextKind::Queued", "return line(StateTextKind::Reading"),
    ("wrong_progress_done", "ExtentKind::Absent, s.progress_done, s.progress_total", "ExtentKind::Absent, s.progress_total, s.progress_total"),
    ("ignore_ocr_blur", "if s.blurry > 0 { return true; }", "if s.blurry > 1 { return true; }"),
    ("pdf_blur_ignored", "|| note_matches(notes_len, keys, i, \"wireDocs.note.pdfBlurry\")", "|| note_matches(notes_len, keys, i, \"wireDocs.note.other\")"),
    ("wrong_page_extent", "kind: ExtentKind::Pages, count: s.pages", "kind: ExtentKind::Pages, count: s.lines"),
    ("image_chip_done", "return line(StateTextKind::ImageRead", "return line(StateTextKind::Done"),
    ("keep_redundant_note", "if has_ocr { return NoteLine::Skip; }", "if has_ocr { return NoteLine::Original; }"),
    ("changed_as_wire", "{ return FailKind::FileChanged; }", "{ return FailKind::Wire; }"),
    ("round_half_down", "confidence - whole >= 0.5", "confidence - whole > 0.5"),
    ("wrong_zero_column", "return string_from(\"A\");", "return string_from(\"Z\");"),
    ("notext_tone", "return line(StateTextKind::NoText, StateTone::Idle", "return line(StateTextKind::NoText, StateTone::Partial"),
    ("notext_any_key", "if string_eq(k, \"wireDocs.reason.noReadableText\") {", "if len(k) >= 0 {"),
]
STUBS = """const t = (key, args = {}) => key + Object.entries(args).map(
  ([name, value]) => '|' + name + '=' + (typeof value === 'string' ? 'x' + Buffer.from(value).toString('hex') : value)
).join('');
const wireLocal = (i18n, text) => 'L:' + (i18n?.key ?? text);
export { failReason };
"""


def run(argv, *, data=None, check=True):
    result = subprocess.run(list(map(str, argv)), input=data, text=True,
                            capture_output=True, timeout=240, cwd=HERE)
    if check and result.returncode:
        raise SystemExit(f"exit {result.returncode}: {argv}\n{result.stdout}{result.stderr}")
    return result


def source_text(source, lair_copy):
    if lair_copy:
        return (lair_copy / source).read_text(encoding="utf-8")
    return run(["git", "-C", LAIR, "show", f"{COMMIT}:{source}"]).stdout


def oracle_file(out, lair_copy):
    pieces = []
    for source, ranges in RANGES.items():
        lines = source_text(source, lair_copy).split("\n")
        for start, end, digest in ranges:
            picked = lines[start-1:end]
            if len(picked) != end - start + 1 or hashlib.sha256("\n".join(picked).encode("utf-8")).hexdigest() != digest:
                raise SystemExit(f"{source}:{start}-{end} differs from Lair {COMMIT}")
            pieces.extend(picked)
    oracle = out / "lair.ts"
    oracle.write_text(STUBS + "\n".join(pieces) + "\n",
                      encoding="utf-8")
    return oracle


# `portl`: the binding's root items. `portt`: the types of struct-param entries; both back ends declare the
# same root types (hand types on rs/llvm too).
PORT_LANE_RUST = "mod portl { pub use super::port::*; } mod portt { pub use super::port::*; }"
PORT_LANE_LLVM = PORT_LANE_RUST


def build(root, backend, out):
    out.mkdir()
    llvm = backend == "llvm"
    binding = out / "solution.rs"
    ir = out / "solution.ll"
    compiler = os.environ.get("PRUVC_RS", REPO / "pruvc-rs/target/release/pruvc")
    cmd = [compiler, root, "--manifest", root.with_name("pruv.json"), "--backend", backend,
           "--proof-cache", out.parent / "proof", "--module-cache", out.parent / "modules",
           "--emit", "ll" if llvm else "rs", "-o", ir if llvm else binding]
    if llvm:
        cmd += ["--rust-bindings", binding]
    result = run(cmd, check=False)
    if result.returncode:
        return None, result.stdout + result.stderr
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    link = llvm_lto.bench_link_args(os.environ.get("CLANG", "clang"), ir,
                                   REPO / "pruvc/runtime.c", rustc=rustc) if llvm else []
    main = out / "main.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                    .replace("@PORT_BYTES@", "name.as_slice()" if llvm else "name.as_bytes()")
                    .replace("@PORT_LANE@", PORT_LANE_LLVM if llvm else PORT_LANE_RUST)
                    .replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/docstate.rs")),
                    encoding="utf-8")
    exe = out / "runner"
    run([rustc, "--edition=2021", "-O", main, "-o", exe, *link])
    return exe, ""


def compare(exe, cases):
    output = run([exe], data="".join(case[1] + "\n" for case in cases)).stdout.splitlines()
    if len(output) != len(cases):
        raise SystemExit(f"expected {len(cases)} lines; got {len(output)}")
    differences = Counter()
    for number, ((kind, _, expected), actual) in enumerate(zip(cases, output), 1):
        hand, port = actual.split("|")
        for lane, value in [("hand", hand), ("pruv", port)]:
            if value != expected:
                differences[lane] += 1
                if sum(differences.values()) <= 4:
                    print(f"DIFF case={number} kind={kind} lane={lane} expected={expected[:100]} actual={value[:100]}")
    return differences


def proof_rejected(error):
    for line in error.splitlines():
        try:
            diagnostic = json.loads(line)
        except ValueError:
            continue
        if isinstance(diagnostic, dict) and diagnostic.get("stage") == "verify":
            if diagnostic.get("code") not in {"verify_unknown", "verify_resource_limit", "verify_timeout", "timeout"}:
                return True
    return False


def declarations(source):
    found = re.findall(r"^(?:pub )?(struct|enum) (\w+) \{(.*?)\}", source, re.M | re.S)
    return {name: (kind, re.sub(r"\bpub |\s|,$", "", body.strip())) for kind, name, body in found}


def structure():
    """Every type declaration, then every function token by token after dropping proof clauses and normalizing
    the Rust spellings of borrows, method calls and casts."""
    hand = (HERE / "hand/docstate.rs").read_text(encoding="utf-8")
    pruv = (HERE / "root.pruv").read_text(encoding="utf-8")
    ours, theirs = declarations(hand), declarations(pruv)
    differences = [name for name in sorted(ours.keys() | theirs.keys()) if ours.get(name) != theirs.get(name)]
    if differences:
        raise SystemExit(f"structure: type differences {differences}")
    code = hand.split("// BEGIN PORT\n", 1)[1]
    code = code.replace("Option<&[String]>", "Option<Vec<String>>")
    code = code.replace("match &s.reason_key", "match s.reason_key")
    code = re.sub(r"(?<!&)&(?!&)", "", code)
    code = code.replace("!reason.is_empty()", "len(reason) > 0").replace("reason.is_empty()", "len(reason) == 0")
    code = re.sub(r"(\w+)\.len\(\)", r"len(\1)", code)
    code = re.sub(r'(ks\[i\]|\bk|\breason) == (expected|"[^"\n]*")', r"string_eq(\1, \2)", code)
    code = code.replace("ks[i]", "vec_get(ks, i)").replace("confidence.floor()", "f64_floor(confidence)")
    code = code.replace("return (if confidence - whole >= 0.5 { whole + 1.0 } else { whole }) as usize;",
                        "return if confidence - whole >= 0.5 { whole + 1.0 } else { whole };")
    code = code.replace("((value - 1) % 26) as u8", "((value - 1) % 26)").replace("[0, 0, 0, 0, 0]", "[0, 0, 0, 0, 0]")
    code = code.replace("char::from(digits[used])", "digits[used]").replace("String::from(", "string_from(")

    port = pruv[pruv.index("fn note_matches("):]
    port = re.sub(r"^\s*(?:requires|ensures|invariant|decreases)\b.*(?:\n\s+\(exists\b.*|\n\s+\(result\.kind\b.*|\n\s+s\.pages == 0\b.*)*$",
                  "", port, flags=re.M)
    port = re.sub(r"\b(?:move|inout)\s+| ! alloc", "", port)
    port = port.replace("return usize(i64(if confidence - whole >= 0.5 { whole + 1.0 } else { whole }));",
                        "return if confidence - whole >= 0.5 { whole + 1.0 } else { whole };")
    port = re.sub(r"vec_reserve::<\w+>\((\w+), i64\((\w+)\)\);", r"\1.reserve(\2);", port)
    port = re.sub(r"(\w+) = vec_push::<\w+>\(\1, (.*)\);", r"\1.push(\2);", port)
    port = re.sub(r"(\w+) = string_push_char\(\1, i64\((digits\[used\])\)\);", r"\1.push(\2);", port)
    port = re.sub(r"vec_new::<\w+>\(\)", "Vec::new()", port)
    port = re.sub(r"vec_get::<\w+>", "vec_get", port)
    port = re.sub(r"u8\(\(value - 1\) % 26\)", "((value - 1) % 26)", port)
    port = port.replace("[u8(0), u8(0), u8(0), u8(0), u8(0)]", "[0, 0, 0, 0, 0]")
    # `total` exists only for the loop invariants.
    port = port.replace("let total: usize = used;", "")

    def tokens(source):
        return re.findall(r'"(?:\\.|[^"\\])*"|\w+|[^\s]', re.sub(r"//[^\n]*", "", source))

    a, b = tokens(code), tokens(port)
    if a != b:
        delta = list(difflib.unified_diff(a, b, "hand", "Pruv", n=5, lineterm=""))
        raise SystemExit("structure mismatch\n" + " ".join(delta[:150]))
    functions = len(re.findall(r"^(?:pub )?fn ", code, re.M))
    print(f"structure: 0 differences in {len(ours)} types and {functions} functions", flush=True)


def mutants(root, out, cases):
    survivors = []
    source = root.read_text(encoding="utf-8")
    for name, old, new in MUTANTS:
        assert source.count(old) == 1, name
        folder = out / name
        folder.mkdir()
        changed = folder / root.name
        changed.write_text(source.replace(old, new), encoding="utf-8")
        shutil.copyfile(root.with_name("pruv.json"), folder / "pruv.json")
        exe, error = build(changed, "rust", folder / "build")
        if exe is None and proof_rejected(error):
            print(f"mutant {name}: killed by proof")
            continue
        if exe is not None:
            diffs = compare(exe, cases)
            if diffs["pruv"] and not diffs["hand"]:
                print(f"mutant {name}: killed by Node cases")
                continue
        survivors.append(name)
        print(f"mutant {name}: unresolved\n{error}")
    print(f"mutants: {len(MUTANTS) - len(survivors)}/{len(MUTANTS)} killed; unresolved={survivors}")
    return bool(survivors)


def perf(exe, backend, rounds):
    print("| cell | backend | time ns hand/port | allocs hand/port | peak heap B hand/port | max RSS KiB hand/port |")
    print("|---|---|---|---|---|---|")
    maximum = 0.0
    for cell in ("col_name", "doc_state_text", "doc_chip_kind", "fail_reason", "doc_kind_label", "title_notes"):
        samples = {"hand": [], "pruv": []}
        for index in range(rounds):
            for lane in (("hand", "pruv") if index % 2 == 0 else ("pruv", "hand")):
                result = run(["/usr/bin/time", "-v", exe, "perf", lane, cell])
                rss = int(re.search(r"Maximum resident set size \(kbytes\):\s*(\d+)", result.stderr)[1])
                samples[lane].append([*map(int, result.stdout.split()), rss])
        metrics = ["time", "alloc", "heap", "rss"]
        cells = []
        over = []
        for metric, hand_values, port_values in zip(metrics, zip(*samples["hand"]), zip(*samples["pruv"])):
            hand = max(hand_values) if metric == "rss" else statistics.median(hand_values)
            port = max(port_values) if metric == "rss" else statistics.median(port_values)
            ratio = port / hand if hand else (float("inf") if port else 1.0)
            maximum = max(maximum, ratio)
            cells.append(f"{hand:g}/{port:g} ({ratio:.6f}x)")
            if ratio > 1:
                over.append(f"{metric} {ratio:.6f}x")
        print(f"| {cell} | rs/{backend} | " + " | ".join(cells) + " |")
        if over:
            print(f"OVER rs/{backend} {cell}: {', '.join(over)}")
    print(f"rs/{backend} smoke max ratio: {maximum:.6f}x")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=["cases", "mutants", "structure", "perf"], default="cases")
    parser.add_argument("--seed", type=int, default=20261207)
    parser.add_argument("--random", type=int, default=1024, help="random document and column pairs")
    parser.add_argument("--rounds", type=int, default=7)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--stage-lair", type=Path, help="copy pinned inputs for a Linux lane")
    args = parser.parse_args()
    if args.rounds < 3 or args.random < 0:
        parser.error("need at least 3 rounds and a nonnegative random count")
    if args.stage_lair:
        stage = args.stage_lair.resolve()
        if not stage.is_relative_to(HERE):
            parser.error("stage directory must be inside the benchmark folder")
        for source in RANGES:
            target = stage / source
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(source_text(source, None), encoding="utf-8")
        return 0
    structure()
    if args.only == "structure":
        return 0
    root = HERE / "root.pruv"
    work = HERE / "work"
    work.mkdir(exist_ok=True)
    os.environ.setdefault("LC_ALL", "C")
    with tempfile.TemporaryDirectory(prefix="run-", dir=work) as folder:
        out = Path(folder)
        os.environ["TMPDIR"] = folder
        cases = []
        if args.only != "perf":
            oracle = oracle_file(out, args.lair_copy)
            node = os.environ.get("NODE", "node")
            result = run([node, HERE / "judge.mjs", oracle, args.seed, args.random])
            cases = [json.loads(line) for line in result.stdout.splitlines()]
            print(result.stderr, end="")
            print(f"Node oracle: {len(cases)} cases {dict(Counter(case[0] for case in cases))}", flush=True)
        builds = {}
        failed = False
        for backend in BACKENDS:
            exe, error = build(root, backend, out / backend)
            if exe is None:
                print(f"rs/{backend} build failed:\n{error}", flush=True)
                failed = True
                continue
            builds[backend] = exe
            if args.only in ("cases", "mutants"):
                diffs = compare(exe, cases)
                print(f"rs/{backend}: {len(cases)} cases per implementation, {sum(diffs.values())} unexplained differences")
                failed |= bool(diffs)
        if failed:
            return 1
        if args.only == "mutants" and mutants(root, out, cases):
            return 1
        if args.only == "perf":
            for backend, exe in builds.items():
                perf(exe, backend, args.rounds)
    return 0


if __name__ == "__main__":
    sys.exit(main())
