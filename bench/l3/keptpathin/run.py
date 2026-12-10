"""Compare keptpathin with pinned Lair decisions and run mutation and timing lanes."""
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
SOURCES = ("src/backend/kept-files.ts", "src/backend/temp-area.ts")
MUTANTS = {
    "allow trailing dot": (" || id[i64(n - 1)] == 46", ""),
    "allow COM1": ("c >= 49 && c <= 57", "c >= 50 && c <= 57"),
    "allow uppercase blob": ("lower_hex(u8(blob[i64(i)]))", "lower_hex(lower(u8(blob[i64(i)])))"),
    "require lowercase UUID": ("lower_hex(lower(c))", "lower_hex(c)"),
    "allow Git component": (' ||\n        (end - start == 4 && ascii_at(path, start, ".git", true))', ""),
    "reject on missing parent": ("if fact == 2 { return 0; }", "if fact == 2 { return 1; }"),
    "allow same directory": ("n == 2 || u8(rel[2]) == separator", "n > 2 && u8(rel[2]) == separator"),
    "drop at equality": ("size > turn_left(used)", "size >= turn_left(used)"),
}


def run(command):
    result = subprocess.run(list(map(str, command)), capture_output=True, text=True, timeout=120)
    if result.returncode:
        raise RuntimeError(f"{command}: exit {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result.stdout


def cases(seed, random_count):
    yield ("limits",)
    for n in (0, 199, 200, 201, 2**32):
        yield ("path-limit", n)
    cap = 64 * 1024 * 1024
    for used in (0, 1, cap - 1, cap, cap + 1, 2**53 - 1):
        yield ("turn-left", used)
        for size, limited in product({0, 1, cap, max(0, cap - used), max(0, cap - used + 1)}, (False, True)):
            yield ("over-limit", size, used, limited)
    for n in range(5):
        for facts in product(range(4), repeat=n):
            yield ("walk", *facts)
    yield ("walk", *([0] * 2048), 2, 1)

    for value in ("", ".", "-", "_", "0", "a", "a..b", "a.", ".a", "a\n", "a\0", "a b",
                  "CON", "cOn.tmp", "prn", "AUX", "NuL.txt", "Console", "con_x", "com0",
                  "COM1", "lPt9.log", "lpt0", "LPT10", "com1z", "İ", "K", "ſ", "１",
                  *("x" * n for n in (255, 256, 131072))):
        yield ("id", value)
    for name in ("con", "prn", "aux", "nul", *(f"com{i}" for i in range(1, 10)),
                 *(f"lpt{i}" for i in range(1, 10))):
        for suffix in ("", ".txt", "_", "x"):
            yield ("id", name.upper() + suffix)
    for n, c in product((0, 63, 64, 65), ("0", "a", "f", "G", "A", "é")):
        yield ("blob", c * n)
    yield ("blob", "a" * 64 + "\n")

    uuid = "abcd1234-00fe-51a0-899a-112233445566"
    for value in ("", uuid, uuid.upper(), uuid[:-1], uuid + "0", uuid + "\n",
                  uuid.replace("-", ""), uuid.replace("-", "_"), "g" + uuid[1:]):
        yield ("uuid", value)
    for i in range(len(uuid)):
        yield ("uuid", uuid[:i] + ("0" if uuid[i] == "-" else "-") + uuid[i + 1:])

    for win in (False, True):
        for value in ("", ".", "..", "...", "a/../b", "a//b", "a/./b/", "a/",
                      "/Work", "/Work/.", "/Work/leaf", "/work/leaf", "/Workspace/leaf",
                      "/Work/./nested/leaf", "/outside", "/.git/leaf", ".GIT", "x/.git/y",
                      "a\0b", r"a\..\b", r"a\.Git\b", r"a\.\b", r"a\b", r"\Work\leaf",
                      "한/😀", ".gİt/x", ".Kit/x", "x/.gitx", "x/.git\\y",
                      "deep//./" * 2048 + "leaf", "x" * 131072):
            yield ("relative", "/Work", value, win)
        for value in ("", ".", "..", "...", "../", "../x", r"..\x", "..//x", "/", "/x",
                      "\\", r"\x", "C:/", "C:", "c:a", "c:\\x", "1:/x", "한:/x", r"\\host\share"):
            yield ("below", value, win)
        yield ("relative", "/", "/leaf", win)
        yield ("relative", "/a/b", "/a/bc/leaf", win)
        yield ("relative", "/a/b", "/a//b/leaf", win)

    rng = random.Random(seed)
    for _ in range(random_count):
        good = "abcXYZ012_-.79"
        noise = good + "/\\\0İ한😀 \n"
        chars = rng.choice((good, noise))
        yield ("id", "".join(rng.choices(chars, k=rng.randrange(80))))
        blob = "".join(rng.choices("0123456789abcdef", k=64))
        yield ("blob", blob if rng.randrange(2) else blob[:63] + rng.choice(noise))
        i = rng.randrange(len(uuid))
        value = uuid if rng.randrange(2) else uuid[:i] + rng.choice(noise) + uuid[i + 1:]
        yield ("uuid", value.upper() if rng.randrange(2) else value)
        win = rng.choice((True, False))
        prefix = rng.choice(("", "/Work/", "/Other/"))
        parts = ("a", "Ab", ".", "..", "..x", ".GIT", "x\0y", "") + (() if win and prefix else ("한", "😀"))
        pieces = rng.choices(parts, k=rng.randrange(1, 12))
        value = prefix + pieces[0] + "".join(rng.choice("/\\") + p for p in pieces[1:])
        if not prefix:
            value = value.lstrip("/\\")
        yield ("relative", "/Work", value, win)
        yield ("below", value, win)
        yield ("walk", *rng.choices(range(4), k=rng.randrange(20)))


def prepare(work, args):
    lair = args.lair_copy
    if lair is None:
        lair = work / "lair"
        for source in SOURCES:
            target = lair / source
            target.parent.mkdir(parents=True, exist_ok=True)
            pinned = run(["git", "-C", LAIR, "show", f"{COMMIT}:{source}"])
            target.write_text(pinned, encoding="utf-8")
    fixtures = list(cases(args.seed, args.random))
    fixture = work / "cases.json"
    fixture.write_text(json.dumps(fixtures), encoding="ascii")
    wire = work / "cases.txt"
    judge = [os.getenv("NODE", "node"), HERE / "judge.mjs", lair, fixture]
    run([*judge, "--wire", wire])
    return judge, wire, len(fixtures)


def harness(backend="rust"):
    source = (HERE / "harness.rs").read_text().replace(
        '"hand/keptpathin.rs"', json.dumps(str(HERE / "hand/keptpathin.rs"), ensure_ascii=False)
    )
    if backend == "llvm":
        source = source.replace("// @LLVM_TEXT_BYTES@", """
impl TextBytes for sol::pruv_owned::PruvText {
    fn text_bytes(&self) -> &[u8] { self.as_slice() }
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
        print(f"{label}/{lane}: {count} cases, {differences[-1]} unexplained, "
              f"{report['knownDifferences']} known differences", flush=True)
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
                               harness(), "keptpathin", ["--manifest", str(manifest)])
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
                                   directory, harness(backend), "keptpathin", flags)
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
