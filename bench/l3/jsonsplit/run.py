"""Compare JSON array boundary scans with Lair and run mutation and timing smoke tests."""
import argparse
import importlib.util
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
LAIR = Path("/Users/spica4345/Projects/lair")
COMMIT = "7ef7449c"
SOURCE = Path("src/backend/migrate/json-array-stream.ts")
LIMIT = 33554432
MUTANTS = {
    "reject the exact byte limit": ("if state.size > max_bytes {", "if state.size >= max_bytes {"),
    "ignore a trailing comma": ("if state.after_comma {", "if false {"),
    "ignore string escape markers": ("else if b == 92 {", "else if b == 0 {"),
    "skip any three-byte prefix beginning with EF": (
        "n >= 3 && chunk[0] == 239 && chunk[1] == 187 && chunk[2] == 191",
        "n >= 3 && chunk[0] == 239",
    ),
}


def run(command):
    result = subprocess.run(list(map(str, command)), capture_output=True, text=True, timeout=600)
    if result.returncode:
        raise RuntimeError(f"{command}: exit {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result.stdout


def prepare(work, args):
    lair = args.lair_copy
    if lair is None:
        lair = work / "lair"
        target = lair / SOURCE
        target.parent.mkdir(parents=True)
        target.write_bytes(subprocess.check_output(
            ["git", "-C", str(LAIR), "show", f"{COMMIT}:{SOURCE}"]
        ))
    fixtures = list(cases(args.seed, args.random))
    fixture = work / "cases.json"
    wire = work / "cases.txt"
    fixture.write_text(json.dumps(fixtures), encoding="ascii")
    wire.write_text("".join(
        " ".join([str(case["max"]), *(chunk or "-" for chunk in case["chunks"])]) + "\n"
        for case in fixtures
    ), encoding="ascii")
    return lair, fixture, wire, len(fixtures)


def cases(seed, random_count):
    rng = random.Random(seed)
    bom = b"\xef\xbb\xbf"
    escaped = json.dumps(['quote " slash \\ comma , brackets []{}', {"key": ["한😀"]}],
                         ensure_ascii=False).encode()
    corpus = [
        b"", b" \t\r\n", b"[]", b"[ \t]", b"[1]garbage", b"[\ttrue , false\r,\nnull]",
        b"[,]", b"[,,2,,]", b"[null,]", b"[bad,01,1e999,-0]", b"[12345,123456]",
        b"[  \"abc\" , \"abc\", \"abcdef\" ]", b"[[[[{\"a\":[1,2]}]]]],{}]",
        b"[[" + b"[" * 64 + b"0" + b"]" * 65 + b"]", b"[{],0]", b"[}",
        b"{}", b" \ntrue", b"[1,2", b"[1,", b"[", b'["\\', b'[{"a":[1]',
        b'["\xff","a"]', b"[\x00,2]", escaped, bom + b"[1]", bom, b"\xef\xbb\x00[1]",
        b" " + bom + b"[]", b"[" + bom + b"1]",
    ]

    def case(label, max_bytes, chunks):
        return dict(label=label, max=max_bytes, chunks=[chunk.hex() for chunk in chunks])

    def partition(data):
        chunks = [b""] if rng.randrange(2) else []
        at = 0
        while at < len(data):
            end = at + rng.randint(1, 8)
            chunks.append(data[at:end])
            if rng.randrange(3) == 0:
                chunks.append(b"")
            at = end
        return chunks

    for index, data in enumerate(corpus):
        for limit in (0, 1, 5, LIMIT):
            yield case(f"fixture {index}, unsplit", limit, [data])
            for at in range(len(data) + 1):
                yield case(f"fixture {index}, split {at}", limit, [data[:at], b"", data[at:]])
            yield case(f"fixture {index}, random split", limit, partition(data))
    yield case("no chunks", LIMIT, [])
    yield case("chunks after closing", LIMIT, [b"[1]", b"", bom, b"[,anything"])
    yield case("chunks after failure", LIMIT, [b"!", b"", bom, b"[1]"])

    tokens = (b"[", b"]", b"{", b"}", b",", b" ", b"\r", b'"', b"\\",
              b"0", b"12345", b"true", b"null", b'"[,]"', b"\xff")
    values = [None, True, -17, [1, "x"], {"a": "]}\\"}, '",[]é😀']
    for index in range(random_count):
        if index % 3 == 0:
            data = json.dumps(rng.choices(values, k=rng.randrange(10)), ensure_ascii=False).encode()
        else:
            data = b"[" + b"".join(rng.choices(tokens, k=rng.randrange(28))) + b"]"
        if rng.randrange(5) == 0:
            data = rng.choice((bom, b"!", b"\t")) + data
        if rng.randrange(4) == 0:
            data = data[:rng.randrange(len(data) + 1)]
        yield case(f"random {index}", rng.choice((0, 1, 5, 12, LIMIT)), partition(data))


def harness(backend):
    template = (HERE / "harness.rs").read_text()
    replacements = {
        "@SOL_SPLIT@": "sol::pruv_elements::Split" if backend == "llvm" else "sol::Split",
        "@SOL_NEW@": ("copy_split!(SolSplit, sol::new_split())" if backend == "llvm"
                      else "sol::new_split()"),
        "@SOL_END@": ("sol::end_of_input(copy_split!(sol::Split, s))" if backend == "llvm"
                      else "sol::end_of_input(s)"),
    }
    template = template.replace('"hand/jsonsplit.rs"', json.dumps(str(HERE / "hand/jsonsplit.rs")))
    for before, after in replacements.items():
        template = template.replace(before, after)
    return template


def compare(exe, fixture, directory, label, hand_only=False):
    lair, spec, wire, count = fixture
    outputs = []
    for lane in ("hand",) if hand_only else ("hand", "pruv"):
        output = directory / f"{lane}.jsonl"
        output.write_text(run([exe, lane, wire]), encoding="ascii")
        outputs.append(output)
    command = [os.getenv("NODE", "node"), HERE / "judge.mjs", lair, spec, *outputs]
    reports = json.loads(run(command))
    differences = []
    for lane, report in zip(("hand", "pruv"), reports):
        differences.append(report["differences"])
        print(f"{label}/{lane}: {count} cases, {differences[-1]} differences", flush=True)
        for example in report["examples"]:
            print(example)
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
                               harness("rust"), "jsonsplit", ["--manifest", str(manifest)])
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
    parser.add_argument("--lair-copy", type=Path, help=f"tree containing {SOURCE} at {COMMIT}")
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("--hand-only", action="store_true", help="use rustc and Node only")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=250)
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
            main_rs.write_text(harness("rust"))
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
                                   directory, harness(backend), "jsonsplit", flags)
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
