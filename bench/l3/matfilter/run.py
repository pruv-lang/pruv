"""Check Lair session-file filters against hand Rust and Pruv on the Rust and LLVM backends."""
import argparse
import hashlib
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
LAIR_COMMIT = 'dc75b4738'
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
# Judged Lair ranges by line number; sha256 of each range's lines joined by newlines.
RANGES = {
    "src/renderer/work-materials.ts": [
        (47, 47, "833fffa29f8cad3ef94de610e69a5337551b29ac9543d4af5402780a3695443f"),
        (316, 316, "f004457f2ec48af91439c0a60fe5eebbeb41701d4199468526adf2ddf48289d9"),
        (434, 450, "857c26b89688084d76ee8a7eee2f4f17083262b4c853b184842658705f50f225"),
        (457, 463, "1dcace5bb485307fca5174a41bb075e2a4096e5d8938638ac2adcf3f913802df"),
        (487, 549, "1beb49a3ddfe6ae5e5f31a1a2432f1c6ab12b71fb63af2c112e22fda9cb93d69"),
        (551, 564, "1acf634d69eaf47617082b890d5e295c9713b9790500545fb4e73d8faa2ec61a"),
        (584, 597, "f50c170c8b5909cb8e1e8f08c9a1310dedaa73436cc8a90cc3f2161d5259b0e4"),
    ],
    "src/shared/file-types.ts": [
        (1, 14, "725da96887cc58b933a6c168a60417120ab4ffc233db77a769598466237588e7"),
        (18, 33, "49ffe7b395ca65e41f7f00bf46a77c6951f21d2862f86a2d94c058ab4b40ea1a"),
    ],
}
CELLS = ("visible_L", "relative_M")
FLAGS = (False, True)
MUTANTS = (
    ("base-hides-broken", "return Filter { source: SourceFilter::All, kind: None, hide_broken: false };",
     "return Filter { source: SourceFilter::All, kind: None, hide_broken: true };"),
    ("image-search-source", "if kind == KindFilter::Image { file_kind = Some(FileKind::Image); }",
     "if kind == KindFilter::Image { source = SourceFilter::Result; }"),
    ("image-kind-inverted", "return file_kind(name) == FileKind::Image;", "return file_kind(name) != FileKind::Image;"),
    ("ignore-kind-in-filtering", "return trim_start(query) < len(query) || kind != KindFilter::All;",
     "return trim_start(query) < len(query);"),
    ("skip-trailing-trim", "let hi: usize = trim_end(query, lo);", "let hi: usize = len(query);"),
    ("skip-local-name-match", "found_current || matches_file_name(name, query)", "true"),
    ("recheck-server-name", "found_current || matches_file_name", "matches_file_name"),
    ("pending-as-queue", "if v == Via::Pending { return Bucket::Pending; }", "if v == Via::Pending { return Bucket::Queue; }"),
    ("inactive-placeholder", "!filtering && !has_group && last_active;", "!filtering && !has_group;"),
    ("omit-last-fields", "!filtering && (has_group || last_active);", "!filtering && has_group;"),
    ("hide-first-empty", "return position == 0 || item_count > 0;", "return item_count > 0;"),
    ("ignore-explicit-missing", "if !available || problem == Some(ItemProblem::Missing) {", "if !available {"),
    ("reject-svg", '!string_eq(file_ext(name), "svg")', "true"),
    ("reject-at-size-limit", "s > 20971520", "s >= 20971520"),
    ("preserve-backslash", 'out = string_push_str(move out, "/");', 'out = string_push_str(move out, "\\\\");'),
    ("accept-prefix-without-boundary", "|| !separator(path[base]) || !has_prefix", "|| !has_prefix"),
    ("generated-version", "return kind == ItemKind::Result && via != Some(Via::Generated) &&", "return kind == ItemKind::Result &&"),
    ("version-key-delimiter", 'out = string_push_str(move out, rel);\n  out = string_push_str(move out, "\\n");',
     'out = string_push_str(move out, rel);\n  out = string_push_str(move out, "/");'),
    ("steer-as-pending", "if v == Via::Queue { return Bucket::Queue; }",
     "if v == Via::Queue { return Bucket::Queue; }\n      if v == Via::Steer { return Bucket::Pending; }"),
    ("size-none-unsupported", "None => {}\n  }\n  return None;",
     "None => { if file_kind(name) == FileKind::Image { return Some(Problem::Unsupported); } }\n  }\n  return None;"),
    ("modified-not-eligible", "|| change == Some(Change::Modified));", ");"),
)

