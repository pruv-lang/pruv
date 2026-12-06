"""Compare the project file input readers with pinned Lair and run mutation and timing smoke lanes."""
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
COMMIT = "8bd72631"
SOURCES = (
    "src/backend/inputs/project-files.ts",
    "src/backend/inputs/common.ts",
    "src/backend/requests/common.ts",
    "src/backend/replace-limits.ts",
)
ID = "abcdef00-1234-abcd-5678-0123456789ab"
SHA = "a1" * 32
SAFE = 2**53 - 1
MUTANTS = {
    "keep ASCII space glob": ("|| a == 32 { return 1; }", "{ return 1; }"),
    "allow empty read path": ("path_ok(ft, folder) && path_ok(pt, path) { return 0; }",
                              "path_ok(ft, folder) && pt && text_ok(path, 4096, true) { return 0; }"),
    "drop budget at the lower bound": ("v >= 1000 && v <= 8000;", "v > 1000 && v <= 8000;"),
    "lower replace match cap": ("if size > 20000 - total", "if size > 19999 - total"),
    "skip last exists item": ("if !text_ok(vec_get::<String>(paths, i), 4096, false)",
                              "if i + 1 < len(paths) && !text_ok(vec_get::<String>(paths, i), 4096, false)"),
    "allow uppercase SHA": ("if !lower_hex(s[i])", "if !lower_hex(s[i]) && s[i] != 65"),
}


