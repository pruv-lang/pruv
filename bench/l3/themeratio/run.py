#!/usr/bin/env python3
"""LMAP-RA Node oracle, two rs backends, proof/output mutants and Linux smoke."""
import argparse
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import statistics
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto

COMMIT = "5f14b25b"
LAIR = Path(os.environ.get("LAIR_REPO", Path.home() / "Projects/lair"))
RANGES = {
    "src/logic/theme-values.ts": [(106, 109), (111, 114)],
    "src/renderer/theme-contrast.ts": [(25, 48), (275, 307), (361, 376), (385, 385)],
}
BACKENDS = ("rust", "llvm")
LLVM_CELLS = {"over", "single", "target", "round"}
HAND_ONLY = {"ratio", "worst"}
MUTANTS = [
    ("omit_form_feed", "byte <= 13;", "byte <= 11;"),
    ("reject_dotted_tokens", "dots && byte == 46) { break;", "false) { break;"),
    ("alpha_defaults_to_zero", "let mut alpha: f64 = 1.0;", "let mut alpha: f64 = 0.0;"),
    ("wrong_srgb_scale", "r: channels[0] * 255.0", "r: channels[0] * 256.0"),
    ("wrong_css_prefix", '"color(srgb"', '"COLOR(srgb"'),
    ("wrong_canvas_separator", "if srgb { 47 } else { 44 }", "if srgb { 47 } else { 47 }"),
    ("wrong_default_range", "min: 0.0, max: 255.0", "min: 1.0, max: 254.0"),
    ("skip_partial_bounds", "if !image.partial {", "if image.partial {"),
    ("round_down", "return f64_round(value * 100.0)", "return f64_floor(value * 100.0)"),
]


def run(argv, *, data=None, check=True):
    result = subprocess.run(list(map(str, argv)), input=data, text=True,
                            capture_output=True, timeout=240, cwd=HERE)
    if check and result.returncode:
        raise SystemExit(f"exit {result.returncode}: {argv}\n{result.stdout}{result.stderr}")
    return result


def source_text(source, lair_copy):
    if lair_copy:
        return (lair_copy / source).read_bytes().decode("utf-8")
    return run(["git", "-C", LAIR, "show", f"{COMMIT}:{source}"]).stdout


def pinned_source(lair_copy):
    pins = json.loads((HERE / "source-lines.json").read_text(encoding="utf-8"))
    pieces = []
    for source, ranges in RANGES.items():
        lines = source_text(source, lair_copy).split("\n")
        for start, end in ranges:
            assert end <= len(lines), (source, end)
            picked = lines[start-1:end]
            for number, line in enumerate(picked, start):
                digest = hashlib.sha256(line.encode("utf-8")).hexdigest()
                if digest != pins[source][str(number)]:
                    raise SystemExit(f"{source}:{number} differs from Lair {COMMIT}")
            pieces.extend(picked)
    return "\n".join(pieces)


def oracle_file(out, lair_copy):
    oracle = out / "lair.ts"
    shim = """
let normalized: string | undefined;
const parseColor = (_text: string) => null;
const document = { createElement: (_tag: string) => ({ getContext: (_kind: string) => ({
    value: '',
    set fillStyle(text: string) {
        if (text === '#000000' || text === '#ffffff') this.value = text;
        else if (normalized !== undefined) this.value = normalized;
    },
    get fillStyle() { return this.value; },
}) }) };
"""
    exports = """
export { SRGB_COLOR, CANVAS_COLOR, overImage, singleImageSurface, targetSurface, worstOf, worstRatio, round2 };
export function resolveText(text: string) {
    return resolveCssColor(text);
}
export function resolveNormalized(text: string) {
    normalized = text;
    try { return resolveCssColor('canvas-input'); }
    finally { normalized = undefined; }
}
"""
    oracle.write_text(shim + pinned_source(lair_copy) + "\n" + exports, encoding="utf-8")
    return oracle


