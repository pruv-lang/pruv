"""LMAP-OP cases against exact Lair source, root.pruv mutants, and S/M perf smoke."""
import os
import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
import random
import re
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
WORK = HERE / "work"
ROOT = HERE / "root.pruv"
HAND = HERE / "hand/uizoom.rs"
MANIFEST = HERE / "pruv.json"
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
COMMIT = "ea9c703a"
DESKTOP = "src/desktop/ui-zoom.ts"
SHARED = "src/shared/ui-zoom.ts"

# Whole files, including their final newline.
RANGES = (
    (DESKTOP, 1, 104, "5cac860034ab6ef9",
     "import type { BrowserWindow, WebContents } from 'electron';"),
    (SHARED, 1, 9, "7356fe31acbbfe90",
     "/** 앱 화면 배율 단계(크롬과 같다). 주 프로세스의 화면 배율이 쓴다. */"),
)
IMPORTS = {
    5: ("import { UI_ZOOM_STEPS } from '../shared/ui-zoom';\n",
        "import { UI_ZOOM_STEPS } from '../shared/ui-zoom.ts';\n"),
    7: ("import { fitWindowButtons } from './window-buttons';\n",
        "import { fitWindowButtons } from './window-buttons.ts';\n"),
}


def lair_copy(source_dir):
    dst = WORK / "lair"
    for path, first, last, digest, first_line in RANGES:
        if source_dir is None:
            source = subprocess.check_output(["git", "-C", str(LAIR), "show", f"{COMMIT}:{path}"])
        else:
            source = (source_dir / path).read_bytes()
        original = source.splitlines(keepends=True)
        assert first == 1 and len(original) == last, path
        assert original[first - 1] == (first_line + "\n").encode(), path
        assert hashlib.sha256(source).hexdigest().startswith(digest), path

        rewritten = original.copy()
        allowed = IMPORTS if path == DESKTOP else {}
        for line, (old, new) in allowed.items():
            assert original[line - 1] == old.encode(), (path, line)
            rewritten[line - 1] = new.encode()
        target = dst / Path(path).relative_to("src")
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(b"".join(rewritten))
        copied = target.read_bytes().splitlines(keepends=True)
        assert len(copied) == len(original)
        for line, data in enumerate(copied, 1):
            expected = allowed[line][1].encode() if line in allowed else original[line - 1]
            assert data == expected, (path, line)
    (dst / "desktop/window-buttons.ts").write_text(
        "export function fitWindowButtons(window, factor) { window.recordFit(factor); }\n",
        encoding="utf-8",
    )
    print(f"source: 104 desktop + 9 shared lines match {COMMIT}, desktop imports 5 and 7 rewritten",
          flush=True)
    return dst


STEPS = (0.5, 0.67, 0.75, 0.8, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2, 2.5, 3)
OTHER_FACTORS = (0.5000001, 1.0000001, 0.99, 0, -1, 99, "1", None, True)


def saved_text(factor, version=1):
    return json.dumps({"version": version, "zoomFactor": factor}, separators=(",", ":"), allow_nan=False)


def cases_for(seed, random_count):
    setups = ([None, "{broken", "", "null", '{"zoomFactor":1.1}']
              + [saved_text(factor) for factor in (*STEPS, *OTHER_FACTORS)]
              + [saved_text(1.1, version) for version in (2, "1", True)]
              + ['{ "version": 1, "zoomFactor": 1.10 }'])
    operations = [("get", None, "absent"), ("apply", None, "absent")]
    operations += [("step", dir_, "absent") for dir_ in (-1, 0, 1)]
    operations += [("set", factor, "absent") for factor in (*STEPS, *OTHER_FACTORS)]
    operations += [("action", dir_, mode) for dir_ in (-1, 0, 1)
                   for mode in ("absent", "true", "false", "undefined")]
    cases = [[setup, *op] for setup in setups for op in operations]
    rng = random.Random(seed)
    for _ in range(random_count):
        factor = rng.choice((*STEPS, *OTHER_FACTORS, rng.uniform(-4, 6)))
        setup = rng.choice([rng.choice(setups), saved_text(factor),
                            saved_text(factor, rng.choice((1, 1.0, 2, "1", True)))])
        op = rng.choice([*operations, ("set", factor, "absent")])
        cases.append([setup, *op])
    return cases


def is_number(value):
    return type(value) in (int, float)


def numeric_token(value):
    return json.dumps(value, allow_nan=False) if is_number(value) else "-"


