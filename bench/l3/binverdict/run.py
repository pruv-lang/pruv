"""Compare the Lair binary locator decisions on hand Rust and Pruv rs/rust and rs/llvm."""
import argparse
import importlib.util
import itertools
import json
import os
from pathlib import Path
import random
import shutil
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
WORK = HERE / "work"
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
COMMIT = "8bd72631"
SOURCE = Path("src/backend/engine-locate.ts")
RUSTC = shutil.which("rustc") or str(Path.home() / ".cargo/bin/rustc")

MUTANTS = [
    ("native_fold", "js_suffix(native, false)", "js_suffix(native, true)"),
    ("chosen_case_sensitive", "js_suffix(candidate, true)", "js_suffix(candidate, false)"),
    ("first_verdict", "Step { action: 10, index: 0, code: first_verdict }", "Step { action: 10, index: 0, code: verdict }"),
    ("npm_before_launcher", "if has_launcher {\n                    action = 3;", "if has_launcher && !has_npm {\n                    action = 3;"),
    ("dotfile", "dot >= end || pre_dot == 0", "dot >= end"),
    ("win_separator", "win32 && b == 92", "win32 && b == 93"),
    ("exe_case_sensitive", 'ext.hi, ".exe", true', 'ext.hi, ".exe", false'),
    ("no_link", "if cand_is_link {", "if !cand_is_link {"),
]


def lair_copy(supplied):
    if supplied is not None:
        return supplied
    dst = WORK / "lair"
    source = dst / SOURCE
    source.parent.mkdir(parents=True, exist_ok=True)
    with source.open("wb") as out:
        subprocess.run(["git", "-C", LAIR, "show", f"{COMMIT}:{SOURCE}"], stdout=out, check=True)
    return dst


def facts(path, resolved, *, real=True, file=True, link=False, script=False, run=True, direct=False):
    return [path, resolved, real and bool(resolved), file, link, script, run, direct]


def cases(seed, n):
    r = random.Random(seed)
    paths = [
        "", ".", "..", "...", ".../", ".bashrc", ".exe", ".git.txt", "a.", "a..", "a...",
        "a.exe/", "a.exe\\", "a.txt/\\", "a.b/c", "a.b\\c", "a/.x", "a\\..",
        "/", "\\", "/\\/", "C:", "C:..", "C:.x", "c:a.ExE\\", "C:\\.x\\",
        "1:.x", "é:.x", "한글.💡", "💡.exe", "a.K", "a.İ", "a.\u0000", "a.js\n",
        "C:/a/한글.💡\\/", "\\\\server\\share\\a.",
    ]
    for win in (False, True):
        for path in paths:
            yield dict(kind="E", win=win, path=path)
        for path in paths + ["a.EXE", "n.CMD", "n.BaT", "n.PS1", "n.cmd/", "n.PS1\n"]:
            for real, file, link, script, run in itertools.product((False, True), repeat=5):
                yield dict(kind="C", win=win,
                           candidate=facts("pick", path, real=real, file=file, link=link, script=script, run=run))
        for path in ["top.js", "top.JS", "top.cjs", "top.Mjs", "top.mjs", "top.xjs", ".js", "top.js\n", "top.js/"]:
            for acp, direct in itertools.product((False, True), repeat=2):
                yield dict(kind="N", win=win, acp=acp, candidate=facts(path, "path.exe", real=False, direct=direct))
    for binary, explicit, i18n in itertools.product((False, True), repeat=3):
        yield dict(kind="A", binary=binary, explicit=explicit, i18n=i18n)

    miss = facts("miss.exe", "real/miss.exe", real=False, link=True)
    shim = facts("shim.cmd", "real/shim.cmd")
    found = facts("found.cjs", "real/found.txt", direct=True)
    exe = facts("found.exe", "real/found.exe")
    npm_exe = facts("npm.exe", "real/npm.exe")
    for candidate in [
        facts("pick.JS", "real/pick.js", direct=True),
        facts("pick.MJS", "real/pick.js", real=False, direct=True),
        facts("pick.CjS", "real/pick.js", direct=False),
        facts("pick.Js\n", "real/pick.js", direct=True),
        facts("pick", "real/pick"),
        facts("pick.txt", "real/pick.txt"),
        facts("pick.cmd", "real/pick.cmd"),
        facts("pick.exe", "real/pick.exe"),
        facts("pick.exe", "real/pick.exe", run=False),
        facts("pick.exe", "real/pick.exe", real=False),
    ]:
        for launcher, npm, root, win, acp in itertools.product(
            [None, [], [miss], [shim, found, exe], [exe, found]],
            [None, [], [miss], [shim, npm_exe]], (False, True), (False, True), (False, True)
        ):
            yield dict(kind="S", win=win, acp=acp, candidate=candidate, launcher=launcher, npm=npm, root=root)

    def flag():
        return bool(r.getrandbits(1))

    def random_path():
        if r.randrange(4) == 0:
            return "".join(r.choices("ab./\\:C엑💡\n", k=r.randrange(28)))
        return (r.choice(["", "C:", "z:\\", "a/b\\", "/x/", "C:/", "é:"])
                + r.choice(["", ".", "..", "file", ".git", "한글", "💡", ".x."])
                + r.choice(["", ".exe", ".EXE", ".cmd", ".bat", ".PS1", ".js", ".MJS", ".cjs", "..", ".💡"])
                + r.choice(["", "", "", "/", "\\", "/\\", "\n"]))

    def random_facts(path, prefix):
        resolved = prefix + r.choice(["a.exe", "b.EXE/", "p.cmd", "x.Ps1", "y", "z.js", random_path()])
        return [path, resolved, *[flag() for _ in range(6)]]

    def random_list(prefix):
        if not flag():
            return None
        return [random_facts(f"{prefix}{i}/" + random_path(), f"real/{prefix}{i}/") for i in range(r.randrange(5))]

    for _ in range(n):
        path, win, acp = random_path(), flag(), flag()
        yield dict(kind="E", win=win, path=path)
        yield dict(kind="C", win=win, candidate=facts(path, random_path(), real=flag(), file=flag(), link=flag(), script=flag(), run=flag(), direct=flag()))
        yield dict(kind="N", win=win, acp=acp, candidate=random_facts(path, "real/native/"))
        yield dict(kind="A", binary=flag(), explicit=flag(), i18n=flag())
        yield dict(kind="S", win=win, acp=acp, candidate=random_facts("candidate/" + path, "real/candidate/"),
                   launcher=random_list("launcher"), npm=random_list("npm"), root=flag())


