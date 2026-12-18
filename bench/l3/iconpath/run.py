"""Check the icon attribute ports against pinned Lair and run mutation/timing smoke cells."""

import argparse
import importlib.util
import itertools
import json
import os
from pathlib import Path
import random
import shutil
import struct
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
LAIR = os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair"))
COMMIT = "16373fdf"
SOURCES = ("src/logic/icon-pack.ts", "src/shared/theme-catalog.ts")
ATTRS = (
    "cx cy r rx ry x y width height x1 y1 x2 y2 stroke-width opacity "
    "stroke-miterlimit fill-opacity stroke-opacity stroke-dashoffset fill stroke "
    "stroke-linecap stroke-linejoin fill-rule clip-rule shape-rendering vector-effect "
    "d points transform stroke-dasharray"
).split()
WORDS = (
    "none currentColor", "none currentColor", "butt round square", "miter round bevel",
    "nonzero evenodd", "nonzero evenodd", "auto optimizeSpeed crispEdges geometricPrecision",
    "none non-scaling-stroke",
)
MUTANTS = {
    "coordinate boundary": ("within(value, 6);\n}\n\nfn list", "within(value, 5);\n}\n\nfn list"),
    "arc flags": ("index == 3 || index == 4", "index == 2 || index == 4"),
    "matrix arity": ("kind == 0 && count == 6", "kind == 0 && count == 5"),
    "opacity bound": ("if opacity { return within(value, 0); }", "if opacity { return within(value, 1); }"),
    "depth": ("!is_group || depth + 1 > 8)) {", "!is_group || depth + 1 > 9)) {"),
}


def run(command):
    result = subprocess.run(list(map(str, command)), text=True, capture_output=True, timeout=120)
    if result.returncode:
        raise RuntimeError(f"{command}: exit {result.returncode}\n{result.stdout}{result.stderr}")
    return result.stdout


def node(tag, children=None):
    item = {"t": tag, "a": {}}
    if children is not None:
        item["c"] = children
    return item


