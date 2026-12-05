"""Check LMAP-HP against pinned Lair source, or run an explicit performance smoke."""
import argparse
import importlib.util
import json
import random
import re
from pathlib import Path
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
WORK = HERE / "work"
ROOT = HERE / "root.pruv"
MANIFEST = HERE / "pruv.json"
HAND = HERE / "hand/browargs.rs"
LAIR = Path("/Users/spica4345/Projects/lair")
PIN = "9f9b2ef1"
UUID = "01234567-abCD-9876-ABcd-0123456789ef"

# Each object fixture supplies a valid baseline, then changes one or more fields.
OBJECTS = [
    ("codeInput", {"source": "text", "text": "", "tabId": "", "itemId": "", "username": "", "origin": ""},
     {"source": ["tab", "file", "TEXT", ""], "text": 4096, "tabId": 200, "itemId": 200,
      "username": 256, "origin": 2048}),
    ("profileInput", {"values": {"k": ""}, "label": "", "id": "", "rev": 0},
     {"values": [[], {}, {str(i): "" for i in range(32)}, {str(i): "" for i in range(33)},
                 {"k": 4}, {"k": "", "late": False}],
      "label": 400, "id": 200, "rev": [-1, 1.25, 2**64, -(2**64)]}),
    ("importInput", {"source": {"kind": "browser", "browserId": "", "profileId": ""},
                     "passwords": False, "cookies": True, "conflict": "skip", "primaryPassword": ""},
     {"source.kind": ["file", ""], "source.browserId": 2000, "source.profileId": 2000,
      "source.token": 200, "passwords": [True, False, 0], "cookies": [True, False, 1],
      "conflict": ["skip", "overwrite", "replace"], "primaryPassword": 1024}),
    ("importInput", {"source": {"kind": "file", "token": "", "browserId": 7},
                     "passwords": True, "cookies": False, "conflict": "overwrite"},
     {"source.token": 200, "source": [False, [], {}, {"kind": 1}]}),
    ("historyQueryOf", {"viewer": UUID, "query": "", "who": "all", "offset": 0, "limit": 100, "id": ""},
     {"viewer": [UUID, UUID + "\n", UUID.upper(), "", UUID[:8] + "_" + UUID[9:]],
      "query": 4096, "who": ["all", "user", "agent", "ALL", "hour"], "offset": [0, -1, 0.5, 2**64, -(2**64)],
      "limit": [-1, 0, 99, 100, 101, 1.5, 2**64], "id": 200}),
    ("historyTargetOf", {"range": "all", "who": "user"},
     {"ids": [[], [""], ["a"], ["a", False], [None], "x", ["x"] * 10_000, ["x"] * 10_001],
      "range": ["hour", "day", "week", "month", "all", "user"], "who": ["all", "user", "agent", "hour"]}),
    ("bookmarkActionOf", {"action": "add", "url": "x", "title": ""},
     {"action": ["add", "ADD", "invalid"], "url": 8192, "title": 300}),
    ("bookmarkActionOf", {"action": "update", "id": "x", "title": "", "url": "x"},
     {"id": 200, "title": 300, "url": 8192}),
    ("bookmarkActionOf", {"action": "remove", "id": "x", "title": False, "url": ""},
     {"id": 200, "title": [None], "url": [False]}),
]

MISSING = object()
WRONG = [MISSING, None, False, 7, [], {}]