def encode(c):
    def token(s):
        return "x" + s.encode().hex()

    def fact(f):
        return [token(f[0]), token(f[1]), *f[2:]]

    def listing(items):
        return [-1] if items is None else [len(items), *(word for f in items for word in fact(f))]

    kind = c["kind"]
    words = [kind]
    if kind == "A":
        words += [c["binary"], c["explicit"], c["i18n"]]
    elif kind == "E":
        words += [c["win"], token(c["path"])]
    else:
        words += [c["win"], c.get("acp", False), *fact(c["candidate"])]
        if kind == "S":
            words += [c["root"], *listing(c["launcher"]), *listing(c["npm"])]
    return " ".join(str(int(w)) if isinstance(w, bool) else str(w) for w in words)


def run(cmd):
    return subprocess.run(cmd, text=True, capture_output=True, check=True, timeout=600).stdout


def hand_runner(harness):
    src = WORK / "hand_main.rs"
    src.write_text(harness)
    exe = WORK / "hand_runner"
    run([RUSTC, "-O", "--edition", "2021", "--cfg", "hand_only", src, "-o", exe])
    print("rustc -O: hand compiled", flush=True)
    return exe


def compare(exe, fixtures, expected, lanes):
    got = run([exe, "cases", WORK / "cases.txt"]).splitlines()
    if len(got) != len(expected):
        raise RuntimeError(f"{len(got)} responses for {len(expected)} cases")
    counts = {lane: 0 for lane in lanes}
    for cs, want, line in zip(fixtures, expected, got):
        fields = line.split("|")
        if len(fields) != len(lanes):
            raise RuntimeError(f"invalid lane response: {line!r}")
        for lane, actual in zip(lanes, fields):
            if want != actual:
                counts[lane] += 1
                if counts[lane] <= 3:
                    print(f"  {lane} DIFF {cs!r}: {want!r} != {actual!r}")
    return counts


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--only", choices=["cases", "mutants", "perf"])
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--random", type=int, default=3000, help="random cases per entry")
    ap.add_argument("--rounds", type=int, default=9)
    ap.add_argument("--sizes", default="10000,1000000", help="medium calls and long path bytes")
    ap.add_argument("--lair-copy", type=Path)
    ap.add_argument("--hand-only", action="store_true", help="run the Node/hand comparison without Pruv")
    args = ap.parse_args()
    if args.hand_only and args.only not in (None, "cases"):
        ap.error("--hand-only supports cases")
    try:
        sizes = [int(v) for v in args.sizes.split(",")]
        if len(sizes) != 2 or min(sizes) < 1 or args.rounds < 1 or args.random < 0:
            raise ValueError
    except ValueError:
        ap.error("expected positive M,L sizes and rounds, and a nonnegative random count")

    WORK.mkdir(exist_ok=True)
    os.environ["TMPDIR"] = str(WORK)
    harness = (HERE / "harness.rs").read_text().replace("@HAND@", str(HERE / "hand/binverdict.rs"))
    failed = False
    if args.only != "perf":
        fixtures = list(cases(args.seed, args.random))
        data = WORK / "cases.json"
        data.write_text(json.dumps(fixtures))
        (WORK / "cases.txt").write_text("".join(encode(c) + "\n" for c in fixtures))
        expected = run(["node", HERE / "judge.mjs", lair_copy(args.lair_copy), data]).splitlines()
        if len(expected) != len(fixtures):
            raise RuntimeError(f"Node returned {len(expected)} responses for {len(fixtures)} cases")
        print(run(["node", HERE / "judge.mjs", "--unicode-sweep"]).strip())
        counts = compare(hand_runner(harness), fixtures, expected, ["hand"])
        print(f"Node vs hand: {len(expected)} cases, {counts['hand']} differences (seed {args.seed})")
        failed = bool(counts["hand"])
        if args.hand_only or failed:
            return int(failed)

    spec = importlib.util.spec_from_file_location("super_common", HERE.parent / "supervisor/common.py")
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    g, _ = common.configure(WORK)

    def build(backend, root, tag):
        out = WORK / tag
        out.mkdir(exist_ok=True)
        manifest = root.with_name("pruv.json")
        compiled = g.compile_pruv("rs", str(root), str(out), backend, ["--manifest", str(manifest)])
        if compiled["rc"]:
            return None, compiled["errors"] or compiled["stderr"]
        extra = []
        if compiled["ll"]:
            extra, err = g.build_llvm_objects(compiled["ll"], "binverdict", str(out))
            if err:
                raise RuntimeError(err)
        src = out / "main.rs"
        src.write_text(harness.replace("@SOL@", compiled["rs"]))
        exe = out / "runner"
        run([g.RUSTC, "-O", "--edition", "2021", src, "-o", exe, *extra])
        return exe, None

    baseline_rust = False
    for _, backend in common.PAIRS:
        if args.only == "mutants" and backend != "rust":
            continue
        exe, error = build(backend, HERE / "root.pruv", f"rs_{backend}")
        if error is not None:
            print(f"rs/{backend}: compile/verify failed: {error}")
            failed = True
            continue
        if args.only != "perf":
            counts = compare(exe, fixtures, expected, ["hand", "pruv"])
            print(f"rs/{backend}: {len(expected)} cases, differences {counts}")
            failed |= any(counts.values())
            baseline_rust |= backend == "rust" and not any(counts.values())
        if args.only in (None, "perf"):
            for line in run([exe, "perf", str(args.rounds), *map(str, sizes)]).splitlines():
                print(f"rs/{backend} {line}")

    if args.only in (None, "mutants") and baseline_rust:
        root = (HERE / "root.pruv").read_text()
        for name, old, new in MUTANTS:
            if root.count(old) != 1:
                raise ValueError(f"mutant {name}: expected exactly one match")
            folder = WORK / "mutants" / name
            folder.mkdir(parents=True, exist_ok=True)
            src = folder / "root.pruv"
            src.write_text(root.replace(old, new))
            shutil.copyfile(HERE / "pruv.json", folder / "pruv.json")
            exe, error = build("rust", src, "mut_" + name)
            if error is not None:
                print(f"mutant {name}: rejected ({error})")
                continue
            counts = compare(exe, fixtures, expected, ["hand", "pruv"])
            print(f"mutant {name}: {counts['pruv']} differences" if counts["pruv"] else f"mutant {name}: SURVIVED")
            failed |= counts["pruv"] == 0
    return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except subprocess.CalledProcessError as exc:
        print(f"{exc}\n{exc.stderr or ''}", file=sys.stderr)
        sys.exit(1)