LIMIT = 20 * 1024 * 1024
# Fixed boundaries (GAPS LMAPWXWY-T1), counted separately in the case line.
FIXED = [
    ("visible", "", 0, 0, [], []),
    ("visible", "a", 0, 0, [("a.png", 0)], []),
    *[("types", name) for name in ("noext", "x.", "x.PNG", "x.SVG", "x.constructor", "x.__proto__")],
    ("filter", "   ", 0),
    *[("bucket", via, by_file) for via in (0, 3, 4) for by_file in (False, True)],
    *[("problem", 0, True, None, 1, False, False, name, size)
      for name, size in (("x.png", LIMIT), ("x.png", LIMIT + 1), ("x.png", None), ("x.svg", LIMIT + 1))],
    *[("relative", root, path) for root, path in (
        ("/r/", "/r/a"), ("C:\\r\\", "C:\\r\\a"), ("/r", "/r"), ("", "a"))],
]


def fixtures(seed, trials, exts):
    yield from FIXED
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
    for name in names + ["자료." + ext.upper() for ext in exts]:
        yield "types", name
        for kind, item_kind in product(range(4), range(2)):
            yield "kind", kind, item_kind, name
    for via, file_mode in product(range(5), FLAGS):
        yield "bucket", via, file_mode
    for bits in product(FLAGS, repeat=4):
        yield "last", *bits
    for pos, count in product(range(3), (0, 1, 100)):
        yield "shown", pos, count
    for code, available, note, kind, has_status, active, name, size in product(
            range(3), FLAGS, (None, "", "denied"), range(2), FLAGS, FLAGS,
            ("x.PNG", "x.SVG", "x.pdf"), (None, LIMIT - 1, LIMIT, LIMIT + 1)):
        yield "problem", code, available, note, kind, has_status, active, name, size
    for kind, via, turn, available, change in product(
            range(2), range(5), (None, "", "turn-1"), FLAGS, range(3)):
        yield "version", kind, via, turn, available, change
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
    exts = []
    for source, ranges in RANGES.items():
        text = ((args.lair_copy / source).read_text(encoding="utf-8") if args.lair_copy
                else run([os.getenv("GIT", "git"), "-C", LAIR, "show", f"{LAIR_COMMIT}:{source}"]))
        lines = text.split("\n")
        parts = []
        for first, last, want in ranges:
            part = "\n".join(lines[first - 1:last])
            got = hashlib.sha256(part.encode()).hexdigest()
            if got != want:
                raise RuntimeError(f"{source}:{first}-{last} at {LAIR_COMMIT}: sha256 {got}, want {want}")
            parts.append(part)
        target = lair / source
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text("\n".join(parts), encoding="utf-8")
        if source.endswith("file-types.ts"):
            # the extension list is the keys of the cut kind table, so it is not copied here
            exts = re.findall(r"(\w+): '(?:image|video|audio|doc|code)'", parts[0])
    count = sum(last - first + 1 for ranges in RANGES.values() for first, last, _ in ranges)
    print(f"source: {count} Lair lines at {LAIR_COMMIT}, sha256 matched; {len(exts)} extensions", flush=True)
    case_list = list(fixtures(args.seed, args.random, exts))
    print(f"cases: {len(case_list)}, fixed {len(FIXED)}", flush=True)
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


