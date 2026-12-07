"""Run the edit-drafts Node oracle, Pruv differentials, mutations and smoke cells."""
import argparse
from itertools import product
import json
import os
from pathlib import Path
import random
import shutil
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
WORK = HERE / "work"
COMMIT = "13c1c163"
SOURCE = "src/renderer/edit-drafts.ts"
PIN = HERE / "WORKER_SOURCE_edit-drafts.ts.txt"
RANGES = ((4, 9), (29, 39), (41, 46), (48, 68))
SPEC_EDITS = (("slashed.toLowerCase()", "slashed.replace(/[A-Z]/g, c => c.toLowerCase())"),)

SMOKE_CELLS = (
    ("path_within", "S", 261),
    ("move_drafts", "M", 21),
    ("unsaved_paths", "M", 21),
    ("live_editor_on", "S", 17),
)

MUTANTS = (
    ("collision_append",
     "match vec_at_mut::<Draft>(inout live, k) {\n              Some(r) => { r = move draft; }\n              None => {}\n            }",
     "live = vec_push::<Draft>(move live, move draft);"),
    ("no_delete", "Some(k) => { vec_drain::<Draft>(inout live, k, k + 1); }", "Some(k) => {}"),
    ("dir_prefix", "two >= one || !separator(candidate[two])", "two >= one"),
    ("no_trim", "while end > 0 && separator(path[end - 1])",
     "while end > 0 && false"),
    ("linux_ignored", "  if separator(byte) { return 47; }\n  if !linux && byte >= 65 && byte <= 90",
     "  if separator(byte) { return 47; }\n  if byte >= 65 && byte <= 90"),
    ("name_slash_only", "if separator(path[i])",
     "if path[i] == 47"),
    ("dirty_ignored", "if row.dirty && !has_key(drafts, row.abs)", "if !has_key(drafts, row.abs)"),
    ("draft_key_ignored", "if row.dirty && !has_draft(drafts, row.abs)", "if row.dirty"),
    ("live_prefix", "if path_within(vec_get::<String>(lives, i), abs, false, linux)",
     "if path_within(vec_get::<String>(lives, i), abs, true, linux)"),
)


def pin_lines(name, actual, expected, start):
    if len(actual) != len(expected):
        raise ValueError(f"{name}: line count {len(actual)} != {len(expected)}")
    for line, (a, b) in enumerate(zip(actual, expected), start):
        if a != b:
            raise ValueError(f"{name}:{line}: source line differs from the {COMMIT} pin")


def judge_source(copy):
    excerpt = (HERE / "lair.ts").read_text().splitlines()

    def verify(lines):
        offset = 0
        for lo, hi in RANGES:
            count = hi - lo + 1
            pin_lines(SOURCE, lines[lo-1:hi], excerpt[offset:offset+count], lo)
            offset += count
        if offset != len(excerpt):
            raise ValueError("lair.ts contains lines outside the pinned ranges")

    if PIN.exists():
        verify(PIN.read_text().splitlines())
    if copy:
        verify((copy / SOURCE).read_text().splitlines())
    elif os.environ.get("LAIR_REPO"):
        verify(subprocess.check_output(
            ["git", "-C", os.environ["LAIR_REPO"], "show", f"{COMMIT}:{SOURCE}"], text=True,
        ).splitlines())
    rules = "\n".join(excerpt) + "\n"
    for old, new in SPEC_EDITS:
        if rules.count(old) != 1:
            raise ValueError(f"spec edit is ambiguous: {old}")
        rules = rules.replace(old, new)
    pin_lines("spec.ts", (HERE / "spec.ts").read_text().splitlines(), rules.splitlines(), 1)


def drafts(*keys):
    return [dict(key=key, name=f"old-{i}", text=f"편집 🐈\n{i}", version=str(i))
            for i, key in enumerate(keys)]


def live(abs, dirty, name="열린 편집기"):
    return dict(abs=abs, name=name, dirty=dirty)


