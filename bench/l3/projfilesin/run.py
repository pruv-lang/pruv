"""Compare the project file input readers with pinned Lair and run mutation and timing smoke lanes."""
import argparse
import hashlib
import importlib.util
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
LAIR = Path(os.environ.get("LAIR_REPO", Path.home() / "Projects/lair"))
LAIR_COMMIT = "dc75b4738"
RANGES = [
    ("src/backend/requests/common.ts", 71, 71, "183ae81f8d47c853975466302679e53398a8a480e5c5627408e88e64cdec1cc3"),
    ("src/backend/inputs/common.ts", 89, 91, "ad73dcb4400823c5b5ab69dd5c680237e3ba53e5e80fdb3519c25401c056afac"),
    ("src/backend/inputs/common.ts", 94, 94, "747c1421c69404edb154fe82145e8701b4dd90a66d1f16093124b66ab940cb71"),
    ("src/backend/inputs/common.ts", 115, 115, "c7e9a243405a3277521f370d9618344dac83266bef79a87fcbffc5ae318d92c4"),
    ("src/backend/inputs/common.ts", 123, 123, "13fe36f036d51d75f65eb166ca8d71f2483eb8b4d431b80e6cd9532190f88dff"),
    ("src/backend/replace-limits.ts", 3, 6, "6035adbbb4c2068c785d96c319793d564844ce70264fe0d844e86fe0148c5d55"),
    ("src/backend/inputs/project-files.ts", 9, 147, "dd35324e6f9ffab89f9f2de4d546c7903994194f11cd99da9222efcb2d9254b9"),
]
ID = "abcdef00-1234-abcd-5678-0123456789ab"
SHA = "a1" * 32
SAFE = 2**53 - 1
MUTANTS = {
    "keep ASCII space glob": ("|| a == 32 { return 1; }", "{ return 1; }"),
    "allow empty read path": ("if path_ok(folder) && path_ok(path) { return true; }",
                              "if path_ok(folder) && field_ok(path, 4096, true) { return true; }"),
    "drop budget at the lower bound": ("{ return v >= 1000 && v <= 8000; }", "{ return v > 1000 && v <= 8000; }"),
    "lower replace match cap": ("if size > 20000 - total", "if size > 19999 - total"),
    "skip last exists item": ("if !text_ok(vec_get::<String>(list.paths, i64(i)), 4096, false)",
                              "if i + 1 < len(list.paths) && !text_ok(vec_get::<String>(list.paths, i64(i)), 4096, false)"),
    "allow uppercase SHA": ("if !lower_hex(c) { return false; }", "if !lower_hex(c) && c != 65 { return false; }"),
    "apply_without_targets": ("if count > 2000 || len(targets) < count { return false; }",
                              "if count > 2000 { return false; }\n    if len(targets) < count { return true; }"),
    "exists_cap": ("if list.count > 20 || !path_ok(folder)", "if list.count > 21 || !path_ok(folder)"),
    "match_end_before_start": ("&& end >= start && end <= 9007199254740991;", "&& end >= 0 && end <= 9007199254740991;"),
    "restore_wrong_ok": ("GlobField::Wrong => { return None; }\n        GlobField::Absent",
                         "GlobField::Wrong => { return Some(false); }\n        GlobField::Absent"),
    "kind_scripts_dropped": ('    if string_eq(s, "scripts") { return Some(FileKind::Scripts); }\n', ""),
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
    for name, ok in (("list-dir", True), ("scripts", True), ("unknown", True),
                     ("", True), (7, True), ("scripts", False)):
        yield "action-ok", [name, ok]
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
    good = dict(path="p", version=SHA, matches=[match])
    for count, targets in (
            (1, []), (2, [good]), (2001, []),
            (1, [dict(good, path="\0")]), (1, [dict(good, version="")]),
            *((1, [dict(good, matches=[dict(match, **{key: value})])])
              for key, value in (("line", -1), ("start", -1), ("end", -1), ("text", "\0")))):
        yield "short", dict(count=count, targets=targets)

    rng = random.Random(seed)
    alphabet = ("x", "/", ".", " ", "é", "한", "😀", "\0", "\ufeff", "\u0085")
    for _ in range(random_count):
        kind = rng.choice(tuple(requests))
        key = rng.choice(tuple(requests[kind]))
        value = "".join(rng.choices(alphabet, k=rng.randrange(20)))
        yield request(kind, {key: value})
        yield "glob", value


def fixed_cases():
    """Edges listed for the dc75b4738 re-pin, counted apart from the generated cases."""
    match = dict(line=1, start=0, end=0, text="")
    target = dict(path="p", version=SHA, matches=[match])
    replace = dict(kind="replace", folder="f", mode="apply", query="q", replacement="", targets=[target])
    search = dict(kind="search", folder="f", query="q")
    quick = dict(kind="quick-open", folder="f", query="")
    read = dict(kind="read-text", folder="f", path="p")
    write = dict(kind="write-text", folder="f", path="p", text="", version=SHA)
    trash = dict(kind="trash", folder="f", path="p")
    exists = dict(kind="exists", folder="f", paths=["p"])

    def put(base, **fields):
        return "action", {**base, **fields}

    def units(n):
        return {"$units": n, "char": "x"}

    # only U+0000 rejects among the C0 controls
    for code in range(32):
        value = "a" + chr(code) + "b"
        yield put(read, folder=value)
        yield put(read, path=value)
        yield put(search, query=value)
        yield put(replace, replacement=value)
        yield put(search, include=value)
        yield put(write, text=value)
    yield put(read, folder="")
    yield put(read, path="")
    yield put(search, query="")
    yield put(quick, query="")
    yield put(search, include="")
    for n in (4096, 4097):
        yield put(read, folder=units(n))
        yield put(read, path=units(n))
    for n in (1000, 1001):
        yield put(search, query=units(n))
    for n in (200, 201):
        yield put(quick, query=units(n))
    for n in (2000, 2001):
        yield put(search, include=units(n))
    for n in (10000, 10001):
        yield put(replace, replacement=units(n))
    for glob in (" ", "a", "\u3000"):
        yield "glob", glob
        yield put(search, include=glob)
    for value in (999, 1000, 8000, 8001, 1500.5, "1500"):
        yield put(search, budgetMs=value)
        yield put(quick, budgetMs=value)
    yield "action", trash
    for value in (None, ID, "bad"):
        yield put(trash, restoreOp=value)
    for mode in ("preview", "apply", "Apply"):
        yield put(replace, mode=mode)
    yield "action", {k: v for k, v in replace.items() if k != "mode"}
    empty = dict(target, matches=[])
    for targets in (None, {}, [], {"$repeat": 2000, "item": empty}, {"$repeat": 2001, "item": empty},
                    {"$holes": 2, "items": {"0": target}}, [target, 7], [7, target]):
        yield put(replace, targets=targets)
    for total in (20000, 20001):
        yield put(replace, targets={"$targets": [total - 1, 1]})
    for fields in (dict(line=0), dict(start=-1), dict(start=2, end=1), dict(line=SAFE), dict(line=SAFE + 1),
                   dict(start=SAFE, end=SAFE), dict(end=SAFE + 1), dict(text=units(10000)), dict(text=units(10001))):
        yield "match", dict(match, **fields)
        yield put(replace, targets=[dict(target, matches=[dict(match, **fields)])])
    for paths in ([], ["p"] * 20, ["p"] * 21, {"$holes": 3, "items": {"0": "p"}}, [7], ["p", 7]):
        yield put(exists, paths=paths)
    yield put(write, version="A" + SHA[1:])
    yield put(replace, targets=[dict(target, version="A" + SHA[1:])])
    for n in (2097152, 2097153):
        yield put(write, text=units(n))
    for kind in ("unknown", 7):
        yield "action", dict(read, kind=kind)


def judged_source(lair):
    """The judged lines, each range asserted by number and sha256."""
    parts, count = [], 0
    for source, first, last, digest in RANGES:
        lines = (lair / source).read_text(encoding="utf-8").split("\n")
        text = "\n".join(lines[first - 1:last])
        if hashlib.sha256(text.encode()).hexdigest() != digest:
            raise RuntimeError(f"{source} {first}-{last} does not match {LAIR_COMMIT}")
        parts.append(text)
        count += last - first + 1
    print(f"source: {count} lines in {len(RANGES)} ranges match {LAIR_COMMIT} (number, sha256)")
    return "\n".join(parts) + "\n"


def prepare(work, args):
    lair = args.lair_copy
    if lair is None:
        lair = work / "lair"
        for source in sorted({entry[0] for entry in RANGES}):
            target = lair / source
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(run(["git", "-C", LAIR, "show", f"{LAIR_COMMIT}:{source}"]), encoding="utf-8")
    judged = work / "judged.ts"
    judged.write_text(judged_source(lair), encoding="utf-8")
    generated = list(cases(args.seed, args.random))
    added = list(fixed_cases())
    fixtures = generated + added
    print(f"cases: {len(generated)} generated + {len(added)} fixed", flush=True)
    fixture = work / "cases.json"
    fixture.write_text(json.dumps(fixtures), encoding="ascii")
    wire = work / "cases.txt"
    judge = [os.getenv("NODE", "node"), HERE / "judge.mjs", judged, fixture]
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


def function_body(source, name):
    """The braces of fn `name`, contract lines removed."""
    start = re.search(rf"^(?:pub )?fn {name}\b", source, re.M).start()
    text = re.sub(r"(?m)^\s*(?:requires|ensures|invariant|decreases)\b.*$", "", source[start:])
    depth = 0
    for i, char in enumerate(text):
        if char == "{":
            depth += 1
        elif char == "}":
            depth -= 1
            if depth == 0:
                return text[text.index("{"):i + 1]
    raise RuntimeError(f"no body: {name}")


def structure():
    """root.pruv against the hand Rust: the same types (with variant names) and fns in the same order, and per fn the
    same count of loops, ifs, matches, equality tests, pushes and set inserts."""
    hand = re.sub(r"//[^\n]*", "", (HERE / "hand/projfilesin.rs").read_text())
    root = re.sub(r"(?m)^\s*//[^\n]*", "", (HERE / "root.pruv").read_text())

    def types(source):
        found = re.findall(r"^(?:pub )?(struct|enum) (\w+) \{(.*?)\}", source, re.M | re.S)
        return [(kind, name, [re.sub(r"^pub ", "", m.strip()).split(":")[0] for m in re.sub(r"\([^)]*\)", "", body).split(",") if m.strip()])
                for kind, name, body in found]

    def fns(source):
        return re.findall(r"^(?:pub )?fn (\w+)", source, re.M)

    def counts(body, patterns):
        return tuple(len(re.findall(pattern, body)) for pattern in patterns)

    diffs = 0
    if types(hand) != types(root):
        diffs += 1
        print(f"types differ:\n  hand {types(hand)}\n  root {types(root)}")
    if fns(hand) != fns(root):
        diffs += 1
        print(f"fns differ:\n  hand {fns(hand)}\n  root {fns(root)}")
    shared = (r"\bwhile\b", r"\bif\b", r"\bmatch\b")
    for name in fns(hand):
        if name not in fns(root):
            continue
        h = counts(function_body(hand, name), (*shared, r"==|!=", r"\.push\(", r"\.insert\("))
        r = counts(function_body(root, name), (*shared, r"==|!=|\bstring_eq\(", r"\bvec_push::", r"\bset_insert::"))
        if h != r:
            diffs += 1
            print(f"  {name}: loops/ifs/matches/eq/pushes/inserts hand {h}, root {r}")
    print(f"structure diff vs hand: {diffs} ({len(fns(hand))} fns, {len(types(hand))} types)")
    return diffs == 0


def memory(exe, label, lane):
    """allocations and peak heap bytes of ten calls of one cell, and the max RSS (KB) of that process"""
    process = subprocess.Popen([str(exe), "mem", label, lane], stdout=subprocess.PIPE, text=True)
    allocs, peak = process.stdout.read().split()
    _, status, usage = os.wait4(process.pid, 0)
    process.returncode = os.waitstatus_to_exitcode(status)
    if process.returncode:
        raise RuntimeError(f"mem {label} {lane}: exit {process.returncode}")
    rss = usage.ru_maxrss // 1024 if sys.platform == "darwin" else usage.ru_maxrss
    return f"allocs {allocs} peak {peak} B rss {rss} KB"


def perf(exe, rounds):
    print(run([exe, "perf", rounds]), end="")
    for label in ("text_ok L", "targets M", "scripts tiny", "search tiny"):
        for lane in ("hand", "pruv"):
            print(f"{label:16} {lane}: {memory(exe, label, lane)}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, help=f"tree containing the pinned sources at {LAIR_COMMIT}")
    parser.add_argument("--only", choices=("cases", "mutants", "perf", "structure"))
    parser.add_argument("--hand-only", action="store_true", help="use rustc and Node only")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=250)
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.only == "structure":
        return int(not structure())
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
        failed = args.only is None and not structure()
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
                    perf(exe, args.rounds)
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