def build(root, backend, out):
    out.mkdir()
    llvm = backend == "llvm"
    if llvm:
        # LG-26: omit the optional host signatures. Keep the image core and
        # select the scalar-field image adapters.
        source = re.sub(r"// @(PARSE|OPTIONAL_IMAGE)_BEGIN.*?// @\1_END", "",
                        root.read_text(encoding="utf-8"), flags=re.S)
        shutil.copyfile(root.with_name("pruv.json"), out / "pruv.json")
        root = out / root.name
        root.write_text(source, encoding="utf-8")
    binding = out / "solution.rs"
    ir = out / "solution.ll"
    compiler = os.environ.get("PRUVC_RS", REPO / "pruvc-rs/target/release/pruvc")
    cmd = [compiler, root, "--manifest", root.with_name("pruv.json"), "--backend", backend,
           "--proof-cache", out.parent / "proof", "--module-cache", out.parent / "modules",
           "--emit", "ll" if llvm else "rs", "-o", ir if llvm else binding]
    if llvm:
        cmd += ["--rust-bindings", binding]
    result = run(cmd, check=False)
    if result.returncode:
        return None, result.stdout + result.stderr
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    try:
        link = llvm_lto.bench_link_args(os.environ.get("CLANG", "clang"), ir,
                                       REPO / "pruvc/runtime.c", rustc=rustc) if llvm else []
    except RuntimeError as error:
        return None, str(error)
    flags = [] if llvm else ["--cfg", "full_port"]
    main = out / "main.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                    .replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/themeratio.rs")),
                    encoding="utf-8")
    exe = out / "runner"
    result = run([rustc, "--edition=2021", "-O", *flags, main, "-o", exe, *link], check=False)
    return (None, result.stdout + result.stderr) if result.returncode else (exe, "")


def compare(exe, cases, backend, report=True):
    output = run([exe], data="".join(case[1] + "\n" for case in cases)).stdout.splitlines()
    if len(output) != len(cases):
        raise SystemExit(f"expected {len(cases)} lines; got {len(output)}")
    differences = Counter()
    covered = Counter()
    tolerance = Counter()
    for number, (case, actual) in enumerate(zip(cases, output), 1):
        kind, _, expected = case[:3]
        hand, port = actual.split("|")
        supported = kind not in HAND_ONLY and (backend == "rust" or kind in LLVM_CELLS)
        for lane, value, covered_case in [("hand", hand, True), ("pruv", port, supported)]:
            covered[lane] += covered_case
            if covered_case and kind in HAND_ONLY and value != expected and "nan" not in (value, expected):
                # V8 and the platform libm can round pow differently. Contrasts in
                # the finite domain are positive, so unsigned bit distance is ULP distance.
                delta = abs(int(value, 16) - int(expected, 16))
                if delta <= 8:
                    tolerance[lane] += 1
                    continue
            wanted = expected if covered_case else "~"
            if value != wanted:
                differences[lane] += 1
                if report and sum(differences.values()) <= 4:
                    print(f"DIFF case={number} kind={kind} lane={lane} expected={wanted} actual={value}")
    if report:
        print(f"rs/{backend}: {dict(covered)} compared, {len(cases) - covered['pruv']} port cases excluded, "
              f"{sum(differences.values())} unexplained differences, {sum(tolerance.values())} pow ULP allowances")
    return differences


def proof_rejected(error):
    for line in error.splitlines():
        try:
            diagnostic = json.loads(line)
        except ValueError:
            continue
        if isinstance(diagnostic, dict) and diagnostic.get("stage") == "verify":
            if diagnostic.get("code") not in {"verify_unknown", "verify_resource_limit", "verify_timeout", "timeout"}:
                return True
    return False


def mutants(root, out, cases):
    survivors = []
    source = root.read_text(encoding="utf-8")
    for name, old, new in MUTANTS:
        assert source.count(old) == 1, name
        folder = out / name
        folder.mkdir()
        changed = folder / root.name
        changed.write_text(source.replace(old, new), encoding="utf-8")
        shutil.copyfile(root.with_name("pruv.json"), folder / "pruv.json")
        exe, error = build(changed, "rust", folder / "build")
        if exe is None and proof_rejected(error):
            print(f"mutant {name}: killed by proof")
            continue
        if exe is not None:
            diffs = compare(exe, cases, "rust", report=False)
            if diffs["pruv"] and not diffs["hand"]:
                print(f"mutant {name}: killed by Node cases")
                continue
        survivors.append(name)
        print(f"mutant {name}: unresolved\n{error}")
    print(f"mutants: {len(MUTANTS) - len(survivors)}/{len(MUTANTS)} killed; unresolved={survivors}")
    return bool(survivors)