def boundaries():
    for linux, directory in product((False, True), repeat=2):
        for a, b in (
            ("", ""), ("", "x"), ("//\\", ""), ("a//", "a"), ("/a", ""), ("a", ""),
            ("C:\\Foo\\", "c:/foo"), ("C:\\Foo\\x", "c:/foo/"), ("a/b", "a"), ("ab", "a"),
            ("/repo2/file", "/repo"), ("a/\n", "a"), ("/한글/🐈", "\\한글\\"),
        ):
            yield ("path_within", a, b, directory, linux)

        for keys, src, dst in (
            ((), "a", "b"),
            (("left", "a", "right"), "a", "b"),
            (("left", "a", "b", "right"), "a", "b"),
            (("b", "left", "a", "right"), "a", "b"),
            (("left", "a", "right"), "a", "a"),
            (("a", "a/b", "right"), "a", "a/b"),
            (("a/b", "a", "a/b/b", "right"), "a", "a/b"),
            (("a\\파일", "a/파일", "outside"), "A//\\", "z/\\"),
            (("/a/🐈", "/a2/keep", "/a/dir/"), "/a/", "\\next\\"),
            (("", "/", "/child", "child"), "/", "\\"),
            (("a///", "z", "left"), "a", ""),
            (("한글/🐈/x", "keep"), "한글/🐈", "새"),
        ):
            yield ("move_drafts", drafts(*keys), src, dst, directory, linux)

    for keys in ((), ("/draft",), ("/draft", "/한글", "")):
        for editors in (
            [],
            [live("/open", False)],
            [live("/open", True)],
            [live("/draft", True)],
            [live("/draft", True), live("/DRAFT", True), live("/open", False),
             live("", True), live("/draft/", True), live("/open", True), live("/open", True)],
        ):
            yield ("unsaved_paths", list(keys), editors)
            yield ("unsaved_files", drafts(*keys), editors)

    for linux in (False, True):
        for editors, abs in (([], ""), ([""], "/"), (["a/b"], "a"),
                             (["x", "C:\\A\\"], "c:/a"), (["a", "b"], "b"), (["a"], "z")):
            yield ("live_editor_on", editors, abs, linux)

    for a, b in (("/Ä", "/ä"), ("/K", "/k"), ("/İ/x", "/i\u0307"), ("/ΟΣ", "/ος")):
        yield ("path_within", a, b, True, False)
        yield ("live_editor_on", [a], b, False)
        yield ("move_drafts", drafts(a, "keep"), b, "new", True, False)


def random_cases(rng, count):
    paths = ("", "/", "\\", "x", "X", "x/a", "x\\a", "x/b", "x/b/a", "x//",
             "x2", "X/한", "x\\🐈", "한글", "a b\t\n", "C:\\Foo\\a")
    for _ in range(count):
        src, dst = rng.choices(paths, k=2)
        directory, linux = rng.choices((False, True), k=2)
        keys = rng.sample(paths, rng.randrange(len(paths) + 1))
        editors = [live(rng.choice(paths), rng.choice((False, True)), f"editor-{i}")
                   for i in range(rng.randrange(12))]
        yield ("path_within", src, dst, directory, linux)
        yield ("move_drafts", drafts(*keys), src, dst, directory, linux)
        yield ("unsaved_paths", keys, editors)
        yield ("unsaved_files", drafts(*keys), editors)
        yield ("live_editor_on", [row["abs"] for row in editors], src, linux)


def judged(cases):
    payload = "".join(json.dumps(c, ensure_ascii=False) + "\n" for c in cases)
    lines = command(["node", HERE / "judge.mjs", HERE], input=payload).splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"Node returned {len(lines)} rows for {len(cases)} cases")
    rows = [tuple(line.split("\t")) for line in lines]
    for case, (_, raw, spec) in zip(cases, rows):
        if raw == spec:
            continue
        if case[0] not in {"path_within", "move_drafts", "live_editor_on"} or case[-1]:
            raise RuntimeError(f"Unexpected oracle difference: {case!r}")
        paths = ([case[1], case[2]] if case[0] == "path_within" else
                 [*case[1], case[2]] if case[0] == "live_editor_on" else
                 [*(row["key"] for row in case[1]), case[2]])
        if all(s.lower() == s.translate(str.maketrans("ABCDEFGHIJKLMNOPQRSTUVWXYZ", "abcdefghijklmnopqrstuvwxyz"))
               for s in paths):
            raise RuntimeError(f"Difference without non-ASCII folding: {case!r}")
    return rows


