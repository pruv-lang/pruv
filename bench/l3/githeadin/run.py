"""Compare githeadin with pinned Lair decisions and run mutation and timing lanes."""
import argparse
import importlib.util
from itertools import product
import json
import os
from pathlib import Path
import random
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
COMMIT = "b7af0679"
SOURCES = ("src/backend/folder-status.ts",)
MUTANTS = {
    "depth off by one": ("depth >= max_depth()", "depth > max_depth()"),
    "reject cap itself": ("size > gitfile_cap()", "size >= gitfile_cap()"),
    "omit CR anchor": (' || at(s, i, "\\r")', ''),
    "shorter ref": ("ref_units <= 255", "ref_units < 255"),
    "shorter slice": ("1024 - count", "1023 - count"),
    "ignore even at top": ("if !top_real_eq_real && ignored_by_top", "if ignored_by_top"),
    "reject uppercase commit": (" && !(c >= 65 && c <= 70)", ""),
}


def run(command):
    result = subprocess.run(list(map(str, command)), capture_output=True, text=True, timeout=120)
    if result.returncode:
        raise RuntimeError(f"{command}: exit {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result.stdout


def cases(seed, random_count):
    yield ("limits",)
    for values in product((0, 1, 62, 63, 64, 65), range(4), (0, 65535, 65536, 65537, 2**32)):
        yield ("walk", *values)
    for flags in product((False, True), repeat=4):
        yield ("key", *flags)

    spaces = list("\t\n\v\f\r \u00a0\u1680\u2028\u2029\u202f\u205f\u3000\ufeff")
    spaces.extend(map(chr, range(0x2000, 0x200B)))
    for w in spaces:
        yield ("gitfile", "gitdir:" + w)
        yield ("gitfile", "gitdir:" + w + "한😀a" + w + " z " + w)
        yield ("head", w + "ref:" + w + "refs/heads/한😀" + w)
        yield ("head", w + "Ab" * 20 + w)
    for prefix, sep, value in product(
        ("", "junk", "gitdir:", "gitdir: foo"), ("\n", "\r", "\r\n", "\u2028", "\u2029"),
        ("", " ", "gitdir:", "gitdir: x", "gitdir:\n  \n漢 😀  "),
    ):
        yield ("gitfile", prefix + sep + value)
    for value in ("", "gitdir:", "gitdir:\n \r\n", " gitdir: x", "gitdir:\n\tx",
                  "gitdir:" + " " * 65529, "x" * 65526 + "\ngitdir: x"):
        yield ("gitfile", value)
    for name in ("", "refs/heads/", "refs/tags/a", "a b", "a\u0085b", "a\u180eb", "a\u200bb",
                 *("한" * n for n in (254, 255, 256)), *("😀" * 127 + "x" * n for n in (0, 1, 2))):
        yield ("head", " \ufeffref:\r\n" + name + "\u00a0")
    for n in (0, 39, 40, 41, 63, 64, 65):
        for c in ("a", "A", "G", "1", "１"):
            yield ("head", c * n)
    for n in (1023, 1024, 1025):
        yield ("head", " " * (n - 40) + "F" * 40)
        yield ("head", " " * (n - 6) + "ref: x" + " junk")
        if n != 1025:
            yield ("head", "\u3000" * (n - 7) + "ref: 😀")
    for s in ("", "/", "worktrees/x", "/worktrees/", "/worktrees/x", "/worktrees/x/",
              "/worktrees/x//", "/worktrees//x", "/worktrees/x/y", "/worktrees/x\n",
              "/worktrees/x\n/", "/worktrees/\u2028", "\\worktrees/x\\", "C:\\worktrees\\x"):
        yield ("worktree", s)
    for win in (False, True):
        for s in ("", ".", "..", "/", "/a", "\\", "\\a", "C:", "C:a", "C:/a", "C:\\a", "한:/a"):
            yield ("absolute", win, s)
        for rel in ("", ".", "..", "../..", "/a//b/.", r"a\..\b", "한/😀", "a/.././b/"):
            yield ("resolve", win, "C:\\a\\b" if win else "/a/b", rel)
    yield ("resolve", True, "C:\\a", "D:/a//../b/")

    rng = random.Random(seed)
    alphabet = spaces + ["a", "0", "한", "😀", "\u0085", "\u180e", "\u200b", "\0", "/", "\\", "gitdir:"]
    for _ in range(random_count):
        noise = "".join(rng.choices(alphabet, k=rng.randrange(40)))
        left = "".join(rng.choices(spaces, k=rng.randrange(12)))
        right = "".join(rng.choices(spaces, k=rng.randrange(12)))
        yield ("gitfile", rng.choice(("", "junk\r", noise + "\u2028")) + "gitdir:" + left + noise + right)
        yield ("gitfile", noise)
        yield ("head", left + rng.choice(("ref:", "ref: refs/heads/", "")) + noise + right)
        yield ("worktree", rng.choice(("/", "\\")) + "worktrees" + rng.choice(("/", "\\")) + noise)
        win = rng.choice((False, True))
        sep = rng.choice(("/", "\\")) if win else "/"
        rel = sep.join(rng.choices((".", "..", "", "xyz", "한", "😀"), k=rng.randrange(1, 12)))
        if win and rel.startswith(("//", "\\\\")):
            rel = rel.lstrip("/\\")
        yield ("resolve", win, "C:\\a\\b" if win else "/a/b", rel)


def prepare(work, args):
    lair = args.lair_copy
    if lair is None:
        lair = work / "lair"
        for source in SOURCES:
            target = lair / source
            target.parent.mkdir(parents=True, exist_ok=True)
            pinned = run(["git", "-C", LAIR, "show", f"{COMMIT}:{source}"])
            target.write_text("".join(pinned.splitlines(keepends=True)[:80]), encoding="utf-8")
    fixtures = list(cases(args.seed, args.random))
    fixture = work / "cases.json"
    fixture.write_text(json.dumps(fixtures), encoding="ascii")
    wire = work / "cases.txt"
    judge = [os.getenv("NODE", "node"), HERE / "judge.mjs", lair, fixture]
    run([*judge, "--wire", wire])
    return judge, wire, len(fixtures)


def harness(backend="rust"):
    source = (HERE / "harness.rs").read_text().replace(
        '"hand/githeadin.rs"', json.dumps(str(HERE / "hand/githeadin.rs"), ensure_ascii=False)
    )
    if backend == "llvm":
        source = source.replace("// @LLVM_TEXT_BYTES@", """
impl TextBytes for sol::pruv_owned::PruvText {
    fn bytes(&self) -> &[u8] { self.as_slice() }
}""")
    return source


def compare(exe, fixture, directory, label, hand_only=False):
    judge, wire, count = fixture
    lanes = ("hand",) if hand_only else ("hand", "pruv")
    outputs = []
    for lane in lanes:
        output = directory / f"{lane}.jsonl"
        output.write_text(run([exe, lane, wire]), encoding="ascii")
        outputs.append(output)
    reports = json.loads(run([*judge, *outputs]))
    differences = []
    for lane, report in zip(lanes, reports):
        differences.append(report["differences"])
        print(f"{label}/{lane}: {count} cases, {differences[-1]} unexplained", flush=True)
        for example in report["examples"]:
            print(json.dumps(example, ensure_ascii=False)[:650])
    return differences


def mutate(common, compiler, compiler_run, work, fixture):
    root = (HERE / "root.pruv").read_text()
    killed = 0
    for index, (name, (before, after)) in enumerate(MUTANTS.items()):
        if root.count(before) != 1:
            raise RuntimeError(f"mutation anchor must be unique: {name}")
        directory = work / f"mutant-{index}"
        directory.mkdir()
        source = directory / "root.pruv"
        source.write_text(root.replace(before, after, 1))
        manifest = directory / "pruv.json"
        shutil.copyfile(HERE / "pruv.json", manifest)
        try:
            exe = common.build(compiler, compiler_run, "rs", "rust", source, directory,
                               harness(), "githeadin", ["--manifest", str(manifest)])
        except RuntimeError as error:
            if "'stage': 'verify'" in str(error) and "timeout" not in str(error).lower():
                print(f"mutant {name}: killed by verifier")
                killed += 1
                continue
            raise
        hand, pruv = compare(exe, fixture, directory, f"mutant {name}")
        killed += int(hand == 0 and pruv > 0)
    print(f"mutants: {killed}/{len(MUTANTS)} killed")
    return killed == len(MUTANTS)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, help=f"tree containing the pinned source at {COMMIT}")
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("--hand-only", action="store_true", help="use rustc and Node only")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=650)
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1:
        parser.error("--random must be nonnegative and --rounds positive")
    if args.hand_only and args.only != "cases":
        parser.error("--hand-only requires --only cases")
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as temp:
        work = Path(temp)
        os.environ["TMPDIR"] = str(work)
        fixture = prepare(work, args) if args.only != "perf" else None
        if args.hand_only:
            main_rs = work / "main.rs"
            main_rs.write_text(harness())
            exe = work / "runner"
            rustc = os.getenv("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
            run([rustc, "--edition", "2021", "-O", "--cfg", "hand_only", main_rs, "-o", exe])
            return int(any(compare(exe, fixture, work, "hand-only", hand_only=True)))

        module = importlib.util.spec_from_file_location("l3_common", HERE.parent / "supervisor/common.py")
        common = importlib.util.module_from_spec(module)
        module.loader.exec_module(common)
        compiler, compiler_run = common.configure(work)
        flags = ["--manifest", str(HERE / "pruv.json")]
        failed = False
        rust_clean = False
        for backend in ("rust",) if args.only == "mutants" else ("rust", "llvm"):
            directory = work / backend
            label = f"rs/{backend}"
            try:
                exe = common.build(compiler, compiler_run, "rs", backend, HERE / "root.pruv",
                                   directory, harness(backend), "githeadin", flags)
                if fixture:
                    clean = not any(compare(exe, fixture, directory, label))
                    failed |= not clean
                    if backend == "rust":
                        rust_clean = clean
                if args.only in (None, "perf"):
                    print(label, flush=True)
                    print(run([exe, "perf", args.rounds]), end="")
            except RuntimeError as error:
                print(f"{label}: {error}", file=sys.stderr)
                failed = True
        if args.only in (None, "mutants"):
            if rust_clean:
                failed |= not mutate(common, compiler, compiler_run, work, fixture)
            else:
                print("mutants: blocked by rs/rust baseline", file=sys.stderr)
                failed = True
        return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
