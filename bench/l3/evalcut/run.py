"""Check LMAP-PI structure, run pinned Lair cases, mutations, and timing smoke."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
HAND = HERE / "hand/evalcut.rs"
PRUV = HERE / "root.pruv"
FILES = ("README.md", "hand/evalcut.rs", "root.pruv", "pruv.json", "harness.rs",
         "judge.mjs", "run.py")
MUTANTS = (
    ("miss continuation BF", " < 192 {", " < 191 {"),
    ("retain complete replacement", " == 189 {", " == 188 {"),
    ("reject exact fit", "if out_bytes <= eval_value_bytes()", "if out_bytes < eval_value_bytes()"),
    ("stop retries early", "if round_in == 11", "if round_in == 10"),
    ("shrink by 15", "return room - overshoot - 16;", "return room - overshoot - 15;"),
    ("change error budget", "return 1024;", "return 1025;"),
)

# Pruv loop headers that make the byte-loop guard mutants unique.
PRUV_LOOP = {
    "miss continuation BF": " at > 0 && text[at] >= 128 && text[at]",
    "retain complete replacement": " end >= 3 && text[end - 3] == 239 && text[end - 2] == 191 && text[end - 1]",
}


def run(command):
    result = subprocess.run(list(map(str, command)), capture_output=True, text=True, timeout=600)
    if result.returncode:
        raise RuntimeError(f"{command}: exit {result.returncode}\n{result.stdout}{result.stderr}")
    return result.stdout


def structure():
    for name in FILES:
        assert (HERE / name).stat().st_size > 0, name
    manifest = json.loads((HERE / "pruv.json").read_text())
    assert manifest == {"name": "evalcut", "version": "0.1.0", "root": "root.pruv", "dependencies": {}}
    pruv = PRUV.read_text()
    hand = HAND.read_text()
    pruv_body = re.sub(r"^\s*(?:requires|ensures|invariant|decreases) .*\n", "\n", pruv, flags=re.M)
    hand_body = hand.replace("&str", "str").replace("text.as_bytes()", "text")
    hand_body = hand_body.replace("text.len() as i64", "i64(len(text))")
    hand_body = re.sub(r"(page_cut_len\(text, limit\)|\blimit) as usize", r"usize(\1)", hand_body)
    hand_body = re.sub(r"\b(at|end) as i64", r"i64(\1)", hand_body)
    tokenize = lambda code: re.findall(r"\w+|[^\w\s]", code)
    assert tokenize(pruv_body) == tokenize(hand_body), "Pruv and hand function shapes differ"
    entries = re.findall(r"^pub fn (\w+)", pruv, re.M)
    assert all("ensures " in fn for fn in pruv.split("pub fn ")[1:])
    print(f"structure: {len(FILES)} files, {len(entries)} entries, 0 differences", flush=True)


def harness(hand=HAND):
    return (HERE / "harness.rs").read_text().replace(
        '"hand/evalcut.rs"', json.dumps(str(hand), ensure_ascii=False)
    )


def compare(exe, judge, wire, work, label, lanes):
    outputs = []
    for lane in lanes:
        output = work / f"{lane}.txt"
        output.write_text(run([exe, lane, wire]))
        outputs.append(output)
    reports = json.loads(run([*judge, "compare", wire, *outputs]))
    for lane, report in zip(lanes, reports):
        print(f"{label}/{lane}: {report['count']} cases, {report['differences']} unexplained", flush=True)
        for example in report["examples"]:
            print(json.dumps(example))
    return any(report["differences"] for report in reports)


def rustc():
    return os.getenv("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"


def hand_build(work, source):
    main = work / "main.rs"
    main.write_text(harness(source))
    exe = work / "runner"
    run([rustc(), "--edition", "2021", "-O", "--cfg", "hand_only", main, "-o", exe])
    return exe


def build(work, source, backend):
    compiler = (os.getenv("PRUVC_RS") or shutil.which("pruvc-rs") or shutil.which("pruvc")
                or ROOT / "pruvc-rs/target/release/pruvc")
    if not Path(compiler).is_file():
        raise RuntimeError("pruvc-rs binary not found. Build it or set PRUVC_RS.")

    def load(name, path):
        spec = importlib.util.spec_from_file_location(name, path)
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        return module

    g2 = load("evalcut_g2", ROOT / "bench/g2/run.py")
    g2.COMPILERS = {"rs": [str(Path(compiler).resolve())]}
    g2.RUSTC = str(rustc())
    common = load("evalcut_common", HERE.parent / "supervisor/common.py")
    return common.build(g2, run, "rs", backend, source, work, harness(), "evalcut",
                        ["--manifest", str(source.with_name("pruv.json"))])


def mutate(work, judge, wire, hand_only):
    original = (HAND if hand_only else PRUV).read_text()
    killed = 0
    for index, (name, before, after) in enumerate(MUTANTS):
        # The two byte-loop guards carry a Pruv invariant before the opening brace.
        if not hand_only and before.endswith(" {"):
            before, after = "while" + PRUV_LOOP[name] + before[:-2] + "\n", "while" + PRUV_LOOP[name] + after[:-2] + "\n"
        assert original.count(before) == 1, name
        directory = work / f"mutant-{index}"
        directory.mkdir()
        source = directory / ("evalcut.rs" if hand_only else "root.pruv")
        source.write_text(original.replace(before, after, 1))
        try:
            if hand_only:
                exe = hand_build(directory, source)
            else:
                shutil.copyfile(HERE / "pruv.json", directory / "pruv.json")
                exe = build(directory, source, "rust")
        except RuntimeError as error:
            if not hand_only and "'stage': 'verify'" in str(error) and "timeout" not in str(error).lower():
                print(f"mutant {name}: killed by verifier", flush=True)
                killed += 1
                continue
            raise
        mismatch = compare(exe, judge, wire, directory, f"mutant {name}", ("hand" if hand_only else "pruv",))
        killed += int(mismatch)
    print(f"{'hand' if hand_only else 'Pruv'} mutants: {killed}/{len(MUTANTS)} killed", flush=True)
    return killed == len(MUTANTS)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, default=ROOT / ".lmap/lair-509849fc")
    parser.add_argument("--only", choices=("structure", "oracle", "cases", "mutants", "perf"))
    parser.add_argument("--hand-only", action="store_true")
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.rounds < 1 or (args.hand_only and args.only not in ("cases", "mutants")):
        parser.error("positive rounds required; --hand-only requires --only cases or mutants")

    structure()
    if args.only == "structure":
        return 0
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as temp:
        work = Path(temp)
        os.environ["TMPDIR"] = temp
        wire = work / "cases.txt"
        judge = [os.getenv("NODE", "node"), HERE / "judge.mjs", args.lair_copy]
        if args.only != "perf":
            print(run([*judge, "prepare", wire]), end="", flush=True)
        if args.only == "oracle":
            return 0
        if args.hand_only:
            exe = hand_build(work, HAND)
            failed = compare(exe, judge, wire, work, "baseline", ("hand",))
            if args.only == "mutants" and not failed:
                failed = not mutate(work, judge, wire, hand_only=True)
            return int(failed)

        failed = False
        rust_clean = False
        smoke_lanes = []
        for backend in (("rust",) if args.only == "mutants" else ("rust", "llvm")):
            directory = work / backend
            label = f"rs/{backend}"
            try:
                exe = build(directory, PRUV, backend)
                if args.only != "perf":
                    clean = not compare(exe, judge, wire, directory, label, ("hand", "pruv"))
                    failed |= not clean
                    if backend == "rust":
                        rust_clean = clean
                if args.only == "perf" or (args.only is None and clean):
                    smoke_lanes.append((label, exe))
            except (RuntimeError, OSError, subprocess.SubprocessError) as error:
                print(f"{label}: {error}", file=sys.stderr, flush=True)
                failed = True
        if args.only in (None, "mutants"):
            if rust_clean:
                failed |= not mutate(work, judge, wire, hand_only=False)
            else:
                print("Pruv mutants: blocked by rs/rust baseline", file=sys.stderr, flush=True)
                failed = True
        for label, exe in smoke_lanes:
            print(label, flush=True)
            print(run([exe, "perf", args.rounds]), end="", flush=True)
        if args.only in (None, "perf") and not smoke_lanes:
            print("smoke: blocked by backend build or case gate", file=sys.stderr, flush=True)
        return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (AssertionError, RuntimeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