def run(command):
    result = subprocess.run(list(map(str, command)), capture_output=True, text=True, timeout=600)
    if result.returncode:
        raise RuntimeError(f"{command}: exit {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result.stdout


def cases(seed, random_count):
    match = dict(line=1, start=0, end=0, text="")
    target = dict(path="p", version=SHA, matches=[match])
    replace = dict(folder="f", mode="apply", query="q", replacement="", targets=[target])
    requests = {
        "list-dir": dict(folder="f", path=""),
        "locate": dict(folder="f", path=""),
        "read-text": dict(folder="f", path="p"),
        "write-text": dict(folder="f", path="p", text="", version=SHA),
        "search": dict(folder="f", query="q"),
        "quick-open": dict(folder="f", query=""),
        "create": dict(folder="f", path="p", dir=False),
        "rename": dict(folder="f", **{"from": "p", "to": "q"}),
        "trash": dict(folder="f", path="p", restoreOp=ID),
        "replace": replace,
        "exists": dict(folder="f", paths=["p"]),
        "scripts": dict(folder="f"),
    }

    def request(kind, fields=None, kd=None):
        return "action", {**requests[kind], "kind": kind, **(fields or {})}, kd


    def units(n, char):
        return {"$units": n, "char": char}

    def boundaries(maximum):
        for n in (0, 1, maximum - 1, maximum, maximum + 1):
            for char in ("x", "é", "한", "😀"):
                yield units(n, char)
        yield from (None, 42, [], {}, "p\0q")

    for invalid in (None, 7, [], {}, {"kind": "toString"}, {"kind": "unknown"}, {"kind": 12}):
        yield "action", invalid
    for record, kind, mask in ((True, 0, 0), (True, 11, 8), (True, -1, 0),
                                (True, 12, 0), (False, 0, 0), (True, 11, -1)):
        yield "action-ok", [record, kind, mask]
    for kind, base in requests.items():
        yield request(kind)
        for key in base:
            yield "action", {"kind": kind, **{name: v for name, v in base.items() if name != key}}
        for key in ("folder", "path", "from", "to"):
            if key in base:
                for value in boundaries(4096):
                    yield request(kind, {key: value})
    for kind, key, maximum in (("search", "query", 1000), ("replace", "query", 1000),
                                ("quick-open", "query", 200), ("replace", "replacement", 10000),
                                ("write-text", "text", 2097152)):
        for value in boundaries(maximum):
            yield request(kind, {key: value})
    yield request("write-text", {"text": "\0"}, "write-nul")
    for version in (SHA, SHA[:-1], SHA + "a", SHA.upper(), SHA + "\n", "g" + SHA[1:], None, "😀" + SHA[1:]):
        yield request("write-text", {"version": version})
        yield request("replace", {"targets": [dict(target, version=version)]})
    for restore in (ID, ID.upper(), ID[:-1], ID + "\n", ID.replace("-", "a", 1), None, 0, ""):
        yield request("trash", {"restoreOp": restore})
    for value in (True, False, 0, 1, "true", None, []):
        yield request("create", {"dir": value})
    for value in (-1, 999, 1000, 1001, 7999, 8000, 8001, 1000.5, "1000", True, None, SAFE, SAFE+1):
        yield "budget", value
        yield request("search", {"budgetMs": value})
        yield request("quick-open", {"budgetMs": value})
    yield request("search", {"budgetMs": 999}, "bad-budget")
    yield request("search", {"include": "src", "exclude": "test", "budgetMs": 1000})
    yield request("trash", {"restoreOp": {"$undefined": True}})

    whitespace = [*range(9, 14), 0x20, 0xA0, 0x1680, *range(0x2000, 0x200B),
                  0x2028, 0x2029, 0x202F, 0x205F, 0x3000, 0xFEFF]
    nonmembers = [0x8, 0xE, 0x1F, 0x21, 0x85, 0x180E, 0x200B, 0x2060, 0xFEFE, 0x1F600]
    yield "glob", {"$undefined": True}
    for value in [*boundaries(2000), "".join(map(chr, whitespace)),
                  *(chr(cp) for cp in whitespace + nonmembers)]:
        yield "glob", value
        yield request("search", {"include": value, "exclude": " **/*.rs "})
        yield request("replace", {"include": "src", "exclude": value})
    for phase in ("preview", "apply", "", "Apply", None, 1):
        yield request("replace", {"mode": phase, "targets": None})
        yield request("replace", {"mode": phase, "targets": []})
    for value in (None, {}, [], [""], [7], ["\0"], ["x"] * 19, ["x"] * 20, ["x"] * 21):
        yield request("exists", {"paths": value})
    for path in boundaries(4096):
        yield request("exists", {"paths": [path]})
    yield request("exists", {"paths": {"$holes": 20, "items": {"19": "p"}}}, "exists-holes")
    yield request("exists", {"paths": {"$holes": 21}})
    yield request("exists", {"paths": {"$holes": 2, "items": {"1": {"$undefined": True}}}},
                  "exists-present-undefined")
    for path in boundaries(4096):
        yield request("replace", {"targets": [dict(target, path=path)]})
    for value in ([], None, 0, {}, {"$holes": 1}, [None], [[]], [dict(target, matches=None)]):
        kd = "target-holes" if value == {"$holes": 1} else None
        yield request("replace", {"targets": value}, kd)
    for n in (1999, 2000, 2001):
        yield request("replace", {"targets": {"$repeat": n, "item": dict(target, matches=[])}})
    for distribution in ([19999], [20000], [20001], [9999, 10000], [10000, 10000], [10000, 10001]):
        yield request("replace", {"targets": {"$targets": distribution}})
    yield request("replace", {"targets": [dict(target, matches={"$holes": 3})]}, "match-holes")
    yield request("replace", {"targets": [{"$array": dict(target, matches=[{"$array": match}])}]}, "array-objects")
    for key in ("line", "start", "end", "text"):
        for value in (boundaries(10000) if key == "text" else (-1, 0, 1, 2, SAFE-1, SAFE, SAFE+1, 1.5, "1", None, True)):
            item = dict(match, **{key: value})
            if key == "start" and isinstance(value, int) and value >= 0:
                item["end"] = SAFE
            yield "match", item
            yield request("replace", {"targets": [dict(target, matches=[item])]})
    for item in (None, [], {}, 0, dict(match, start=2, end=1)):
        yield "match", item
        yield request("replace", {"targets": [dict(target, matches=[item])]})
    arrays = [["p"], [SHA], [1], [1], [0], [0], [""]]
    for missing in range(len(arrays)):
        yield "flat", {"isArray": True, "count": 1,
                       "arrays": [array if i != missing else [] for i, array in enumerate(arrays)]}
    yield "flat", {"isArray": True, "count": -1, "arrays": arrays}
    yield "flat", {"isArray": False, "count": 1, "arrays": arrays}

    rng = random.Random(seed)
    alphabet = ("x", "/", ".", " ", "é", "한", "😀", "\0", "\ufeff", "\u0085")
    for _ in range(random_count):
        kind = rng.choice(tuple(requests))
        key = rng.choice(tuple(requests[kind]))
        value = "".join(rng.choices(alphabet, k=rng.randrange(20)))
        yield request(kind, {key: value})
        yield "glob", value


def prepare(work, args):
    lair = args.lair_copy
    if lair is None:
        lair = work / "lair"
        for source in SOURCES:
            target = lair / source
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(run(["git", "-C", LAIR, "show", f"{COMMIT}:{source}"]), encoding="utf-8")
    fixtures = list(cases(args.seed, args.random))
    fixture = work / "cases.json"
    fixture.write_text(json.dumps(fixtures), encoding="ascii")
    wire = work / "cases.txt"
    judge = [os.getenv("NODE", "node"), HERE / "judge.mjs", lair, fixture]
    run([*judge, "--wire", wire])
    if os.getenv("PROJFILESIN_VALIBOT"):
        print("Valibot cross-check enabled", flush=True)
    return judge, wire, len(fixtures)


def harness():
    return (HERE / "harness.rs").read_text().replace(
        '"hand/projfilesin.rs"', json.dumps(str(HERE / "hand/projfilesin.rs"), ensure_ascii=False)
    )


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
                               harness(), "projfilesin", ["--manifest", str(manifest)])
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
    parser.add_argument("--lair-copy", type=Path, help=f"tree containing the four pinned sources at {COMMIT}")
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
                                   directory, harness(), "projfilesin", flags)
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