def cases(seed, random_count):
    def row(op, *args, spec=None, ts=None):
        data = dict(op=op, args=args)
        if spec is not None:
            data.update(spec=spec, ts=ts)
        return data

    for op in ("icon_source_bytes", "icon_elements", "icon_max_depth"):
        yield row(op)
    for op in ("pack_name_ok", "notice_name_ok"):
        for s in ("", "0123456789abcdef", "0123456789abcdef.json", "0123456789abcdef.txt",
                  "0123456789abcdeF.json", "0123456789abcdeF.txt", "0123456789abcdef.json\n",
                  "0123456789abcdef.txtx", "0123456789abcde.json", "00123456789abcdef.txt"):
            yield row(op, s)
    for s in ("MIT", "ISC", "Apache-2.0", "OFL-1.1", "CC0-1.0", "user", "own", "mit", "", "MIT "):
        yield row("license_ok", s)
    for s in ("g", "path", "circle", "ellipse", "rect", "line", "polyline", "polygon", "svg", "G", ""):
        yield row("element_ok", s)

    numbers = [
        "", ".", "+", "-", "1.", "+.1", "-0", "-.0", "00.000", "0e+99999999999999999999",
        "1e-99999999999999999999", "1e+99999999999999999999", "01e+000000006",
        "1e", "1e+", "1e-", "1e0", "1E-01", "1.2.3", "1+2", "0xF", "NaN", "Infinity",
        "９", "0\x00", "1\n", "1\r", "\v\f\t 1 ", "1_0", "1,2", "999999.99", "1000000",
        "+0001000000.", "-1000000.0000000", "1e6", "10e5", "0.00001e11", "100000000e-2",
        "1000001", "-1000001", "1.000001e6", ".1000001e7",
        "0" * 2048 + "1", "1" + "0" * 2048 + "e-2048", "." + "0" * 2048 + "1e2049",
    ]
    for s in numbers:
        yield row("number_ok", s)
        yield row("number_list_count", s)
    for s in (",", " , , \t ", "1,,2", " 1, 2, 3 ", "1 -2 .3", "1-2", "1.2.3", "1, 1e+", "0,1000001"):
        yield row("number_list_count", s)

    groups = {"m": "1 2", "l": "3 4", "h": "5", "v": "6", "c": "1 2 3 4 5 6",
              "s": "1 2 3 4", "q": "1 2 3 4", "t": "1 2", "a": "1 1 0 0110 20", "z": ""}
    for command, args in groups.items():
        for letter in (command, command.upper()):
            for value in ("M0 0" + letter + args, letter + args, "M0 0" + letter + args + " " + args):
                yield row("path_data_ok", value)
    for value in ("", ", \v", "M", "M0", "M0 0 1", "M0-1", "M.1.2", "M1e+ 0",
                  "M0 0z1", "M0 0zz", "M0 0b", "M0 0a1 1 0 0210 20",
                  "M0 0a1 1 0 0+1 10 20", "M0 0a-1 -2 0 01-10-20",
                  "M1e6 -1e6", "M1000001 0", ", M0 0,,"):
        yield row("path_data_ok", value)
    for size in (16383, 16384, 16385):
        value = "M0 0".ljust(size)
        yield row("path_data_ok", value)
        yield row("attr_ok", 27, value)
        yield row("attr_ok", 0, "0".rjust(size))
    for size in (511, 512, 513):
        value = "scale(1)".ljust(size)
        yield row("transform_ok", value)
        yield row("attr_ok", 29, value)
    transforms = ("matrix(1 0 0 1 0 0)", "translate(1)", "translate(1 2)", "scale(1)",
                  "scale(1,2)", "rotate(1)", "rotate(1,2,3)")
    for value in (*transforms, "", " \f", "matrix(1 0 1 0 0)", "scale()", "scale(1-2)",
                  "rotate(1,2)", "rotate((1))", "Scale(1)", "scale(1", "scale(1e+)",
                  "scale(1000001)", "scale(1), ", "scale(1),,", "scale(1)rotate(2)",
                  "translate \n(1 , , 2 ,) , rotate(3)"):
        yield row("transform_ok", value)
    for name in (*ATTRS, "", "opacity ", "FILL", "strokeWidth", "__proto__"):
        yield row("attr_code", name)
    for code in range(-2, 33):
        yield row("root_attr_ok", code)
        values = ["", "1", "-1", "-0", "1.", ".99", "+1e0", "1.0001", " 1 ", "1e6", "1000001"]
        if 19 <= code <= 26:
            values += WORDS[code - 19].split() + ["NONE", " round "]
        if code in (19, 20):
            values += ["#Ab9", "#aBcD", "#abCdEf", "#aBCdefAB", "#ab", "#abcde", "#abcdef0", "#abcg", "#abc\n"]
        if code >= 27:
            values += ["M0 0", "1,2", "1,-2", "1,2,3", "1,2,3,4", " ,, ", "-0,0", "scale(1)"]
        for value in values:
            yield row("attr_ok", code, value)

    for space in ("\u00a0", "\u2003", "\ufeff"):
        yield row("number_list_count", f"1{space}2", spec=-1, ts=2)
        yield row("number_list_count", space, spec=-1, ts=0)
        yield row("path_data_ok", f"M1{space}2", spec=0, ts=1)
        yield row("transform_ok", f"scale({space}1)", spec=0, ts=1)
        yield row("attr_ok", 14, f"{space}1{space}", spec=0, ts=1)
        yield row("attr_ok", 30, f"{space}1,2", spec=0, ts=1)
    yield row("path_data_ok", "M0 0" + "\u2003" * 16380, spec=0, ts=1)
    yield row("transform_ok", "scale(1)" + "\u2003" * 504, spec=0, ts=1)
    for value in ("1000000.00000000001", "-1000000.00000000001", "1.00000000000000001e6"):
        yield row("number_ok", value, spec=0, ts=1)
        yield row("number_list_count", f"1,{value}", spec=-1, ts=2)
        yield row("path_data_ok", f"M0 {value}", spec=0, ts=1)
        yield row("transform_ok", f"scale({value})", spec=0, ts=1)
        yield row("attr_ok", 0, value, spec=0, ts=1)
    for code in (14, 16, 17):
        yield row("attr_ok", code, "1.00000000000000001", spec=0, ts=1)
    for code in (2, 3, 4, 7, 8, 13, 14, 15, 16, 17, 30):
        yield row("attr_ok", code, "-1e-400", spec=0, ts=1)

    for args in itertools.product((0, 1, 2, 63, 64), (0, 7, 8), (False, True), (False, True), (False, True)):
        yield row("el_step", *args)
    for count in (0, 1, 63, 64, 65):
        yield row("tree", [node("path")] * count)
        yield row("tree", [node("g", [node("path")] * count)])
    for leaf in (node("path"), node("g", []), node("path", []), node("unknown")):
        for depth in (0, 7, 8, 9):
            tree = [leaf]
            for _ in range(depth):
                tree = [node("g", tree)]
            yield row("tree", tree)

    for x, y in itertools.product((-2, -1, 0, 1, 2, 63, 64, 65), repeat=2):
        yield row("src_ok", x, y)
    for i in range(4):
        for value in (-float("inf"), -1000000.0001, -1000000.0, -1.0, -0.0, 0.0,
                      5e-324, 1.0, 1000000.0, 1000000.0001, float("inf"), float("nan")):
            coords = [0.0, 0.0, 1.0, 1.0]
            coords[i] = value
            yield row("view_box_ok", *(struct.pack(">d", f).hex() for f in coords))

    rng = random.Random(seed)

    def number(min_exp=-9, max_exp=9):
        whole = str(rng.randrange(0, 10000)).zfill(rng.randrange(1, 8))
        fraction = rng.choice(("", ".", "." + str(rng.randrange(1000)).zfill(3)))
        exponent = rng.choice(("", "", "E" + f"{rng.randint(min_exp, max_exp):+d}"))
        return rng.choice(("", "+", "-")) + whole + fraction + exponent

    def mutate(value):
        # Single-byte insertion, deletion or replacement, preserving valid UTF-8.
        at = rng.randrange(len(value) + 1)
        size = rng.randrange(2)
        insert = rng.choice(("", chr(rng.randrange(128))))
        return value[:at] + insert + value[at + size:]

    for i in range(random_count):
        decimal = number()
        values = rng.choice((" ", ",", "\t", ", ,")).join(number() for _ in range(rng.randrange(9)))
        path = "M0 0"
        for command in rng.choices(list(groups), k=rng.randrange(7)):
            path += rng.choice((command, command.upper()))
            if command == "a":
                flags = rng.choice(("00", "01", "10", "11"))
                path += "1 2 0 " + flags + number(-9, 2) + " " + number(-9, 2)
            else:
                path += " ".join(number(-9, 2) for _ in groups[command].split())
        transform = " , ".join(
            name + "(" + ",".join(number(-9, 2) for _ in range(arity)) + ")"
            for name, arity in rng.choices(
                (("matrix", 6), ("translate", 1), ("translate", 2), ("scale", 1),
                 ("scale", 2), ("rotate", 1), ("rotate", 3)), k=rng.randrange(6))
        )
        for op, value in (("number_ok", decimal), ("number_list_count", values),
                          ("path_data_ok", path), ("transform_ok", transform)):
            yield row(op, value if i % 2 else mutate(value))
        code = rng.randrange(-1, 31)
        value = (decimal if code < 19 else rng.choice(WORDS[code - 19].split()) if code < 27
                 else (path, values, transform, values)[code - 27])
        yield row("attr_ok", code, value if i % 2 else mutate(value))