def case_line(case):
    setup, op, arg, browser = case
    try:
        saved = json.loads(setup) if setup is not None else None
    except json.JSONDecodeError:
        saved = None
    if not isinstance(saved, dict):
        saved = {}
    version = saved.get("version")
    original = "-" if setup is None else setup.encode("utf-8").hex() or "x"
    return f"{original} {int(is_number(version) and version == 1)} " \
           f"{numeric_token(saved.get('zoomFactor'))} {op} {numeric_token(arg)} {browser}"


def judged_cases(args):
    cases = cases_for(args.seed, args.random)
    js = WORK / "cases.json"
    js.write_text(json.dumps({"cases": cases}, allow_nan=False), encoding="utf-8")
    lair = lair_copy(args.lair_copy)
    expected = subprocess.check_output(
        ["node", str(HERE / "judge.mjs"), str(lair), str(js)], text=True, timeout=300,
    ).splitlines()
    assert len(expected) == len(cases), (len(expected), len(cases))
    lines = [case_line(case) for case in cases]
    (WORK / "cases.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")
    return lines, expected


def configure():
    spec = importlib.util.spec_from_file_location("super_common", HERE.parent / "supervisor/common.py")
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    compiler, _ = common.configure(WORK)
    return compiler, common.PAIRS


def build(compiler, frontend, backend, tag, no_verify, root=ROOT):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    manifest = MANIFEST
    if root != ROOT:
        manifest = root.with_name("pruv.json")
        manifest.write_bytes(MANIFEST.read_bytes())
    flags = ["--manifest", str(manifest)] + (["--no-verify"] if no_verify else [])
    sol = compiler.compile_pruv(frontend, str(root), str(out), backend, flags)
    if sol["rc"] < 0:
        raise RuntimeError(f"compiler failed to complete ({sol['rc']}): {sol['stderr']}")
    if sol["rc"]:
        return None, sol["errors"] or sol["stderr"] or f"compiler exit {sol['rc']}"
    extra = []
    if sol["ll"]:
        extra, error = compiler.build_llvm_objects(sol["ll"], "uizoom", str(out))
        if error:
            raise RuntimeError(error)
    harness = out / "main.rs"
    harness.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                       .replace("@SOL@", sol["rs"]).replace("@HAND@", str(HAND)), encoding="utf-8")
    exe = out / "runner"
    subprocess.run([compiler.RUSTC, "-O", "--edition", "2021", str(harness), "-o", str(exe), *extra],
                   check=True, timeout=300)
    return exe, None


def compare(exe, lines, expected, lanes=("hand", "pruv")):
    proc = subprocess.run([str(exe), "cases", str(WORK / "cases.txt")],
                          capture_output=True, text=True, timeout=300)
    if proc.returncode:
        return None, proc.stderr[-1000:] or f"runner exit {proc.returncode}"
    got = proc.stdout.splitlines()
    assert len(got) == len(lines), (len(got), len(lines))
    diffs = []
    for index, (line, want, result) in enumerate(zip(lines, expected, got)):
        hand, pruv = result.split("\t")
        results = {"hand": hand, "pruv": pruv}
        for lane in lanes:
            if results[lane] != want:
                diffs.append((index, lane, line, want, results[lane]))
    return diffs, None


def run_cases(compiler, pairs, args, lines, expected):
    failed = False
    for frontend, backend in pairs:
        lane = f"{frontend}/{backend}"
        exe, error = build(compiler, frontend, backend, f"{frontend}_{backend}", args.no_verify)
        if error:
            print(f"{lane}: compile/verify failed: {error}")
            failed = True
            continue
        diffs, error = compare(exe, lines, expected)
        if error:
            print(f"{lane}: runner failed: {error}")
            failed = True
            continue
        print(f"{lane}: {len(lines)} cases, {len(diffs)} unexplained differences")
        for diff in diffs[:6]:
            print("  DIFF", diff)
        failed |= bool(diffs)
    return failed


MUTANTS = [
    ("saved_version", "if version_ok && is_number && table_index >= 0 {",
     "if is_number && table_index >= 0 {"),
    ("saved_number", "if version_ok && is_number && table_index >= 0 {",
     "if version_ok && !is_number && table_index >= 0 {"),
    ("saved_first", "if version_ok && is_number && table_index >= 0 {",
     "if version_ok && is_number && table_index > 0 {"),
    ("saved_reset", "    return reset_index;\n  }\n}\n\npub fn zoom_step_index",
     "    return 0;\n  }\n}\n\npub fn zoom_step_index"),
    ("step_reset", "if direction == 0 {\n    return reset_index;",
     "if direction == 0 {\n    return current;"),
    ("step_upper", "current < n_steps - 1 {", "current < n_steps - 2 {"),
    ("step_up", "return current + 1;", "return current;"),
    ("step_lower", "direction < 0 && current > 0 {", "direction < 0 && current > 1 {"),
    ("step_down", "return current - 1;", "return current;"),
    ("set_first", "if is_number && table_index >= 0 {", "if is_number && table_index > 0 {"),
    ("set_invalid", "return -1;", "return 0;"),
    ("change_same", "if next == current {", "if next != current {"),
    ("action_consumed", "return !browser_consumed;", "return browser_consumed;"),
]