def utf16_edges(limit):
    yield ""
    for n in (limit - 1, limit, limit + 1):
        for char in ("a", "é", "한", "😀", "\ud800", "\udc00"):
            width = 2 if ord(char) > 0xffff else 1
            yield char * (n // width) + "x" * (n % width)


def change(obj, field, value):
    head, dot, tail = field.partition(".")
    obj = dict(obj) if isinstance(obj, dict) else {}
    if dot:
        obj[head] = change(obj.get(head, {}), tail, value)
    elif value is MISSING:
        obj.pop(head, None)
    else:
        obj[head] = value
    return obj


def fixtures(seed, random_count):
    rng = random.Random(seed)
    rows = []
    for op, baseline, fields in OBJECTS:
        rows += [[op, baseline], [op, None], [op, []], [op, {}]]
        for field, options in fields.items():
            variants = list(utf16_edges(options)) if isinstance(options, int) else options
            rows += [[op, change(baseline, field, x)] for x in [*WRONG, *variants]]
        # Simultaneous wrong fields exercise precedence in the source.
        for first, second in zip(fields, list(fields)[1:]):
            rows.append([op, change(change(baseline, first, None), second, None)])
    rows += [["profileInput", {"label": "", "values": {"a": "", "z": s}}] for s in utf16_edges(1000)]
    rows += [["ids", [s]] for s in utf16_edges(200)]
    rows += [["ids", v] for v in ([], [0], ["x", ""], ["x"] * 9_999, ["x"] * 10_000, ["x"] * 10_001)]
    rows += [["strings", v] for v in (None, [], [""], ["😀"], [0], ["", False], [""] * 499, [""] * 500, [""] * 501)]
    rows += [["fill", n, on] for n in (-1, 0, 29, 30, 31, 1.5, "0", None)
             for on in ([], None, [0, 29], [30], [-1], [1.5], [None], [0] * 30, [0] * 31)]
    rows += [["uuid", s] for s in (UUID, UUID.upper(), "", UUID + "\n", UUID + "\r", UUID + "\u2028",
                                     UUID[:-1], UUID + "0", "１" + UUID[1:])]
    rows += [["strings", [None] + [""] * (n - 1), None, 0] for n in (1, 500, 501)]
    rows += [["fill", 0, [None] + [0] * (n - 1), 0] for n in (1, 30, 31)]
    rows += [["historyTargetOf", {"ids": [None] + ["x"] * (n - 1)}, None, 0] for n in (1, 10_000, 10_001)]
    rows += [["ids", [None], None, 0]]
    for i in range(len(UUID)):
        rows += [["uuid", UUID[:i] + c + UUID[i + 1:]] for c in "fFg-"]
    for _ in range(random_count):
        choice = rng.randrange(5)
        if choice == 0:
            s = "-".join("".join(rng.choice("0123456789abcdefABCDEF") for _ in range(n)) for n in (8, 4, 4, 4, 12))
            if rng.randrange(2):
                i = rng.randrange(len(s))
                s = s[:i] + rng.choice("z-😀\n") + s[i + 1:]
            rows.append(["uuid", s])
        elif choice == 1:
            rows.append(["fill", rng.choice([0, 30, 31, 0.5, None]),
                         [rng.choice([0, 29, 30, -1, 0.5]) for _ in range(rng.randrange(6))]])
        elif choice == 2:
            rows.append(["ids", [rng.choice(["a", "", "한", "😀", 4]) for _ in range(rng.randrange(6))]])
        else:
            op, baseline, fields = rng.choice(OBJECTS)
            obj = baseline
            for field in rng.sample(list(fields), rng.randint(1, min(3, len(fields)))):
                options = fields[field]
                if isinstance(options, int) and rng.randrange(4):
                    remaining = options + rng.randint(-3, 3)
                    parts = []
                    while remaining:
                        char = rng.choice("aé한😀\x00")
                        if char == "😀" and remaining == 1:
                            char = "x"
                        parts.append(char)
                        remaining -= 2 if char == "😀" else 1
                    value = "".join(parts)
                else:
                    value = rng.choice(WRONG if isinstance(options, int) else [*WRONG, *options])
                obj = change(obj, field, value)
            rows.append([op, obj])
    return rows


def command(argv, data=None):
    proc = subprocess.run([str(v) for v in argv], input=data, capture_output=True, text=True, timeout=600)
    if proc.returncode:
        raise RuntimeError(f"{argv[0]} exited {proc.returncode}\n{proc.stdout}\n{proc.stderr}")
    return proc.stdout


def judge(args):
    lair = args.lair_copy
    if lair is None:
        lair = WORK / "lair"
        for file in {row["path"] for row in json.loads((HERE / "oracle.json").read_text())}:
            dest = lair / file
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_text(command(["git", "-C", LAIR, "show", f"{PIN}:{file}"]))
    rows = fixtures(args.seed, args.random)
    cases = WORK / "cases.json"
    cases.write_text(json.dumps(rows))
    judged = command(["node", HERE / "judge.mjs", lair, cases]).splitlines()
    if len(judged) != len(rows):
        raise RuntimeError("judge output count differs from input count")
    expected, wire = zip(*(line.split("\t", 1) for line in judged))
    print(f"Lair {PIN}: {len(rows)} cases; pinned source lines matched", flush=True)
    return expected, "\n".join(wire) + "\n"


def support():
    spec = importlib.util.spec_from_file_location("common", HERE.parent / "supervisor/common.py")
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    return common


def harness_source():
    return (HERE / "harness.rs").read_text().replace("@HAND@", str(HAND))


def verification(root, backend, out):
    compiler = support()
    g2, run = compiler.configure(WORK)
    return compiler.build(g2, run, "rs", backend, root, out, harness_source(), "browargs",
                          ["--manifest", str(MANIFEST if root == ROOT else root.with_name("pruv.json"))])


def compare(exe, expected, wire, lanes=(0, 1)):
    got = command([exe], wire).splitlines()
    if len(got) != len(expected):
        raise RuntimeError(f"{len(got)} results for {len(expected)} cases")
    rows = [line.split("\t") for line in got]
    return [(i, lane, want, row[lane]) for i, (want, row) in enumerate(zip(expected, rows))
            for lane in lanes if row[lane] != want]


def shape(path):
    source = path.read_text()
    starts = list(re.finditer(r"^(pub )?fn (\w+)\(", source, re.M))
    functions = []
    for i, entry in enumerate(starts):
        end = starts[i + 1].start() if i + 1 < len(starts) else len(source)
        body = source[source.index("{", entry.end()):end]
        control = re.findall(r"^\s*(if\b|while\b|}\s*else\s*\{)", body, re.M)
        functions.append((bool(entry[1]), entry[2], [part.split()[0] for part in control]))
    return functions


MUTANTS = [
    ("case_fold_choice", 'return "text";', 'return "TEXT";'),
    ("wrong_history_choice", 'return "week";', 'return "weeks";'),
    ("count_bytes_as_units", "units = units + unit_width(s[i]);", "units = units + 1;"),
    ("missing_empty_id_check", "return len(s) > 0 && within(s, 200);", "return within(s, 200);"),
]


def mutants(expected, wire):
    source = ROOT.read_text()
    ok = True
    for name, old, new in MUTANTS:
        assert source.count(old) == 1, old
        out = WORK / f"mut_{name}"
        out.mkdir(exist_ok=True)
        root = out / "root.pruv"
        root.write_text(source.replace(old, new))
        root.with_name("pruv.json").write_text(MANIFEST.read_text())
        g, _ = support().configure(WORK)
        result = g.compile_pruv("rs", str(root), str(out), "rust", ["--manifest", str(root.with_name("pruv.json"))])
        if result["rc"]:
            errors = result["errors"]
            if errors and all(isinstance(e, dict) and e.get("stage") == "verify" for e in errors):
                print(f"{name}: killed by verification")
                continue
            raise RuntimeError(str(errors or result["stderr"]))
        exe = verification(root, "rust", out)
        diffs = compare(exe, expected, wire, lanes=(1,))
        print(f"{name}: {'killed by ' + str(len(diffs)) + ' cases' if diffs else 'SURVIVED'}")
        ok &= bool(diffs)
    return ok


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("cases", "mutants", "structure", "perf"))
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=1200)
    parser.add_argument("--rounds", type=int, default=5)
    parser.add_argument("--lair-copy", type=Path)
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1:
        parser.error("--random must be nonnegative and --rounds must be positive")
    WORK.mkdir(exist_ok=True)
    ok = True
    if args.only in (None, "structure"):
        same = shape(HAND) == shape(ROOT)
        print(f"Structure: {len(shape(ROOT))} functions; diff vs hand = {int(not same)}", flush=True)
        ok &= same
    if args.only in (None, "cases", "mutants"):
        expected, wire = judge(args)
        if args.only != "mutants":
            for backend in ("rust", "llvm"):
                try:
                    exe = verification(ROOT, backend, WORK / f"rs_{backend}")
                    diffs = compare(exe, expected, wire)
                    print(f"rs/{backend}: {len(expected)} cases, {len(diffs)} differences {diffs[:10]}")
                    ok &= not diffs
                except RuntimeError as exc:
                    print(f"rs/{backend}: {exc}", file=sys.stderr)
                    ok = False
        if args.only in (None, "mutants"):
            ok &= mutants(expected, wire)
    if args.only == "perf":
        for backend in ("rust", "llvm"):
            exe = verification(ROOT, backend, WORK / f"rs_{backend}")
            print(f"rs/{backend} smoke, loaded\n{command([exe, 'perf', args.rounds])}", end="")
    return int(not ok)


if __name__ == "__main__":
    sys.exit(main())
