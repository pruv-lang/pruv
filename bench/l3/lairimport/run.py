#!/usr/bin/env python3
"""Build, judge, mutate and time the Lair session-import ports."""
import argparse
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
ROOT = HERE / "root.pruv"
HAND = HERE / "hand/lairimport.rs"
COMMIT = "dc75b4738"
LAIR = os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair"))
SOURCES = (
    "src/backend/lair-import.ts", "src/logic/reply-blocks.ts", "src/shared/reply-blocks.ts",
    "src/shared/common-memory.ts", "src/shared/input-limits.ts",
)
# steer_or_turn takes read Vec<String> next to inout arrays, which has no C ABI (L-LG13).
LLVM_OFF = {"walk": "steer_or_turn"}
MUTANTS = (
    ("steer_boundary", "current == parent && longest <= steer_limit();", "current == parent && longest < steer_limit();"),
    ("path_limit", "    return 8192;", "    return 8191;"),
    ("title_precedence", "if len(opt_first) > 0 { return 1; }", "if len(opt_first) > 0 { return 2; }"),
    ("keep_nearest", "roles[i] != 0 && cancelled_stub[i] && last_user >= 0", "roles[i] == 2 && cancelled_stub[i] && last_user >= 0"),
    ("register_id", "if has_id[i] {", "if has_id[i] && !has_parent[i] {"),
    ("assistant_open", "                codes[i] = 5;", "                codes[i] = 4;"),
    ("suggestion_source", "if own_len > 0 { return 1; }", "if own_len > 1 { return 1; }"),
    ("known_files", "&& !set_contains::<String>(before, vec_get::<String>(paths, i)) {", "{"),
    ("model_limit", "    return 8;", "    return 9;"),
    ("attachment_note", 'out = string_push_str(move out, " (");', 'out = string_push_str(move out, " [");'),
    ("finish_trim", "    return import_trim(out);", "    return move out;"),
    ("time_tie", "times[i] >= latest", "times[i] > latest"),
    ("chip_gap_count", "if !bulleted || count >= 3 {", "if !bulleted || count >= 4 {"),
    ("chip_gap_bullet", "if gap && chip_bullet_end(t, lo, hi) == lo {", "if gap && false {"),
)


def row(role, content="", *, cancelled=False, stub=False, notify=False, id=None, parent=None, refs=()):
    return [role, cancelled, stub, notify, id, parent, content, list(refs)]


def usage(input, output, cached=None):
    return {"inputTokens": input, "outputTokens": output, "cachedInputTokens": cached}


# LMAP-XJ: chip lists with blank lines between bulleted chips (Lair dc75b4738 chipBlock).
def chip_gap_texts():
    head = '<<<LAIR_NEXT>>>'
    bodies = []
    for marker in ('- c%d', '%d. c', '* c%d', '• c%d'):
        for chips in range(1, 6):
            for blanks in range(1, 4):
                bodies.append(('\n' * (blanks + 1)).join(marker % i for i in range(chips)))
    bodies += [
        '- a\n\nb', '- a\n\n- b\n\nc\n- d', '- a\n\n<br>\n- b', '- a\n\n- b\n<br>\n- c', '<br>- a\n\n- b', '<br>\n\n- a\n\n- b',
        'a\n\n- b', '- a\nb\n\n- c', 'a\n- b\n\n- c', '- a\n\n- a\n\n- a\n\n- b', '- a\n- a\n- a\n\n- b', '- a\n\n- a\n\n- b\n\n- c',
        '- a\n- b\n- c\n\n- d', '- a\n- b\n\n- c\n- d', '- a\n\n- `x`', '- a\n\n- ' + 'x' * 61, '- a\n\n-', '- a\n\n1.', '- a\n\n1.x',
        '-', '1.', '1.x', '1) x', '1) x\n\n2) y', '1.x\n\n- y', '-x\n\n-y', '• x\n\n◦ y', '◦ y\n\n• x\n\n· z\n\n▪ w',
        '-\u3000x\n\n-\u3000y', '1.\u3000x\n\n2.\u3000y', '- x\n\n\u3000- y', '- a\r\n\r\n- b\r\n\r\n- c\r\n', '- a\n  \t\n- b',
        '- a\n\n\n\nbody', '- a\n\n- b\n\n', '- "a"\n\n"b"', '"- a"\n\n- b', '',
    ]
    for code in range(32):
        c = chr(code)
        bodies += [c, '- a' + c + 'b\n\n- c', '- a\n\n' + c + '\n- b', '- a\n\n-' + c + 'b', c + '- a\n\n- b']
    return ['body\n' + head + '\n' + b for b in bodies] + ['', head, 'body\n' + head]