def check_structure():
    pattern = re.compile(r"^pub fn (\w+)\(", re.M)
    pruv = pattern.findall(ROOT.read_text(encoding="utf-8"))
    hand = pattern.findall(HAND.read_text(encoding="utf-8"))
    assert len(pruv) == 5 and pruv == hand, (pruv, hand)
    source = ROOT.read_text(encoding="utf-8")
    for name, old, _ in MUTANTS:
        assert source.count(old) == 1, name
    print("structure: five public functions in the same order", flush=True)


def run_mutants(compiler, args, lines, expected):
    start, end = (int(x) if x else None for x in (args.mutants or ":").split(":"))
    source = ROOT.read_text(encoding="utf-8")
    results = []
    for name, old, new in MUTANTS[start:end]:
        root = WORK / "mutants" / name / "root.pruv"
        root.parent.mkdir(parents=True, exist_ok=True)
        root.write_text(source.replace(old, new), encoding="utf-8")
        exe, error = build(compiler, "rs", "rust", f"mut_{name}", args.no_verify, root)
        if error:
            code = error[0].get("code") if isinstance(error, list) else str(error)[:120]
            status = f"rejected ({code})"
        else:
            diffs, error = compare(exe, lines, expected, lanes=("pruv",))
            status = f"detected (runner failed: {error})" if error else (
                f"detected ({len(diffs)} cases)" if diffs else "SURVIVED")
        print(f"mutant {name}: {status}", flush=True)
        results.append({"mutant": name, "status": status})
    (WORK / "mutants.json").write_text(json.dumps(results, indent=2) + "\n", encoding="utf-8")
    return any(row["status"] == "SURVIVED" for row in results)


def run_perf(compiler, pairs, args):
    failed = False
    for frontend, backend in pairs:
        lane = f"{frontend}/{backend}"
        exe, error = build(compiler, frontend, backend, f"{frontend}_{backend}", args.no_verify)
        if error:
            print(f"{lane}: compile/verify failed: {error}")
            failed = True
            continue
        for cell in args.cells.split(","):
            proc = subprocess.run([str(exe), "perf", str(args.rounds), cell],
                                  capture_output=True, text=True, timeout=1800)
            if proc.returncode:
                print(f"{lane} {cell}: perf failed: {proc.stderr[-1000:]}")
                failed = True
                continue
            rows = {row["lane"]: row for row in map(json.loads, proc.stdout.splitlines())}
            h, p = rows["zoom_hand"], rows["zoom_pruv"]
            failed |= h["check"] != p["check"]
            ratio = p["median_ns"] / max(h["median_ns"], 1)
            print(f"{lane} {cell}: median ns hand={h['median_ns']} pruv={p['median_ns']} "
                  f"ratio={ratio:.3f} allocs={h['allocs_per_round']}/{p['allocs_per_round']} "
                  f"checks={h['check']}/{p['check']}")
    return failed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=5000)
    parser.add_argument("--rounds", type=int, default=11)
    parser.add_argument("--cells", default="S,M")
    parser.add_argument("--lair-copy", type=Path, default=None if LAIR.exists() else HERE / "lair-copy")
    parser.add_argument("--no-verify", action="store_true")
    parser.add_argument("--mutants", help="slice a:b of the mutant list")
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1 or any(cell not in ("S", "M") for cell in args.cells.split(",")):
        parser.error("expected nonnegative --random, positive --rounds and --cells S,M or a single cell")

    check_structure()
    WORK.mkdir(exist_ok=True)
    failed = False
    if args.only != "perf":
        lines, expected = judged_cases(args)
    compiler, pairs = configure()
    if args.only in (None, "cases"):
        failed |= run_cases(compiler, pairs, args, lines, expected)
    if args.only in (None, "mutants"):
        failed |= run_mutants(compiler, args, lines, expected)
    if args.only in (None, "perf"):
        failed |= run_perf(compiler, pairs, args)
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