def perf(exe, backend, rounds):
    print("| cell | backend | time ns hand/port | allocs hand/port | peak heap B hand/port | max RSS KiB hand/port |")
    print("|---|---|---|---|---|---|")
    maximum = 0.0
    cells_for_backend = ("parse_css_color_text", "over_image", "round2") if backend == "rust" else ("over_image", "round2")
    for cell in cells_for_backend:
        samples = {"hand": [], "pruv": []}
        for index in range(rounds):
            for lane in (("hand", "pruv") if index % 2 == 0 else ("pruv", "hand")):
                result = run(["/usr/bin/time", "-v", exe, "perf", lane, cell])
                rss = int(re.search(r"Maximum resident set size \(kbytes\):\s*(\d+)", result.stderr)[1])
                samples[lane].append([*map(int, result.stdout.split()), rss])
        metrics = ["time", "alloc", "heap", "rss"]
        cells = []
        over = []
        for metric, hand_values, port_values in zip(metrics, zip(*samples["hand"]), zip(*samples["pruv"])):
            hand = max(hand_values) if metric == "rss" else statistics.median(hand_values)
            port = max(port_values) if metric == "rss" else statistics.median(port_values)
            ratio = port / hand if hand else (float("inf") if port else 1.0)
            maximum = max(maximum, ratio)
            cells.append(f"{hand:g}/{port:g} ({ratio:.6f}x)")
            if ratio > 1:
                over.append(f"{metric} {ratio:.6f}x")
        print(f"| {cell} | rs/{backend} | " + " | ".join(cells) + " |")
        if over:
            print(f"OVER rs/{backend} {cell}: {', '.join(over)}")
    print(f"rs/{backend} smoke max ratio: {maximum:.6f}x")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=["cases", "mutants", "perf"])
    parser.add_argument("--seed", type=int, default=20261207)
    parser.add_argument("--random", type=int, default=1024, help="random cases per decision")
    parser.add_argument("--rounds", type=int, default=7)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--stage-lair", type=Path, help="copy pinned inputs for a Linux lane")
    args = parser.parse_args()
    if args.rounds < 3 or args.random < 0:
        parser.error("need at least 3 rounds and a nonnegative random count")
    if args.stage_lair:
        pinned_source(None)
        stage = args.stage_lair.resolve()
        if not stage.is_relative_to(HERE):
            parser.error("stage directory must be inside the benchmark folder")
        for source in RANGES:
            target = stage / source
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(source_text(source, None), encoding="utf-8")
        return 0
    root = HERE / "root.pruv"
    work = HERE / "work"
    work.mkdir(exist_ok=True)
    os.environ.setdefault("LC_ALL", "C")
    with tempfile.TemporaryDirectory(prefix="run-", dir=work) as folder:
        out = Path(folder)
        os.environ["TMPDIR"] = folder
        cases = []
        if args.only != "perf":
            oracle = oracle_file(out, args.lair_copy)
            node = os.environ.get("NODE", "node")
            result = run([node, HERE / "judge.mjs", oracle, args.seed, args.random])
            cases = [json.loads(line) for line in result.stdout.splitlines()]
            spec = sum(bool(case[3]) for case in cases if len(case) == 4)
            print(f"Node oracle: {len(cases)} cases {dict(Counter(case[0] for case in cases))}, "
                  f"{spec} ASCII/decimal spec cases", flush=True)
        builds = {}
        rust_ok = False
        failed = False
        for backend in BACKENDS:
            exe, error = build(root, backend, out / backend)
            if exe is None:
                print(f"rs/{backend} build failed:\n{error}", flush=True)
                failed = True
                continue
            builds[backend] = exe
            if args.only in (None, "cases", "mutants"):
                diffs = compare(exe, cases, backend)
                if backend == "rust":
                    rust_ok = not diffs
                failed |= bool(diffs)
        if args.only in (None, "mutants") and rust_ok:
            failed |= mutants(root, out, cases)
        if args.only == "perf":
            for backend, exe in builds.items():
                perf(exe, backend, args.rounds)
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