def command(args, **kwargs):
    return subprocess.run(args, check=True, text=True, capture_output=True, **kwargs).stdout


def harness_source(sol, llvm=False):
    glue = (HERE / ("glue_llvm.rs" if llvm else "glue_rust.rs")).read_text() if sol else ""
    return ((HERE / "harness.rs").read_text().replace("@HAND@", (HERE / "hand/editdrafts.rs").as_posix())
            .replace("@SOL@", str(sol or "unused.rs")).replace("@SOLGLUE@", glue))


def input_file(path, rows):
    path.write_text("".join(line + "\n" for line, _, _ in rows))
    return path


def compare(exe, payload, rows, lane=None):
    got = command([exe, "cases", payload]).splitlines()
    if len(got) != len(rows):
        raise RuntimeError(f"harness returned {len(got)} rows for {len(rows)} cases")
    mismatches = []
    for n, (actual, (inp, _, expected)) in enumerate(zip(got, rows)):
        hand, pruv = actual.split("\t")
        for name, value in (("hand", hand), ("pruv", pruv)):
            if (lane is None or name == lane) and value != expected:
                mismatches.append((n, name, inp, expected, value))
    return mismatches


def configure():
    import importlib.util
    sys.path.insert(0, str(REPO / "tests"))
    import llvm_lto
    spec = importlib.util.spec_from_file_location("super_common", HERE.parent / "supervisor/common.py")
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    g, _ = common.configure(WORK)
    return g, llvm_lto


def build(g, llvm_lto, backend, tag, root=HERE / "root.pruv"):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv("rs", str(root), str(out), backend,
                         ["--manifest", str(root.with_name("pruv.json")), "--proof-cache", str(WORK / "proof"),
                          "--module-cache", str(WORK / "modules")])
    if sol["rc"]:
        return None, sol["errors"] or sol["stderr"]
    extra = []
    if sol["ll"]:
        extra = llvm_lto.bench_link_args(g.CLANG, sol["ll"], REPO / "pruvc/runtime.c", "gen", rustc=g.RUSTC)
    harness = out / "main.rs"
    harness.write_text(harness_source(sol["rs"], bool(sol["ll"])))
    exe = out / "runner"
    command([g.RUSTC, "-O", "--edition", "2021", harness, "-o", exe, *extra])
    return exe, None


def smoke_cases(entry, count):
    if entry == "path_within":
        for n in range(count):
            path = ("A/b\\C/" * 44)[:n]
            target = path.replace("\\", "/").lower()
            if n % 3 == 0:
                target = target[:-1]
            yield (entry, path, target, n % 2 == 0, n % 5 == 0)
        return
    for i in range(count):
        n = i * 20
        if entry == "move_drafts":
            keys = [f"base/{j}" if j % 3 == 0 else f"other/{j}" for j in range(n)]
            yield (entry, drafts(*keys), "base/", "next\\", True, i % 2 == 0)
        elif entry == "unsaved_paths":
            keys = [f"/draft/{j}" for j in range(n)]
            editors = [live(f"/draft/{j}" if j % 2 == 0 else f"/live/{j}", j % 3 != 0)
                       for j in range(n)]
            yield (entry, keys, editors)
        else:
            yield (entry, [f"/repo/{j}" for j in range(i)], f"\\REPO\\{i - 1}", i % 2 == 0)