def structure():
    """root.pruv against the hand: the same fns and the same types (with member names) in file order, and per fn the
    same count of loops, reservations and pushes."""
    hand = re.sub(r"(?m)^\s*(//|#\[)[^\n]*", "", HAND.read_text())
    root = re.sub(r"(?m)^\s*//[^\n]*", "", ROOT.read_text())

    def fns(src):
        return re.findall(r"^(?:pub )?fn (\w+)", src, re.M)

    def types(src):
        out = []
        for kind, name, body in re.findall(r"^(?:pub )?(struct|enum) (\w+) \{(.*?)\}", src, re.M | re.S):
            members = tuple(re.sub(r"^pub ", "", " ".join(m.split())) for m in body.split(",") if m.strip())
            out.append((kind, name, members))
        return out

    def body(src, name):
        m = re.search(rf"^(?:pub )?fn {name}\b", src, re.M)
        return src[m.start():src.index("\n}\n", m.start())]

    diffs = []
    hf, rf = fns(hand), fns(root)
    if hf != rf or not hf:
        diffs.append(f"fns differ: hand {hf}\n  root {rf}")
    ht, rt = types(hand), types(root)
    if ht != rt or not ht:
        diffs.append(f"types differ: hand {ht}\n  root {rt}")
    for name in hf:
        if name not in rf:
            continue
        h = tuple(len(re.findall(p, body(hand, name))) for p in (r"\bwhile ", r"with_capacity\(", r"\.push(?:_str)?\("))
        p = tuple(len(re.findall(p, body(root, name)))
                  for p in (r"\bwhile ", r"with_capacity\(|vec_reserve::", r"vec_push::|string_push_(?:str|char)\("))
        if h != p:
            diffs.append(f"{name}: hand loops/reservations/pushes {h}, root {p}")
    if diffs:
        raise RuntimeError("structure mismatch:\n" + "\n".join(diffs))
    print(f"structure: {len(hf)} functions and {len(ht)} types in identical order (diff 0)", flush=True)


def perf_report(runner, backend, cells, args):
    reps = {}
    for cell in cells:
        for k in range(args.k):
            # hand and Pruv alternate, the first lane flips every repetition (one process per lane so RSS is per lane)
            for lane in (('hand', 'pruv') if k % 2 == 0 else ('pruv', 'hand')):
                out = run([runner, 'perf', args.rounds, cell, lane])
                for line in out.splitlines():
                    j = json.loads(line)
                    reps.setdefault((j['lane'], j['n']), []).append(j)
    rows = {}
    for key, js in reps.items():
        by_t = sorted(js, key=lambda j: j.get('median_ns', j.get('max_rss_raw', 0)))
        rows[key] = dict(by_t[len(by_t) // 2])
        if 'max_rss_raw' in rows[key]:
            rows[key]['max_rss_raw'] = max(j['max_rss_raw'] for j in js)
    print(f'rs/{backend}: perf median over K={args.k} alternating repetitions of {args.rounds} rounds (ratio = Pruv / hand; allocs per round; peak heap bytes; RSS raw)')
    for (lane, n), j in rows.items():
        if lane != 'pruv' and lane != 'rss_pruv':
            continue
        h = rows[('rss_hand' if lane == 'rss_pruv' else 'hand', n)]
        if lane == 'rss_pruv':
            print(f"  rss {n:<12} pruv {j['max_rss_raw']:>12} hand {h['max_rss_raw']:>12} ratio {j['max_rss_raw'] / max(h['max_rss_raw'], 1):6.3f}")
        else:
            print(f"  {n:<12} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} "
                  f"allocs {j['allocs_per_round']}/{h['allocs_per_round']} heap {j['peak_heap_bytes']}/{h['peak_heap_bytes']}"
                  f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, help=f"source tree at {LAIR_COMMIT}")
    parser.add_argument("--only", choices=("cases", "mutants", "perf", "structure"))
    parser.add_argument("--hand-only", action="store_true")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=700, help="seeded trials across operations")
    parser.add_argument("--rounds", type=int, default=5)
    parser.add_argument("--k", type=int, default=3, help="perf repetitions (alternating hand/Pruv processes)")
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("--rounds must be positive and --random nonnegative")
    if args.hand_only and args.only != "cases":
        parser.error("--hand-only requires --only cases")

    structure()
    if args.only == "structure":
        return 0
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
                    perf_report(exe, backend, CELLS, args)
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