def wire(row):
    def flatten(items, depth):
        for item in items:
            yield depth
            yield item["t"]
            yield "c" in item
            if "c" in item:
                yield from flatten(item["c"], depth + 1)

    op, args = row["op"], row["args"]
    if op == "tree":
        args = flatten(args[0], 0)
    if op != "view_box_ok":
        args = (a.encode().hex() if isinstance(a, str) else str(int(a)) for a in args)
    return " ".join((op, *args))


def prepare(work, args):
    lair = args.lair_copy
    if lair is None:
        lair = work / "lair"
        for source in SOURCES:
            target = lair / source
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(subprocess.check_output(
                ["git", "-C", LAIR, "show", f"{COMMIT}:{source}"]))
    rows = list(cases(args.seed, args.random))
    fixture = work / "cases.json"
    payload = work / "cases.txt"
    fixture.write_text(json.dumps(rows), encoding="ascii")
    payload.write_text("".join(wire(row) + "\n" for row in rows), encoding="ascii")
    return lair, fixture, payload, len(rows)


def harness(no_view=False):
    template = (HERE / "harness.rs").read_text()
    template = template.replace('"hand/iconpath.rs"', json.dumps(str(HERE / "hand/iconpath.rs")))
    return template.replace("@VIEW@", "-2" if no_view else "sol::view_box_ok(x, y, w, h) as i64")