def perf(exes, args):
    report = []
    for entry, size, count in SMOKE_CELLS:
        rows = judged(list(smoke_cases(entry, count)))
        assert len(rows) == count
        payload = input_file(WORK / f"perf-{entry}.txt", rows)
        lanes = [("hand", exes["rust"], "hand"), ("rs/rust", exes["rust"], "pruv"),
                 ("rs/llvm", exes["llvm"], "pruv")]
        samples = {name: [] for name, _, _ in lanes}
        for rep in range(args.k):
            for name, exe, lane in lanes[rep % 3:] + lanes[:rep % 3]:
                run = command([exe, "perf", payload, str(args.rounds), lane], timeout=60)
                samples[name].append(json.loads(run))
        for name, values in samples.items():
            row = sorted(values, key=lambda v: v["median_ns"])[len(values) // 2].copy()
            row["max_rss_raw"] = max(v["max_rss_raw"] for v in values)
            report.append(dict(row, entry=entry, size=size, count=count, lane=name))
            print(json.dumps(report[-1]), flush=True)
    (WORK / "perf.json").write_text(json.dumps(report, indent=2) + "\n")


def mutants(g, llvm_lto, rows, payload, selected):
    src = (HERE / "root.pruv").read_text()
    report = []
    failed = False
    for name, old, new in MUTANTS:
        if selected and name not in selected:
            continue
        if src.count(old) != 1:
            raise ValueError(f"{name}: mutation anchor is missing or ambiguous")
        directory = WORK / "mutants" / name
        directory.mkdir(parents=True, exist_ok=True)
        root = directory / "root.pruv"
        root.write_text(src.replace(old, new))
        shutil.copyfile(HERE / "pruv.json", directory / "pruv.json")
        exe, err = build(g, llvm_lto, "rust", f"mut-{name}", root)
        if err:
            proof_failed = isinstance(err, list) and bool(err) and all(
                isinstance(e, dict) and e.get("stage") == "verify" for e in err)
            status = "proof-rejected" if proof_failed else "build-error"
        else:
            status = "detected" if compare(exe, payload, rows, "pruv") else "survived"
        report.append(dict(name=name, status=status, diagnostics=err))
        print(f"{name}: {status}", flush=True)
        failed |= status in ("survived", "build-error")
    (WORK / "mutants.json").write_text(json.dumps(report, indent=2) + "\n")
    return failed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("cases", "mutants", "perf", "oracle"))
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=1000)
    parser.add_argument("--rounds", type=int, default=9)
    parser.add_argument("--k", type=int, default=3)
    parser.add_argument("--mutant", action="append", choices=[m[0] for m in MUTANTS])
    parser.add_argument("--lair-copy", type=Path, metavar="DIR")
    args = parser.parse_args()
    if args.rounds < 1 or args.k < 1 or args.random < 0:
        parser.error("rounds and k must be positive and random must be nonnegative")
    WORK.mkdir(exist_ok=True)
    os.environ["TMPDIR"] = str(WORK)
    judge_source(args.lair_copy)
    failed = False
    if args.only != "perf":
        cases = [*boundaries(), *random_cases(random.Random(args.seed), args.random)]
        rows = judged(cases)
        payload = input_file(WORK / "cases.txt", rows)
        differences = [dict(case=case, lair=raw, spec=spec)
                       for case, (_, raw, spec) in zip(cases, rows) if raw != spec]
        (WORK / "known-differences.json").write_text(json.dumps(differences, ensure_ascii=False, indent=2) + "\n")
        print(f"{len(rows)} oracle cases, {len(differences)} LMAPRB-P2 differences", flush=True)
    if args.only == "oracle":
        rustc = os.environ.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
        rs = WORK / "hand.rs"
        rs.write_text(harness_source(None))
        exe = WORK / "hand-runner"
        command([rustc, "--edition", "2021", "--cfg", "hand_only", rs, "-o", exe])
        diffs = compare(exe, payload, rows, "hand")
        for diff in diffs[:10]:
            print(diff)
        print(f"hand: {len(diffs)} mismatches")
        return int(bool(diffs))

    g, llvm_lto = configure()
    backends = ("rust",) if args.only == "mutants" else ("rust", "llvm")
    exes = {}
    for backend in backends:
        exe, err = build(g, llvm_lto, backend, f"rs-{backend}")
        if err:
            raise RuntimeError(f"rs/{backend} baseline: {err}")
        exes[backend] = exe
        if args.only != "perf":
            diffs = compare(exe, payload, rows)
            for diff in diffs[:10]:
                print(diff)
            print(f"rs/{backend}: {len(diffs)} mismatches")
            failed |= bool(diffs)
    if args.only in (None, "mutants") and not failed:
        failed |= mutants(g, llvm_lto, rows, payload, args.mutant)
    if args.only in (None, "perf"):
        perf(exes, args)
    return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except subprocess.CalledProcessError as exc:
        sys.exit(exc.stderr or str(exc))