def fixtures(seed, trials):
    yield ["constants"]
    for maximum in (0, 1, 2, 80, 300):
        for value in (None, "", "\n\r \n \t", "\u00a0\nabc", " \r\n\t 한😺 \nlast",
                      "x" * max(0, maximum - 1) + "😺", "x" * maximum + "😺"):
            yield ["first", value, maximum]
    yield ["body", []]
    yield ["body", ["", " \t", None, 2, [], {"text": "one", "type": "ignored"}, {"text": "", "type": "x"},
                    {"type": ""}, {"type": "😺"}, {"type": False}, "last\n"]]
    from itertools import product
    for choices in product((None, "", "value"), repeat=4):
        fields = dict(zip(("name", "filename", "originalName", "fileName"), choices))
        for url, path in ((None, None), ("/uploads/", "/x"), ("/uploads/a%20b", ""), ("/uploads/%", None),
                          ("/uploads", ""), ("/x", None)):
            yield ["attachment", {**fields, "url": url, "path": path}]
    for o in [{}, {"path": "/direct", "url": "/api/file?path=%2Fquery"},
              {"path": "", "filePath": "/ignored", "url": "/api/file?path=%2Fquery"},
              {"path": "", "url": "/api/file?x=0"}, {"url": "/api/file?path=&path=/later"},
              {"url": "/api/file?path=relative"}, {"url": "/api/file?path=/%00"},
              *({"path": p} for p in ["/", "relative", "/" + "a" * 8191, "/" + "a" * 8192,
                                     "//" + "😺" * 4095, "/" + "😺" * 4096, "/x\0end"])]:
        yield ["path", o]
    totals = [usage(0, 0, 0), usage(10, 10), usage(8, 12, 4), usage(12, 8, 3), usage(12, 12, 2),
              usage(10, 10, 4), usage(0.5, 2, 0)]
    for total in totals:
        for previous in [None, *totals[:-1]]:
            yield ["usage", {"total": total}, previous]
            yield ["usage", {"original": {"total": total}}, previous]
    for inner in [{}, usage(1, 2), usage(1, 2, 3), usage(-1, 2, 4),
                  {"input_tokens": 1, "output_tokens": 3, "cache_creation_input_tokens": 5, "cache_read_input_tokens": 7},
                  {"output_tokens": 2, "cache_read_input_tokens": 3}, {"input_tokens": 0},
                  {"cache_read_input_tokens": 2}, {"input_tokens": 2.5}]:
        yield ["usage", inner, None]
        yield ["usage", {"usage": inner}, None]
    for primary in ({}, [], 1, usage(1, 2, 3), usage(0.5, 2, 1)):
        yield ["usage", {**usage(10, 14), "total": primary, "original": {"total": usage(7, 11, 5)}}, None]
    yield ["usage", {**usage(1, 2), "usage": []}, None]
    for a, b in product([None, *totals[:-1]], totals[:-1]):
        yield ["add", a, b]
    for rows in ([], [[0, 8], [3, 9], [1, None]], [[1, -25], [2, -25], [1, -26], [3, 42]],
                 [[2, 0], [1, 100], [2, None]]):
        yield ["last", rows]
    yield ["walk", []]
    yield ["walk", [
        row(2, notify=True), row(0), row(1, cancelled=True, id="hidden"),
        row(1, id=""), row(1, parent="hidden", id="x"), row(1, parent="x", id="alias"),
        row(1, parent="alias"), row(1, parent="x", cancelled=True, id="kept"), row(3, stub=True),
        row(1, parent="kept"), row(1, id="x"), row(1, parent="x"), row(2),
    ]]
    yield ["walk", [row(1, id="x"), row(1, cancelled=True, stub=True), row(3),
                    row(1, parent="x"), row(1, cancelled=True), row(2, stub=True)]]
    for width in (49999, 50000, 50001):
        for refs, byte_cost in (([], 0), (["😺"], 254), (["", ""], 300)):
            size = width - byte_cost
            prompt = " \n" + "😺" * (size // 2) + "x" * (size % 2) + "\t "
            yield ["walk", [row(1, id="x"), row(1, prompt, parent="x", refs=refs)]]
    yield ["walk", [row(1, id="x"), row(1, "\u00a0" + "x" * 50000, parent="x")]]
    for (current, parent), length in product(((-1, -1), (0, -1), (0, 0), (1, 0), (1, 1)), (49999, 50000, 50001)):
        yield ["fits", current, parent, length]
    for text in chip_gap_texts():
        yield ["suggestions", text, []]
        yield ["suggestion-source", text, []]
        yield ["reply", text, "", False, False, 0]
    chips = "body\n<<<LAIR_NEXT>>>\n- one\n- two\n- three\n- four"
    for own in ([], [2], [""], ["\u00a0", " ", "x", "y", "z", "w"], ["😺" * 100, "😺" * 101, "a", "b", "c"]):
        yield ["suggestions", chips, own]
        yield ["suggestion-source", chips, own]
    for body, prior, stub, error, prev in product(
        ("", " text ", "\u00a0", "answer\n<<<LAIR_NEXT>>>\n- yes", "\u00a0<<<LAIR_NEXT>>>\n- x"),
        ("", "prior"), (False, True), (False, True), range(3)
    ):
        yield ["reply", body, prior, stub, error, prev]
    files = [f"/{i}" for i in range(106)]
    yield ["files", [], []]
    yield ["files", [], files]
    yield ["files", files[3:101], files[:101]]
    yield ["files", files[:100], files[100:]]
    yield ["files", files[:2], ["bad", "/nul\0", "/dup", "/dup", *files]]
    models = list("abcdefghij")
    yield ["models", [], []]
    yield ["models", ["a", "b"], ["a", "", "😺" * 100, "😺" * 101, "c", "c", *models]]
    yield ["models", models[:8], models]
    for opted, source in product((None, "", "option", "\n ", "\u00a0", "x" * 79 + "😺"),
                                 (None, "source", " \n", "\u00a0")):
        yield ["title", opted, source]
    refs = [[True, "copy", "line", True], [False, "copy", "line", True], [True, "x", "why", "missing"],
            [True, "y", "plain", ""], [False, "z", "no file", None]]
    for base, chosen, rows in product(("", "  base  ", "\u00a0"), (False, True), ([], refs, refs[:1], refs[1:2])):
        yield ["finish", base, chosen, rows]
    yield ["placement", [[3, -1, 1], [3, 9, 1], [1, -1, 0], [3, 7, 0], [1, -1, 2], [3, 9, 2]]]
    yield ["note", "name", "missing"]
    yield ["note", "name", ""]
    yield ["note", "한😺", None]
    yield ["note", " \t한 ", "why\n"]

    rng = random.Random(seed)
    def word():
        return "".join(rng.choices("ab9😺한 \t\n\r\0\u00a0", k=rng.randrange(10)))

    for _ in range(trials):
        selected = rng.randrange(11)
        if selected == 0:
            yield ["first", word(), rng.randrange(9)]
        elif selected == 1:
            yield ["body", [rng.choice([word(), None, {"type": word()}, {"text": word()}, {"x": 0}])
                            for _ in range(rng.randrange(14))]]
        elif selected == 2:
            yield ["last", [[rng.randrange(4), rng.choice([None, -4, -3, 0, 0, 10])] for _ in range(rng.randrange(18))]]
        elif selected == 3:
            yield ["walk", [row(rng.randrange(4), word(), cancelled=rng.choice([False, True]),
                                stub=rng.randrange(4) == 0, notify=rng.randrange(4) == 0,
                                id=rng.choice([None, "", "a", "b"]), parent=rng.choice([None, "", "a", "b"]),
                                refs=[word() for _ in range(rng.randrange(4))]) for _ in range(rng.randrange(21))]]
        elif selected == 4:
            yield ["suggestions", chips, [rng.choice([word(), None, 12]) for _ in range(rng.randrange(9))]]
        elif selected == 5:
            yield ["reply", word() + rng.choice(["", "\n<plan>\nx\n</plan>", "\n<<<LAIR_NEXT>>>\n- x"]),
                   word(), rng.randrange(3) == 0, rng.randrange(2) == 0, rng.randrange(3)]
        elif selected == 6:
            yield ["files", ["/0"], [rng.choice(["/0", "/1", "/2", word(), "/" + word()]) for _ in range(rng.randrange(28))]]
        elif selected == 7:
            yield ["models", ["a"], [rng.choice(["a", "b", "", word()]) for _ in range(rng.randrange(20))]]
        elif selected == 8:
            yield ["finish", word(), rng.randrange(2) == 0,
                   [[rng.randrange(2) == 0, word(), word(), rng.choice([None, True, "", word()])]
                    for _ in range(rng.randrange(14))]]
        elif selected == 9:
            yield ["usage", {"total": usage(rng.randrange(20), rng.randrange(20), rng.choice([None, 0, 1, 2]))},
                   rng.choice([None, *totals[:-1]])]
        else:
            yield ["title", word(), word()]


def run(command):
    result = subprocess.run(list(map(str, command)), capture_output=True, text=True, encoding="utf-8", timeout=600)
    if result.returncode:
        raise RuntimeError(f"{command}: exit {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result.stdout


def prepare(work, args, case_list, llvm=False):
    if llvm:
        case_list = [case for case in case_list if case[0] not in LLVM_OFF]
    cases = work / "cases.json"
    cases.write_text(json.dumps(case_list), encoding="ascii")
    wire = work / "cases.txt"
    judge = [os.getenv("NODE", "node"), HERE / "judge.mjs", args.lair_copy, cases]
    run([*judge, "--wire", wire])
    return judge, wire, len(case_list)


def compare(exe, fixture, directory, label, lanes, *, examples=True):
    judge, wire, count = fixture
    outputs = []
    for lane in lanes:
        output = directory / f"{lane}.jsonl"
        output.write_text(run([exe, lane, wire]), encoding="ascii")
        outputs.append(output)
    reports = json.loads(run([*judge, *outputs]))
    if len(reports) != len(lanes):
        raise RuntimeError(f"judge reports {len(reports)} != lanes {len(lanes)}")
    for lane, report in zip(lanes, reports):
        print(f"{label}/{lane}: {count} cases, {report['differences']} unexplained, "
              f"known {sum(report['known'].values())} {report['byRule']}", flush=True)
        if examples:
            for example in report["examples"]:
                print(json.dumps(example, ensure_ascii=False)[:650])
    return [report["differences"] for report in reports]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, help=f"source tree at {COMMIT}")
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("--hand-only", action="store_true")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=700)
    parser.add_argument("--rounds", type=int, default=11)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("--rounds must be positive and --random nonnegative")
    if args.hand_only and args.only != "cases":
        parser.error("--hand-only requires --only cases")

    pattern = re.compile(r"^(?:pub )?fn (\w+)", re.M)
    pruv, hand = (pattern.findall(file.read_text()) for file in (ROOT, HAND))
    if pruv != hand:
        raise RuntimeError(f"function order differs: {pruv} != {hand}")
    print(f"structure: {len(pruv)} functions in the same order", flush=True)
    harness = (HERE / "harness.rs").read_text().replace("@HAND@", str(HAND))
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as temp:
        work = Path(temp)
        os.environ["TMPDIR"] = str(work)
        if args.only != "perf" and args.lair_copy is None:
            args.lair_copy = work / "lair"
            for source in SOURCES:
                target = args.lair_copy / source
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_text(run([os.getenv("GIT", "git"), "-C", LAIR, "show", f"{COMMIT}:{source}"]), encoding="utf-8")
        cases = list(fixtures(args.seed, args.random)) if args.only != "perf" else None
        fixture = prepare(work, args, cases) if cases is not None else None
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
        compiler, _ = common.configure(work)
        if os.getenv("RUSTC"):
            compiler.RUSTC = os.environ["RUSTC"]

        def build(backend, root, directory):
            directory.mkdir(exist_ok=True)
            flags = ["--manifest", root.with_name("pruv.json"),
                     "--proof-cache", work / "proof", "--module-cache", work / "modules"]
            compiled = compiler.compile_pruv("rs", str(root), directory, backend, list(map(str, flags)))
            if compiled["rc"] != 0:
                raise RuntimeError(f"compile/verify failed: {compiled['errors'] or compiled['stderr']}")
            glue = ""
            extra = []
            if backend == "llvm":
                glue = "impl Text for pruv::pruv_owned::PruvText { fn as_bytes(&self) -> &[u8] { self.as_slice() } }"
                extra, error = compiler.build_llvm_objects(compiled["ll"], "lairimport", str(directory))
                if error:
                    raise RuntimeError(error)
                extra += ["--cfg", "llvm_cells"]
            main_rs = directory / "main.rs"
            main_rs.write_text(harness.replace("@OUTIMPL@", glue).replace("@SOL@", compiled["rs"]))
            exe = directory / "runner"
            run([compiler.RUSTC, "--edition", "2021", "-O", main_rs, "-o", exe, *extra])
            return exe

        failed, clean = False, False
        backends = ("rust",) if args.only == "mutants" else ("rust", "llvm")
        for backend in backends:
            directory = work / backend
            directory.mkdir()
            root = ROOT
            cell_fixture = fixture
            if backend == "llvm":
                print("rs/llvm: host ABI cells off:", ", ".join(LLVM_OFF.values()), flush=True)
                root = directory / ROOT.name
                names = "|".join(LLVM_OFF.values())
                root.write_text(re.sub(rf"^pub fn ({names})\b", r"fn \1", ROOT.read_text(), flags=re.M))
                shutil.copyfile(HERE / "pruv.json", directory / "pruv.json")
                cell_fixture = prepare(directory, args, cases, llvm=True) if cases is not None else None
            label = f"rs/{backend}"
            try:
                exe = build(backend, root, directory)
                print(f"{label}: verified and built", flush=True)
                if cell_fixture:
                    passed = not any(compare(exe, cell_fixture, directory, label, ("hand", "pruv")))
                    failed |= not passed
                    if backend == "rust":
                        clean = passed
                if args.only in (None, "perf"):
                    print(f"perf {label}:")
                    print(run([exe, "perf", args.rounds]), end="")
            except RuntimeError as error:
                print(f"{label}: {error}", file=sys.stderr)
                failed = True

        if args.only in (None, "mutants"):
            if not clean:
                raise RuntimeError("mutants require a passing rs/rust baseline")
            original = ROOT.read_text()
            split = original.index("// LMAP-HM session import kernels.")
            prefix, suffix = original[:split], original[split:]
            killed = 0
            for name, before, after in MUTANTS:
                # chip_block lives in the inherited LMAP-Z part before the split.
                inherited = suffix.count(before) == 0
                if (prefix if inherited else suffix).count(before) != 1:
                    raise RuntimeError(f"mutation anchor must be unique: {name}")
                directory = work / name
                directory.mkdir()
                root = directory / ROOT.name
                root.write_text(prefix.replace(before, after, 1) + suffix if inherited
                                else prefix + suffix.replace(before, after, 1))
                shutil.copyfile(HERE / "pruv.json", directory / "pruv.json")
                try:
                    exe = build("rust", root, directory)
                except RuntimeError as error:
                    if "'stage': 'verify'" in str(error) and "timeout" not in str(error).lower():
                        print(f"mutant {name}: killed by verifier", flush=True)
                        killed += 1
                        continue
                    raise
                killed += int(compare(exe, fixture, directory, f"mutant {name}", ("pruv",), examples=False)[0] > 0)
            print(f"mutants: {killed}/{len(MUTANTS)} killed", flush=True)
            failed |= killed != len(MUTANTS)
        return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