def compare(exe, fixture, work, label, hand_only=False, no_view=False):
    lair, spec, payload, count = fixture
    outputs = []
    lanes = ("hand",) if hand_only else ("hand", "pruv")
    for lane in lanes:
        filename = "pruv-no-view" if lane == "pruv" and no_view else lane
        output = work / f"{filename}.txt"
        output.write_text(run([exe, lane, payload]), encoding="ascii")
        outputs.append(output)
    reports = json.loads(run([os.getenv("NODE", "node"), HERE / "judge.mjs", lair, spec, *outputs]))
    for lane, entry in zip(lanes, reports):
        print(f"{label}/{lane}: {count - entry['skipped']} cases, {entry['specCases']} spec, "
              f"{entry['differences']} differences, {entry['skipped']} skipped", flush=True)
        for failure in entry["examples"]:
            print(failure)
    return [entry["differences"] for entry in reports]


def build(common, compiler, runner, backend, root, work):
    manifest = root.with_name("pruv.json")
    flags = ["--manifest", str(manifest)]
    try:
        return common.build(compiler, runner, "rs", backend, root, work,
                            harness(), "iconpath", flags), False
    except RuntimeError as error:
        reason = str(error)
        if (backend != "llvm" or "'stage': 'codegen'" not in reason
                or not any(word in reason.lower() for word in ("f64", "float"))):
            raise
        print(f"rs/llvm full build: {reason}", flush=True)
        pruned = work / "root.pruv"
        source = root.read_text()
        before, marker, rest = source.partition("pub fn view_box_ok(")
        assert marker
        _, marker, after = rest.partition("pub fn src_ok(")
        assert marker
        pruned.write_text(before + marker + after)
        shutil.copyfile(manifest, work / "pruv.json")
        return common.build(compiler, runner, "rs", backend, pruned, work, harness(True),
                            "iconpath", ["--manifest", str(work / "pruv.json")]), True


def mutate(common, compiler, runner, work, fixture):
    source = (HERE / "root.pruv").read_text()
    killed = 0
    for index, (name, (before, after)) in enumerate(MUTANTS.items()):
        assert source.count(before) == 1, name
        directory = work / f"mutant-{index}"
        directory.mkdir()
        root = directory / "root.pruv"
        root.write_text(source.replace(before, after, 1))
        shutil.copyfile(HERE / "pruv.json", directory / "pruv.json")
        try:
            exe, no_view = build(common, compiler, runner, "rust", root, directory)
        except RuntimeError as error:
            reason = str(error)
            if "'stage': 'verify'" not in reason or any(x in reason.lower() for x in ("timeout", "verify_unknown", "verify_resource_limit", "verify_timeout")):
                raise
            print(f"mutant {name}: killed by verifier\n{reason}")
            killed += 1
            continue
        hand, pruv = compare(exe, fixture, directory, f"mutant {name}", no_view=no_view)
        killed += int(hand == 0 and pruv > 0)
    print(f"mutants: {killed}/{len(MUTANTS)} killed")
    return killed == len(MUTANTS)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, help=f"tree holding the two sources at {COMMIT}")
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("--hand-only", action="store_true")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=250)
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.hand_only and args.only != "cases":
        parser.error("--hand-only requires --only cases")
    if args.random < 0 or args.rounds < 1:
        parser.error("--random must be nonnegative and --rounds positive")
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as temp:
        work = Path(temp)
        os.environ["TMPDIR"] = str(work)
        for var in ("TMP", "TEMP"):
            os.environ[var] = str(work)
        fixture = prepare(work, args) if args.only != "perf" else None
        if args.hand_only:
            source = work / "main.rs"
            source.write_text(harness())
            exe = work / "runner"
            rustc = os.getenv("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
            run([rustc, "--edition", "2021", "-O", "--cfg", "hand_only", source, "-o", exe])
            return int(any(compare(exe, fixture, work, "hand-only", hand_only=True)))

        spec = importlib.util.spec_from_file_location("l3_common", HERE.parent / "supervisor/common.py")
        common = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(common)
        compiler, runner = common.configure(work)
        failed = False
        rust_clean = False
        for backend in ("rust",) if args.only == "mutants" else ("rust", "llvm"):
            label = f"rs/{backend}"
            directory = work / backend
            try:
                exe, no_view = build(common, compiler, runner, backend, HERE / "root.pruv", directory)
                if fixture:
                    clean = not any(compare(exe, fixture, directory, label, no_view=no_view))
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
                failed |= not mutate(common, compiler, runner, work, fixture)
            else:
                print("mutants: blocked by rs/rust baseline", file=sys.stderr)
                failed = True
        return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, RuntimeError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
